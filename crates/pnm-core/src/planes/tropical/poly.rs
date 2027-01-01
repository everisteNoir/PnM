//! Polynomials in which a sum is a maximum and a product a sum, `max(c + i·x + j·y)` over their terms, and the curves where
//! two of the terms are the largest.
//!
//! Such a curve is a graph: an edge for every pair of terms that are the largest together somewhere, straight and along a
//! direction of whole numbers, and a vertex where three or more of them meet. The exponents of the terms that are equal at a
//! vertex are the corners of a polygon, and all of these polygons together fill the triangle of the exponents: that is the
//! dual subdivision. Everything here is read off from which terms are equal.

use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// The terms of a cubic, the most there are.
pub(super) const MOST_TERMS: usize = 10;
/// The degree of a cubic, and how often two of them meet.
pub(super) const MOST_DEGREE: usize = 3;

/// The exponents of `x` and `y` in the order in which the numbers of a curve are kept: 1, x, y, x², xy, y², x³, x²y, xy², y³.
/// Of terms whose exponents are on one line, those in between are in between here too.
pub(super) const EXPONENTS: [(i32, i32); MOST_TERMS] = [
    (0, 0),
    (1, 0),
    (0, 1),
    (2, 0),
    (1, 1),
    (0, 2),
    (3, 0),
    (2, 1),
    (1, 2),
    (0, 3),
];

