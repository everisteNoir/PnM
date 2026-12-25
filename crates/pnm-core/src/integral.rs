//! Definite integrals of formulas.
//!
//! The interval is cut in two wherever the rule of Gauss and Kronrod says it is least sure, until the whole is good to
//! about ten digits. The rule never asks for the ends of an interval, so `1/√x` from 0 has its value; and a place with
//! no value is made the end of two intervals, so a single hole does no harm. Where cutting does not help (`1/x`
//! through 0) or a stretch has no values at all, there is no integral, and none is made up.

use crate::expr::Program;
use crate::{PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// Places and weights of the rule over 15 places from -1 to 1, those of Gauss over 7 of them in the last column.
const RULE: [(f64, f64, f64); 8] = [
    (0.991_455_371_120_812_6, 0.022_935_322_010_529_224, 0.0),
    (
        0.949_107_912_342_758_5,
        0.063_092_092_629_978_55,
        0.129_484_966_168_869_7,
    ),
    (0.864_864_423_359_769_1, 0.104_790_010_322_250_18, 0.0),
    (
        0.741_531_185_599_394_4,
        0.140_653_259_715_525_92,
        0.279_705_391_489_276_64,
    ),
    (0.586_087_235_467_691_1, 0.169_004_726_639_267_9, 0.0),
    (
        0.405_845_151_377_397_2,
        0.190_350_578_064_785_4,
        0.381_830_050_505_118_93,
    ),
    (0.207_784_955_007_898_47, 0.204_432_940_075_298_9, 0.0),
    (0.0, 0.209_482_141_084_727_82, 0.417_959_183_673_469_4),
];

/// The error that is aimed at and the one that is still accepted, as parts of the integral of the size of the function.
const AIM: f64 = 1e-11;
const ACCEPTED: f64 = 1e-7;
/// Most intervals one integral is cut into, and most places without a value that are cut out of it.
const MAX_PIECES: usize = 2_000;
const MAX_HOLES: usize = 24;
/// An interval cut this often that still matters belongs to a function that grows without bound.
const MAX_DEPTH: u32 = 120;
/// How much of the whole such an interval has to be.
const MATTERS: f64 = 1e-3;

#[derive(Clone, Copy)]
struct Piece {
    from: f64,
    to: f64,
    value: f64,
    /// The integral of the size of the function.
    size: f64,
    error: f64,
    depth: u32,
}

/// The rule over one interval: a piece, or a place where the function has no value and the largest one it has elsewhere.
fn measure(
    f: &dyn Fn(f64) -> f64,
    from: f64,
    to: f64,
    depth: u32,
) -> Result<Piece, (f64, Option<f64>)> {
    let (middle, half) = (0.5 * (from + to), 0.5 * (to - from));
    let (mut fine, mut coarse, mut size) = (0.0, 0.0, 0.0);
    let (mut hole, mut tallest) = (None, None::<f64>);
    for (place, weight, gauss) in RULE {
        for side in [-1.0, 1.0] {
            if place == 0.0 && side > 0.0 {
                continue;
            }
            let x = middle + side * place * half;
            let y = f(x);
            if y.is_finite() {
                tallest = Some(tallest.map_or(y.abs(), |t| t.max(y.abs())));
                fine += weight * y;
                coarse += gauss * y;
                size += weight * y.abs();
            } else {
                hole = Some(x);
            }
        }
    }
    if let Some(x) = hole {
        return Err((x, tallest));
    }
    Ok(Piece {
        from,
        to,
        value: fine * half,
        size: size * half,
        error: (fine - coarse).abs() * half,
        depth,
    })
}

/// The integral of `f` from `a` to `b`; `None` when it does not exist or cannot be told.
pub(crate) fn integrate(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    if a == b {
        return Some(0.0);
    }
    if a > b {
        return through(f, &[b, a]).map(|value| -value);
    }
    through(f, &[a, b])
}

/// The integral from the first of some ascending places to the last, for a function that has its corners at them.
pub(crate) fn through(f: &dyn Fn(f64) -> f64, places: &[f64]) -> Option<f64> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut waiting: Vec<(f64, f64, u32)> = (places.windows(2))
        .filter(|two| two[0] < two[1])
        .map(|two| (two[0], two[1], 0))
        .collect();
    let mut holes = 0;
    loop {
        while let Some((from, to, depth)) = waiting.pop() {
            match measure(f, from, to, depth) {
                Ok(piece) => pieces.push(piece),
                Err((x, tallest)) => {
                    holes += 1;
                    let tallest = tallest.filter(|_| holes <= MAX_HOLES)?;
                    if x <= from || x >= to {
                        // No number of the machine lies between the hole and the end: what may be missing here is an error.
                        let size = tallest * (to - from);
                        pieces.push(Piece {
                            from,
                            to,
                            value: 0.0,
                            size,
                            error: size,
                            depth,
                        });
                        continue;
                    }
                    waiting.extend([(from, x, depth + 1), (x, to, depth + 1)]);
                }
            }
        }
        let (mut size, mut error) = (0.0, 0.0);
        for piece in &pieces {
            size += piece.size;
            error += piece.error;
        }
        let worst = (0..pieces.len())
            .max_by(|i, j| pieces[*i].error.total_cmp(&pieces[*j].error))
            .map(|i| pieces[i])?;
        let middle = 0.5 * (worst.from + worst.to);
        let stuck = middle <= worst.from || middle >= worst.to;
        if error <= AIM * size || stuck || pieces.len() >= MAX_PIECES {
            // Beside a pole that is no number of the machine the pieces end at its last digits, where the rule sees nothing any
            // more. A stretch that was as short from the start is no such piece.
            let finest = |p: &&Piece| {
                p.depth > 0 && p.to - p.from < RELATIVE_TOLERANCE * p.from.abs().max(p.to.abs())
            };
            let lost: f64 = pieces.iter().filter(finest).map(|p| p.size).sum();
            let total: f64 = pieces.iter().map(|p| p.value).sum();
            // Halves that cancel leave the last digits of their sizes.
            let total = if total.abs() <= RELATIVE_TOLERANCE * size {
                0.0
            } else {
                total
            };
            return (error <= ACCEPTED * size && lost <= MATTERS * size && total.is_finite())
                .then_some(total);
        }
        if worst.depth > MAX_DEPTH && worst.size > MATTERS * size {
            return None;
        }
        pieces.retain(|p| p.from != worst.from);
        waiting.extend([
            (worst.from, middle, worst.depth + 1),
            (middle, worst.to, worst.depth + 1),
        ]);
    }
}