/// How many terms a polynomial of this degree has.
pub(super) const fn terms_of(degree: usize) -> usize {
    (degree + 1) * (degree + 2) / 2
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Poly {
    degree: usize,
    numbers: [f64; MOST_TERMS],
}

/// Where two terms are the largest together: `at + along·s` from `min` to `max`, a step of `s` going from one place with whole
/// numbers to the next. So `s` counts the lattice length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Edge {
    pub terms: (usize, usize),
    pub at: Vec2,
    pub along: Vec2,
    pub min: f64,
    pub max: f64,
    /// How many steps there are between the exponents.
    pub weight: i32,
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn gcd(a: i32, b: i32) -> i32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The exponents of a term as a vector.
fn exponent(term: usize) -> Vec2 {
    let (i, j) = EXPONENTS[term];
    Vec2::new(f64::from(i), f64::from(j))
}

/// Whether two terms that are equal do not have the edge there because of one on their line, which is `over` them: it is
/// larger, or as large and not between the two.
fn hides((i, j): (usize, usize), k: usize, over: f64, slack: f64) -> bool {
    over > slack || over >= -slack && !(i < k && k < j)
}

/// Twice the area of the smallest convex polygon round some points.
fn doubled_area(mut points: Vec<(i32, i32)>) -> i32 {
    points.sort_unstable();
    points.dedup();
    let turn = |a: (i32, i32), b: (i32, i32), c: (i32, i32)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let side = |points: &mut dyn Iterator<Item = (i32, i32)>| {
        let mut out: Vec<(i32, i32)> = Vec::new();
        for p in points {
            while out.len() > 1 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut hull = side(&mut points.iter().copied());
    hull.extend(side(&mut points.iter().rev().copied()));
    let next = hull.iter().cycle().skip(1);
    hull.iter()
        .zip(next)
        .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
        .sum()
}

/// The mixed area of two polygons given by their corners: how often two curves meet at a place where these are their cells.
fn mixed_area(a: &[(i32, i32)], b: &[(i32, i32)]) -> i32 {
    let sums = a
        .iter()
        .flat_map(|p| b.iter().map(move |q| (p.0 + q.0, p.1 + q.1)));
    (doubled_area(sums.collect()) - doubled_area(a.to_vec()) - doubled_area(b.to_vec())) / 2
}

/// The vertex of the line through two places; when they have the same x, the same y or the same x - y, that of the one line
/// that all lines through places nearby come to.
pub(super) fn corner(a: Vec2, b: Vec2) -> Vec2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx * dy <= 0.0 {
        return Vec2::new(a.x.max(b.x), a.y.max(b.y));
    }
    let low = if dx > 0.0 { a } else { b };
    let more = dx.abs() - dy.abs();
    Vec2::new(low.x + more.max(0.0), low.y + (-more).max(0.0))
}

impl Poly {
    /// A curve by the numbers of its terms; `None` when it is no curve of degree 1 to 3.
    pub fn new(numbers: &[f64]) -> Option<Self> {
        let degree = (1..=MOST_DEGREE).find(|d| terms_of(*d) == numbers.len())?;
        let mut all = [0.0; MOST_TERMS];
        all[..numbers.len()].copy_from_slice(numbers);
        Some(Self {
            degree,
            numbers: all,
        })
    }

    /// The line with this vertex.
    pub fn line(vertex: Vec2) -> Self {
        let mut numbers = [0.0; MOST_TERMS];
        (numbers[1], numbers[2]) = (-vertex.x, -vertex.y);
        Self { degree: 1, numbers }
    }

    /// The curve through as many places as its degree needs, 2, 5 or 9, by the rule of Cramer: the number of a term is the
    /// determinant of the other terms at the places, in which a sum is a maximum and a product a sum. It is there for every
    /// choice of places, and where more than one curve goes through them it is the one that those nearby come to.
    pub fn through(places: &[Vec2]) -> Option<Self> {
        let degree = (1..=MOST_DEGREE).find(|d| terms_of(*d) == places.len() + 1)?;
        let count = terms_of(degree);
        let all = (1usize << count) - 1;
        // The most that the first places can have with these terms, each place with another term.
        let mut best = vec![f64::NEG_INFINITY; all + 1];
        best[0] = 0.0;
        for taken in 0..all {
            let Some(p) = places.get(taken.count_ones() as usize) else {
                continue;
            };
            for term in (0..count).filter(|k| taken & (1 << k) == 0) {
                let more = best[taken] + dot(exponent(term), *p);
                let with = &mut best[taken | 1 << term];
                *with = with.max(more);
            }
        }
        let mut numbers = [0.0; MOST_TERMS];
        for (term, number) in numbers.iter_mut().enumerate().take(count) {
            *number = best[all ^ (1 << term)] - best[all ^ 1];
        }
        Some(Self { degree, numbers })
    }

    pub fn degree(&self) -> usize {
        self.degree
    }

    pub fn numbers(&self) -> &[f64] {
        &self.numbers[..terms_of(self.degree)]
    }

    pub fn term(&self, term: usize, p: Vec2) -> f64 {
        self.numbers[term] + dot(exponent(term), p)
    }

    /// The value at a place: the largest of the terms.
    pub fn value(&self, p: Vec2) -> f64 {
        let terms = (0..self.numbers().len()).map(|k| self.term(k, p));
        terms.fold(f64::NEG_INFINITY, f64::max)
    }

    /// How far apart two terms can be at a place and still be equal.
    fn slack(&self, p: Vec2) -> f64 {
        let largest = self.numbers().iter().fold(0.0, |m: f64, n| m.max(n.abs()));
        RELATIVE_TOLERANCE * (largest + self.degree as f64 * (p.x.abs() + p.y.abs()))
    }

    /// The exponents of the terms that are the largest at a place.
    fn cell_at(&self, p: Vec2) -> Vec<(i32, i32)> {
        let least = self.value(p) - self.slack(p);
        (0..self.numbers().len())
            .filter(|k| self.term(*k, p) >= least)
            .map(|k| EXPONENTS[k])
            .collect()
    }

    /// The terms that are within `reach` of the largest at a place, by what they would have to rise.
    pub fn nearly_largest(&self, p: Vec2, reach: f64) -> Vec<usize> {
        let value = self.value(p);
        (0..self.numbers().len())
            .filter(|k| {
                let short = value - self.term(*k, p);
                // The distance to where it is as large as the one that is the largest here.
                let steepest = (0..self.numbers().len())
                    .filter(|l| self.term(*l, p) >= value)
                    .map(|l| (exponent(l) - exponent(*k)).length())
                    .fold(0.0, f64::max);
                short <= reach * steepest
            })
            .collect()
    }

    /// The line on which two terms are equal, and how many steps there are between their exponents.
    fn tie(&self, (i, j): (usize, usize)) -> (Vec2, Vec2, i32) {
        let (a, b) = (EXPONENTS[i], EXPONENTS[j]);
        let weight = gcd((b.0 - a.0).abs(), (b.1 - a.1).abs());
        let step = Vec2::new(
            f64::from((b.0 - a.0) / weight),
            f64::from((b.1 - a.1) / weight),
        );
        let level = (self.numbers[i] - self.numbers[j]) / f64::from(weight);
        (
            step * (level / dot(step, step)),
            Vec2::new(-step.y, step.x),
            weight,
        )
    }

    /// By how much each other term is larger than the two that are equal on a line, at its `at`, and how that grows along it.
    fn leads(&self, (i, j): (usize, usize), at: Vec2, along: Vec2) -> Vec<(usize, f64, f64)> {
        (0..self.numbers().len())
            .filter(|k| *k != i && *k != j)
            .map(|k| {
                let more = exponent(k) - exponent(i);
                let rise = self.numbers[k] - self.numbers[i] + dot(more, at);
                (k, rise, dot(more, along))
            })
            .collect()
    }

    /// The edge where two terms are the largest together. Of three that are equal all along it, the two outer ones have it.
    pub fn edge(&self, terms: (usize, usize)) -> Option<Edge> {
        let (at, along, weight) = self.tie(terms);
        let slack = self.slack(at);
        let (mut min, mut max) = (f64::NEG_INFINITY, f64::INFINITY);
        for (k, rise, slope) in self.leads(terms, at, along) {
            if slope > 0.0 {
                max = max.min(-rise / slope);
            } else if slope < 0.0 {
                min = min.max(-rise / slope);
            } else if hides(terms, k, rise, slack) {
                return None;
            }
        }
        (max - min > slack).then_some(Edge {
            terms,
            at,
            along,
            min,
            max,
            weight,
        })
    }

    /// Every pair of terms, in the order that the parameter of a place on the curve counts.
    fn pairs(&self) -> impl Iterator<Item = (usize, usize)> {
        let count = self.numbers().len();
        (0..count).flat_map(move |i| (i + 1..count).map(move |j| (i, j)))
    }

    pub fn edges(&self) -> Vec<Edge> {
        self.pairs().filter_map(|pair| self.edge(pair)).collect()
    }

    /// The vertices, each with twice the area of its cell of the subdivision, from left to right.
    pub fn vertices(&self) -> Vec<(Vec2, i32)> {
        let edges = self.edges();
        let ends = edges
            .iter()
            .flat_map(|e| [e.min, e.max].map(|s| (s, e)))
            .filter(|(s, _)| s.is_finite())
            .map(|(s, e)| e.place(s));
        let mut out: Vec<(Vec2, i32)> = Vec::new();
        for p in ends {
            if out.iter().all(|(q, _)| q.distance(p) > self.slack(p)) {
                out.push((p, doubled_area(self.cell_at(p))));
            }
        }
        out.sort_by(|a, b| order(a.0).total_cmp(&order(b.0)));
        out
    }

    /// How many parameters there are: one unit for each pair of terms.
    pub fn range(&self) -> f64 {
        let count = self.numbers().len();
        (count * (count - 1) / 2) as f64
    }

    /// The place with a parameter: its whole part says between which two terms it is, the rest how far along their edge.
    ///
    /// When the edge is not there, the place is where these two terms are closest to being the largest. An edge goes away by
    /// becoming a point, and from there on another pair has one that grows through that point, so the place follows without
    /// a jump.
    ///
    /// Of terms on one line, as 1, x, x² and x³ are, every two that follow each other are equal along one of as many parallel
    /// lines, some of which may be one, and those move without a jump. The place is at the line of the first two from the
    /// first term of its pair on, whichever pair has that line now.
    pub fn place(&self, parameter: f64) -> Option<Vec2> {
        let mut pair = self.pairs().nth(parameter.floor() as usize)?;
        let (first, share) = (pair.0, parameter - parameter.floor());
        for _ in 0..MOST_TERMS {
            if let Some(edge) = self.edge(pair) {
                return Some(edge.place(edge.reading(share)));
            }
            let (at, along, _) = self.tie(pair);
            let leads = self.leads(pair, at, along);
            let slack = self.slack(at);
            // One on the line of the two that is larger, or as large and outside of them, has this edge instead of one of them.
            let beside = leads
                .iter()
                .filter(|(k, over, slope)| *slope == 0.0 && hides(pair, *k, *over, slack))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, ..)) = beside {
                pair = if *k <= first {
                    (*k, pair.1)
                } else {
                    (pair.0, *k)
                };
                continue;
            }
            // Where a term that grows and one that falls are equal, as high above the two as they ever are.
            let rising = leads.iter().filter(|(_, _, slope)| *slope > 0.0);
            let crossing = rising
                .flat_map(|(_, a, m)| {
                    let falling = leads.iter().filter(|(_, _, slope)| *slope < 0.0);
                    falling.map(move |(_, b, n)| {
                        let s = (b - a) / (m - n);
                        (a + m * s, s)
                    })
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            return crossing.map(|(_, s)| at + along * s);
        }
        None
    }

    /// The parameter of the place on the curve nearest to `near`.
    pub fn nearest(&self, near: Vec2) -> Option<f64> {
        let found = self.pairs().enumerate().filter_map(|(index, pair)| {
            let edge = self.edge(pair)?;
            let along = dot(near - edge.at, edge.along) / dot(edge.along, edge.along);
            let along = along.clamp(edge.min, edge.max);
            let away = edge.place(along).distance(near);
            Some((away, index as f64 + edge.share(along)))
        });
        let nearest = found.min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(nearest.1)
    }

    /// Where two curves meet, and how often at each place: the places where they cross, and those where they still cross
    /// however little one of them is moved. Counted so they are always the product of the degrees.
    pub fn meetings(&self, other: &Self) -> Vec<(Vec2, i32)> {
        let (mine, theirs) = (self.edges(), other.edges());
        let mut out: Vec<(Vec2, i32)> = Vec::new();
        for a in &mine {
            for b in &theirs {
                let turn = cross(a.along, b.along);
                if turn == 0.0 {
                    continue;
                }
                let apart = b.at - a.at;
                let (s, t) = (cross(apart, b.along) / turn, cross(apart, a.along) / turn);
                let p = a.place(s);
                let slack = self.slack(p) + other.slack(p);
                let on = |edge: &Edge, s: f64| s >= edge.min - slack && s <= edge.max + slack;
                let known = |q: &(Vec2, i32)| q.0.distance(p) <= slack;
                if on(a, s) && on(b, t) && !out.iter().any(known) {
                    let times = mixed_area(&self.cell_at(p), &other.cell_at(p));
                    if times > 0 {
                        out.push((p, times));
                    }
                }
            }
        }
        out.sort_by(|a, b| order(a.0).total_cmp(&order(b.0)));
        out
    }

    /// The part of a box in which term `i` is the largest, anticlockwise: each corner with the term that is as large on the
    /// side that begins there, none when that is a side of the box.
    pub fn region(&self, i: usize, min: Vec2, max: Vec2) -> Vec<(Vec2, Option<usize>)> {
        let mut out = vec![
            (min, None),
            (Vec2::new(max.x, min.y), None),
            (max, None),
            (Vec2::new(min.x, max.y), None),
        ];
        for k in (0..self.numbers().len()).filter(|k| *k != i) {
            let over =
                |p: Vec2| self.numbers[k] - self.numbers[i] + dot(exponent(k) - exponent(i), p);
            if out.iter().all(|(p, _)| over(*p) <= 0.0) {
                continue;
            }
            let mut left = Vec::with_capacity(out.len() + 1);
            for (n, (a, side)) in out.iter().enumerate() {
                let b = out[(n + 1) % out.len()].0;
                let (from, to) = (over(*a), over(b));
                if from <= 0.0 {
                    left.push((*a, *side));
                }
                if (from <= 0.0) != (to <= 0.0) {
                    let met = *a + (b - *a) * (from / (from - to));
                    left.push((met, if from <= 0.0 { Some(k) } else { *side }));
                }
            }
            out = left;
        }
        // Where more than three terms are equal, a side can be without length.
        let next: Vec<Vec2> = out
            .iter()
            .cycle()
            .skip(1)
            .map(|(p, _)| *p)
            .take(out.len())
            .collect();
        let mut next = next.into_iter();
        out.retain(|(p, _)| next.next() != Some(*p));
        if out.len() < 3 {
            out.clear();
        }
        out
    }

    /// How much larger all other terms together are than term `i`, when they are added with the base `e^(1/base)`, with how
    /// that grows and how the growth does, `[xx, xy, yy]`. Where it is 0 is the side of the amoeba for that base.
    pub fn excess(&self, i: usize, base: f64, p: Vec2) -> (f64, Vec2, [f64; 3]) {
        let others = (0..self.numbers().len()).filter(|k| *k != i);
        let leads = others.map(|k| {
            let more = exponent(k) - exponent(i);
            (more, self.numbers[k] - self.numbers[i] + dot(more, p))
        });
        let top = leads.clone().fold(f64::NEG_INFINITY, |m, l| m.max(l.1));
        let (mut sum, mut slope, mut bend) = (0.0, Vec2::ZERO, [0.0; 3]);
        for (more, lead) in leads {
            let weight = ((lead - top) / base).exp();
            sum += weight;
            slope = slope + more * weight;
            let squares = [more.x * more.x, more.x * more.y, more.y * more.y];
            for (b, square) in bend.iter_mut().zip(squares) {
                *b += weight * square;
            }
        }
        let slope = slope * (1.0 / sum);
        let squares = [slope.x * slope.x, slope.x * slope.y, slope.y * slope.y];
        for (b, square) in bend.iter_mut().zip(squares) {
            *b = (*b / sum - square) / base;
        }
        (top + base * sum.ln(), slope, bend)
    }
}

/// The order of places that the number of an intersection counts: from left to right, leaning a little, so that two on one
/// edge have an order too.
fn order(p: Vec2) -> f64 {
    p.x + 0.1 * p.y
}

impl Edge {
    pub fn place(&self, s: f64) -> Vec2 {
        self.at + self.along * s
    }

    /// How far along the edge a share from 0 to 1 is. An edge without an end comes to it at 1.
    fn reading(&self, share: f64) -> f64 {
        let out = share / (1.0 - share);
        match (self.min.is_finite(), self.max.is_finite()) {
            (true, true) => self.min + share * (self.max - self.min),
            (true, false) => self.min + out,
            _ => self.max - out,
        }
    }

    /// The share that is read as `s`.
    fn share(&self, s: f64) -> f64 {
        let part = |out: f64| out / (1.0 + out);
        let share = match (self.min.is_finite(), self.max.is_finite()) {
            (true, true) => (s - self.min) / (self.max - self.min),
            (true, false) => part(s - self.min),
            _ => part(self.max - s),
        };
        // The next whole number belongs to the next pair.
        share.clamp(0.0, 1.0 - PARAMETER_TOLERANCE)
    }
}

/// The part of the line through two places that is between them: along the line to its vertex and on from there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Path {
    pub from: Vec2,
    pub corner: Vec2,
    pub to: Vec2,
}

/// The lattice length of a piece that goes to the side, up or both alike.
fn lattice(a: Vec2, b: Vec2) -> f64 {
    (b.x - a.x).abs().max((b.y - a.y).abs())
}

impl Path {
    pub fn between(from: Vec2, to: Vec2) -> Option<Self> {
        (from != to).then(|| Self {
            from,
            corner: corner(from, to),
            to,
        })
    }

    pub fn length(&self) -> f64 {
        lattice(self.from, self.corner) + lattice(self.corner, self.to)
    }

    pub fn place(&self, share: f64) -> Vec2 {
        let (first, along) = (lattice(self.from, self.corner), share * self.length());
        if along <= first && first > 0.0 {
            self.from + (self.corner - self.from) * (along / first)
        } else {
            let second = self.length() - first;
            self.corner + (self.to - self.corner) * ((along - first) / second).min(1.0)
        }
    }

    /// The share of the place nearest to `near`.
    pub fn nearest(&self, near: Vec2) -> f64 {
        let whole = self.length();
        let first = lattice(self.from, self.corner);
        let on = |a: Vec2, b: Vec2, before: f64| {
            let way = b - a;
            let along = (dot(near - a, way) / dot(way, way)).clamp(0.0, 1.0);
            let away = (a + way * along).distance(near);
            (away, (before + along * lattice(a, b)) / whole)
        };
        let one = on(self.from, self.corner, 0.0);
        let two = on(self.corner, self.to, first);
        // A piece without length is at no distance that could be less.
        if one.0 <= two.0 || two.0.is_nan() {
            one.1
        } else {
            two.1
        }
    }

    /// Whether a place of the line is on this part of it.
    pub fn holds(&self, p: Vec2) -> bool {
        self.place(self.nearest(p)).distance(p) <= PARAMETER_TOLERANCE * self.length()
    }

    pub fn corners(&self) -> Vec<Vec2> {
        let mut out = vec![self.from, self.corner, self.to];
        out.dedup();
        out
    }
}