/// Most places whose integral is kept, and how often the stretch to a place that cannot be reached is halved to find
/// about where the way ends.
const MOST_KEPT: usize = 8_192;
const HALVINGS: usize = 8;

/// The integrals of one function from a first place to others. A graph of `integral(f, 0, x)` asks for one place after the
/// other, and each is reached from the nearest one that is known.
#[derive(Default)]
pub(crate) struct Sums {
    /// The value of the second variable these are for.
    y: f64,
    /// Places in order, each with the integral up to it.
    known: Vec<(f64, f64)>,
    /// No integral reaches these places or anything beyond them.
    low: f64,
    high: f64,
}

impl Sums {
    /// The integral of `f` from `a` to `b`; `None` when there is none.
    pub fn between(&mut self, f: &Program, y: f64, a: f64, b: f64) -> Option<f64> {
        if !a.is_finite() || !b.is_finite() {
            return None;
        }
        if a == b {
            return Some(0.0);
        }
        if self.known.is_empty() || self.y != y {
            *self = Self {
                y,
                known: vec![(a, 0.0)],
                low: f64::NEG_INFINITY,
                high: f64::INFINITY,
            };
        }
        let f = f.graph(y);
        match (self.up_to(&f, a), self.up_to(&f, b)) {
            (Some(from), Some(to)) => {
                // Little may be left of two large integrals.
                let lost = RELATIVE_TOLERANCE * (from.abs() + to.abs());
                if lost <= PARAMETER_TOLERANCE * (to - from).abs() {
                    Some(to - from)
                } else {
                    integrate(&f, a, b)
                }
            }
            // Both lie beyond the same end of the way.
            (None, None) if (a <= self.low) == (b <= self.low) => integrate(&f, a, b),
            _ => None,
        }
    }

    fn up_to(&mut self, f: &dyn Fn(f64) -> f64, x: f64) -> Option<f64> {
        if x <= self.low || x >= self.high {
            return None;
        }
        let at = self.known.partition_point(|(place, _)| *place < x);
        let beside = [at.checked_sub(1), Some(at)];
        let (from, sum) = beside
            .into_iter()
            .filter_map(|k| self.known.get(k?).copied())
            .min_by(|(a, _), (b, _)| (a - x).abs().total_cmp(&(b - x).abs()))?;
        if from == x {
            return Some(sum);
        }
        // So near to a known place the rule would see only the last digits of the function.
        if (x - from).abs() <= PARAMETER_TOLERANCE * x.abs().max(from.abs()) {
            let y = f(0.5 * (from + x));
            if y.is_finite() {
                return Some(sum + y * (x - from));
            }
        }
        if let Some(more) = integrate(f, from, x) {
            self.keep(x, sum + more);
            return Some(sum + more);
        }
        let ((mut from, mut sum), mut end) = ((from, sum), x);
        for _ in 0..HALVINGS {
            let middle = 0.5 * (from + end);
            match integrate(f, from, middle) {
                Some(more) => {
                    (from, sum) = (middle, sum + more);
                    self.keep(from, sum);
                }
                None => end = middle,
            }
        }
        if x < from {
            self.low = end;
        } else {
            self.high = end;
        }
        None
    }

    fn keep(&mut self, x: f64, sum: f64) {
        let at = self.known.partition_point(|(place, _)| *place < x);
        if self.known.len() < MOST_KEPT && self.known.get(at).is_none_or(|(place, _)| *place != x) {
            self.known.insert(at, (x, sum));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;
    use std::f64::consts::PI;

    fn over(source: &str, a: f64, b: f64) -> Option<f64> {
        let e = Expr::parse(source).unwrap();
        integrate(&|x| e.eval(x), a, b)
    }

    #[test]
    fn integrals_have_their_values() {
        for (source, a, b, expected) in [
            ("x^2", 0.0, 3.0, 9.0),
            ("x^2", 3.0, 0.0, -9.0),
            ("sin(x)", 0.0, PI, 2.0),
            ("sin(x)", -PI, PI, 0.0),
            ("sin(100x)", 0.0, PI / 100.0, 0.02),
            ("sin(100x)^2", 0.0, PI, PI / 2.0),
            ("abs(x - 0.3)", 0.0, 1.0, 0.29),
            ("floor(x)", 0.0, 3.5, 4.5),
            ("sqrt(1 - x^2)", -1.0, 1.0, PI / 2.0),
            // Without bound at an end or inside, and yet with a value.
            ("1/sqrt(x)", 0.0, 1.0, 2.0),
            ("ln(x)", 0.0, 1.0, -1.0),
            ("1/sqrt(abs(x))", -1.0, 1.0, 4.0),
            ("1/sqrt(abs(x - 0.3))", -0.7, 1.3, 4.0),
            // A hole in the middle.
            ("sin(x)/x", -1.0, 1.0, 1.892_166_140_734_366),
            ("e^(-x^2)", -10.0, 10.0, PI.sqrt()),
        ] {
            let got = over(source, a, b);
            assert!(
                got.is_some_and(|v| (v - expected).abs() <= 1e-7),
                "{source} from {a} to {b}: {got:?}, expected {expected}"
            );
        }
    }

    /// The integrals of a graph from 0, one place after the other.
    fn running(source: &str, places: impl Iterator<Item = f64>) -> (Vec<Option<f64>>, usize) {
        use std::cell::Cell;
        let f = Expr::parse(source).unwrap();
        let (mut sums, asked) = (Sums::default(), Cell::new(0));
        let count = |x: f64| {
            asked.set(asked.get() + 1);
            f.eval(x)
        };
        sums.known = vec![(0.0, 0.0)];
        (sums.low, sums.high) = (f64::NEG_INFINITY, f64::INFINITY);
        let all = places.map(|x| sums.up_to(&count, x)).collect();
        (all, asked.get())
    }

    #[test]
    fn the_places_of_a_graph_are_reached_from_one_another() {
        let places = || (0..=2_000).map(|i| f64::from(i) * 0.01 - 10.0);
        let (sums, asked) = running("cos(x)", places());
        for (x, sum) in places().zip(sums) {
            assert!((sum.unwrap() - x.sin()).abs() < 1e-11, "at {x}");
        }
        assert!(asked < 40_000, "{asked}");
        // Nothing is reached beyond a pole, and that is not found out again for every place.
        let (sums, asked) = running("1/(x - 1)", places());
        for (x, sum) in places().zip(sums) {
            assert_eq!(sum.is_some(), x < 1.0 - 1e-9, "at {x}: {sum:?}");
        }
        assert!(asked < 200_000, "{asked}");
        let (sums, asked) = running("1/x", places());
        assert_eq!(sums.iter().flatten().count(), 1, "only 0 itself");
        assert!(asked < 400_000, "{asked}");
    }

    #[test]
    fn there_is_no_integral_through_a_pole_or_where_there_are_no_values() {
        for (source, a, b) in [
            ("1/x", -1.0, 1.0),
            ("1/x", -1.0, 2.0),
            ("1/x", 0.0, 1.0),
            ("1/(x - 0.3)", 0.0, 1.0),
            ("1/(x - 1)^2", 0.0, 3.0),
            ("tan(x)", 0.0, 2.0),
            ("sqrt(x)", -1.0, 4.0),
            ("ln(x)", -1.0, 1.0),
        ] {
            assert_eq!(over(source, a, b), None, "{source} from {a} to {b}");
        }
        assert_eq!(over("x", 0.0, f64::INFINITY), None);
        assert_eq!(over("1/x", 0.0, 0.0), Some(0.0));
    }
}
