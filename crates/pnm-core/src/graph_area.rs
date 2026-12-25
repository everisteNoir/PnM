//! What lies between the graph of a function and the axis Ox, or between two graphs, from one place to another: its
//! integral, where the parts below the axis count as negative, or its area, where nothing does; and the sums of Riemann,
//! which put strips of one width in its place.
//!
//! Everything is a matter of the height `h = f - g`. A lower and an upper sum take the least and the greatest `h` there
//! is on a strip, wherever on it that is.

use crate::expr::{Env, Expr, Program, Scope};
use crate::integral::{integrate, through};
use crate::{
    Construction, GeometryError, ObjectId, ObjectKind, Vec2, MAX_ABS_COORDINATE,
    PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The most strips of a sum.
pub const MAX_PARTS: f64 = 1000.0;
/// Places at which the whole stretch is looked at for a sum, and the least on one strip.
const LOOKS: usize = 600;
const LEAST_LOOKS: usize = 8;
/// How often the neighbourhood of an extreme value is cut by the golden section.
const NARROWINGS: usize = 50;
/// How far beside a place, as parts of the whole stretch, a function is looked at to see where it runs to.
const BESIDE: [f64; 3] = [1e-3, 1e-6, 1e-9];
/// Places at which the middle of a region is looked for.
const MIDDLE: usize = 64;
/// How far beyond the picture a region is drawn, as a part of the picture.
const MARGIN: f64 = 0.25;
/// How high and how low a picture is made to show a region, next to how wide it is.
const TALLEST: f64 = 3.0;
/// How far from the axis the number of a region under one graph is written, in pixels.
const ASIDE_PX: f64 = 18.0;

/// Where on its strip a sum takes the height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Left,
    Right,
    Middle,
    Lower,
    Upper,
    Trapezoid,
    /// At the places that `at` of the sum chooses.
    Point,
}

impl Rule {
    fn name(self) -> &'static str {
        match self {
            Self::Left => "left sum",
            Self::Right => "right sum",
            Self::Middle => "middle sum",
            Self::Lower => "lower sum",
            Self::Upper => "upper sum",
            Self::Trapezoid => "trapezoid sum",
            Self::Point => "sum at chosen points",
        }
    }
}

/// A sum of Riemann with a number of strips, which is a formula.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sum {
    pub rule: Rule,
    pub parts: String,
    /// Where on each strip `Rule::Point` takes the height: from 0, its left end, to 1, its right one. A formula of sliders
    /// and of [`STRIP`], the number of the strip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// What the number of a strip is called, counted from 1 on the left.
const STRIP: &str = "i";

/// The region between the graph of `function` and the axis Ox, or the graph of `other`. Its ends are formulas and may
/// name objects of the figure, as in `x(A)`; `refs` are those names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphArea {
    pub function: ObjectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<ObjectId>,
    pub from: String,
    pub to: String,
    /// Its number is the area, not the integral.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub area: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sum: Option<Sum>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<(String, ObjectId)>,
}

impl GraphArea {
    pub(crate) fn numbers(&self) -> Vec<&str> {
        let parts = self.sum.iter().map(|sum| sum.parts.as_str());
        [self.from.as_str(), self.to.as_str()]
            .into_iter()
            .chain(parts)
            .collect()
    }

    pub(crate) fn numbers_mut(&mut self) -> Vec<&mut String> {
        let parts = self.sum.iter_mut().map(|sum| &mut sum.parts);
        [&mut self.from, &mut self.to]
            .into_iter()
            .chain(parts)
            .collect()
    }

    /// The formula of the places that a sum chooses, with the names of `scope`.
    pub(crate) fn choice(&self, scope: &Scope) -> Option<Expr> {
        let mut scope = scope.clone();
        scope.params.push(STRIP.into());
        Expr::parse_in(self.sum.as_ref()?.at.as_ref()?, &scope).ok()
    }

    /// Every formula of it, as it is written.
    pub(crate) fn formulas_mut(&mut self) -> Vec<&mut String> {
        let parts =
            (self.sum.iter_mut()).flat_map(|sum| [&mut sum.parts].into_iter().chain(&mut sum.at));
        [&mut self.from, &mut self.to]
            .into_iter()
            .chain(parts)
            .collect()
    }

    pub(crate) fn dependencies(&self) -> Vec<ObjectId> {
        let named = self.refs.iter().map(|(_, id)| *id);
        (std::iter::once(self.function).chain(self.other))
            .chain(named)
            .collect()
    }

    pub(crate) fn map_dependencies(&mut self, new: &dyn Fn(ObjectId) -> ObjectId) {
        self.function = new(self.function);
        self.other = self.other.map(new);
        for (_, id) in &mut self.refs {
            *id = new(*id);
        }
    }
}

/// A region as it is drawn: its pieces, each with whether it lies below, and the two lines at its ends, or the strips of
/// a sum, which are drawn with their outlines unless they are narrower than one place of the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnArea {
    pub pieces: Vec<(bool, Vec<Vec2>)>,
    pub ends: Vec<[Vec2; 2]>,
    pub strips: bool,
    /// The places on the graphs whose heights the strips have.
    pub chosen: Vec<Vec2>,
}

/// One strip of a sum: from where to where, and the heights of both graphs that stand for it at its left and right side.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strip {
    from: f64,
    to: f64,
    f: [f64; 2],
    g: [f64; 2],
    /// Where both heights were taken, if it was at one place.
    at: Option<f64>,
}

impl Strip {
    fn heights(&self) -> [f64; 2] {
        [self.f[0] - self.g[0], self.f[1] - self.g[1]]
    }

    /// Where the two sides cross, as a part of the width.
    fn crossing(&self) -> Option<f64> {
        let [l, r] = self.heights();
        (l * r < 0.0).then_some(l / (l - r))
    }

    fn number(&self, area: bool) -> f64 {
        let ([l, r], width) = (self.heights(), self.to - self.from);
        match self.crossing().filter(|_| area) {
            Some(at) => 0.5 * width * (at * l.abs() + (1.0 - at) * r.abs()),
            None if area => 0.5 * width * (l + r).abs(),
            None => 0.5 * width * (l + r),
        }
    }

    fn pieces(&self) -> Vec<(bool, Vec<Vec2>)> {
        let [l, r] = self.heights();
        let corner = |k: usize, y: [f64; 2]| Vec2::new([self.from, self.to][k], y[k]);
        let [a, b, c, d] = [
            corner(0, self.g),
            corner(1, self.g),
            corner(1, self.f),
            corner(0, self.f),
        ];
        let Some(at) = self.crossing() else {
            return vec![(l + r < 0.0, vec![a, b, c, d])];
        };
        let middle = a + (b - a) * at;
        vec![(l < 0.0, vec![a, middle, d]), (r < 0.0, vec![middle, b, c])]
    }
}

/// Strips as one outline for each stretch on which they lie next to each other on the same side: where they are too narrow
/// to be told apart, a thousand of them are drawn as fast as one.
fn joined(strips: impl Iterator<Item = Strip>) -> Vec<(bool, Vec<Vec2>)> {
    let mut joined: Vec<(bool, Vec<Vec2>)> = Vec::new();
    // The strips that are being joined: the side they are on, where they end, and their heights on both graphs.
    let mut run: Option<(bool, f64, Vec<Vec2>, Vec<Vec2>)> = None;
    let mut close = |run: &mut Option<(bool, f64, Vec<Vec2>, Vec<Vec2>)>, more| {
        joined.extend(run.take().map(|(below, _, mut g, f)| {
            g.extend(f.into_iter().rev());
            (below, g)
        }));
        joined.extend::<Vec<_>>(more);
    };
    for strip in strips {
        if strip.crossing().is_some() {
            close(&mut run, strip.pieces());
            continue;
        }
        let below = strip.heights().iter().sum::<f64>() < 0.0;
        if !matches!(&run, Some((side, end, ..)) if *side == below && *end == strip.from) {
            close(&mut run, Vec::new());
        }
        let (_, end, g, f) = run.get_or_insert_with(|| (below, strip.to, Vec::new(), Vec::new()));
        *end = strip.to;
        for (k, x) in [strip.from, strip.to].into_iter().enumerate() {
            g.push(Vec2::new(x, strip.g[k]));
            f.push(Vec2::new(x, strip.f[k]));
        }
    }
    close(&mut run, Vec::new());
    joined
}

/// Where a function runs to as it comes near a place from one side.
enum Runs {
    To(f64),
    /// It grows without bound, upwards or down.
    Off(bool),
    /// It has no values there.
    Nowhere,
}

/// A region with the numbers it has now.
struct Region {
    f: Program,
    g: Option<Program>,
    /// The left and the right end, and whether they were given the other way round.
    from: f64,
    to: f64,
    turned: bool,
    area: bool,
    sum: Option<(Rule, usize)>,
    /// For `Rule::Point`, where each strip takes its height, from 0 to 1.
    chosen: Vec<f64>,
}

impl Region {
    fn width(&self) -> f64 {
        self.to - self.from
    }

    fn runs(&self, f: &dyn Fn(f64) -> f64, x: f64, way: f64) -> Runs {
        let [far, near, nearest] = BESIDE.map(|part| f(x + way * part * self.width()));
        if !nearest.is_finite() {
            return Runs::Nowhere;
        }
        let (first, last) = ((near - far).abs(), (nearest - near).abs());
        let still = PARAMETER_TOLERANCE.sqrt() * nearest.abs().max(1.0);
        if nearest.abs() > MAX_ABS_COORDINATE || last > still && last > 0.5 * first {
            return Runs::Off(nearest > near);
        }
        Runs::To(nearest)
    }

    /// The value at a place of the region. A single place without one has the value the function runs to there.
    fn at(&self, f: &dyn Fn(f64) -> f64, x: f64) -> f64 {
        let y = f(x);
        if y.is_finite() {
            return y;
        }
        let ways = [(-1.0, x > self.from), (1.0, x < self.to)];
        let mut found = ways.iter().filter(|(_, inside)| *inside).map(|(way, _)| {
            if let Runs::To(y) = self.runs(f, x, *way) {
                y
            } else {
                f64::NAN
            }
        });
        let first = found.next().unwrap_or(f64::NAN);
        let near = |y: f64| (y - first).abs() <= PARAMETER_TOLERANCE.sqrt() * y.abs().max(1.0);
        if found.all(near) {
            first
        } else {
            f64::NAN
        }
    }

    /// Works with the two graphs and the height of one above the other.
    fn with<T>(&self, work: impl FnOnce(&dyn Fn(f64) -> f64, &dyn Fn(f64) -> f64) -> T) -> T {
        let f = self.f.graph(0.0);
        match &self.g {
            Some(g) => work(&f, &g.graph(0.0)),
            None => work(&f, &|_| 0.0),
        }
    }

    /// The place on a strip where `k` is greatest; `None` when it grows without bound there, or has no values.
    fn greatest(&self, k: &dyn Fn(f64) -> f64, from: f64, to: f64, looks: usize) -> Option<f64> {
        let place = |i: usize| {
            if i == looks {
                to
            } else {
                from + (to - from) * i as f64 / looks as f64
            }
        };
        let mut seen: Vec<(f64, f64)> = Vec::with_capacity(looks + 1);
        for i in 0..=looks {
            let (x, y) = (place(i), k(place(i)));
            if y.is_finite() {
                seen.push((x, y));
                continue;
            }
            for (way, inside) in [(-1.0, i > 0), (1.0, i < looks)] {
                match self.runs(k, x, way) {
                    _ if !inside => {}
                    Runs::To(y) => seen.push((x + way * BESIDE[2] * self.width(), y)),
                    Runs::Off(true) | Runs::Nowhere => return None,
                    Runs::Off(false) => {}
                }
            }
        }
        let mut best = *seen.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        for three in seen.windows(3) {
            let [low, top, high] = [three[0], three[1], three[2]];
            // A bend between three places can hide no more than their own differences.
            let hidden = 2.0 * (top.1 - low.1).abs().max((top.1 - high.1).abs());
            if top.1 >= low.1 && top.1 >= high.1 && top.1 + hidden > best.1 {
                let x = summit(k, low.0, high.0);
                if k(x) > best.1 {
                    best = (x, k(x));
                }
            }
        }
        let ways = [(-1.0, best.0 > from), (1.0, best.0 < to)];
        let bounded = ways
            .iter()
            .all(|(way, inside)| !inside || !matches!(self.runs(k, best.0, *way), Runs::Off(true)));
        (bounded && best.1.abs() <= MAX_ABS_COORDINATE).then_some(best.0)
    }

    /// The strips of its sum; `None` for one whose height does not exist.
    fn strips(&self, rule: Rule, parts: usize) -> Vec<Option<Strip>> {
        self.with(|f, g| {
            let looks = (LOOKS / parts).max(LEAST_LOOKS);
            let side = |i: usize| {
                if i == parts {
                    self.to
                } else {
                    self.from + self.width() * i as f64 / parts as f64
                }
            };
            let strip = |i: usize| {
                let (from, to) = (side(i), side(i + 1));
                let height = |x: f64| {
                    let h = f(x) - g(x);
                    if self.area {
                        h.abs()
                    } else {
                        h
                    }
                };
                let places = match rule {
                    Rule::Left => [from; 2],
                    Rule::Right => [to; 2],
                    Rule::Middle => [0.5 * (from + to); 2],
                    Rule::Trapezoid => [from, to],
                    Rule::Point if self.chosen[i] == 1.0 => [to; 2],
                    Rule::Point => [from + (to - from) * self.chosen[i]; 2],
                    Rule::Lower => [self.greatest(&|x| -height(x), from, to, looks)?; 2],
                    Rule::Upper => [self.greatest(&height, from, to, looks)?; 2],
                };
                let strip = Strip {
                    from,
                    to,
                    f: places.map(|x| self.at(f, x)),
                    g: places.map(|x| self.at(g, x)),
                    at: (rule != Rule::Trapezoid).then_some(places[0]),
                };
                strip.number(false).is_finite().then_some(strip)
            };
            (0..parts).map(strip).collect()
        })
    }

    /// Places where the height changes its sign, found between `count` places from `from` to `to`.
    fn crossings(&self, h: &dyn Fn(f64) -> f64, from: f64, to: f64, count: usize) -> Vec<f64> {
        let place = |i: usize| from + (to - from) * i as f64 / count as f64;
        let mut last = (from, h(from));
        let mut found = Vec::new();
        for i in 1..=count {
            let here = (place(i), h(place(i)));
            if last.1 * here.1 < 0.0 {
                found.push(crossing(h, last, here));
            }
            if here.1 != 0.0 && here.1.is_finite() {
                last = here;
            }
        }
        found
    }

    /// The number written at it.
    fn number(&self) -> Option<f64> {
        let number = match self.sum {
            Some((rule, parts)) => {
                let strips: Option<Vec<Strip>> = self.strips(rule, parts).into_iter().collect();
                let numbers = strips?.into_iter().map(|s| s.number(self.area));
                let (sum, size) =
                    numbers.fold((0.0, 0.0), |(sum, size), n| (sum + n, size + n.abs()));
                // Strips that cancel leave the last digits of their sizes.
                if sum.abs() <= RELATIVE_TOLERANCE * size {
                    0.0
                } else {
                    sum
                }
            }
            None => self.with(|f, g| {
                let h = |x: f64| f(x) - g(x);
                if !self.area {
                    return integrate(&h, self.from, self.to);
                }
                let mut ends = vec![self.from];
                ends.extend(self.crossings(&h, self.from, self.to, LOOKS));
                ends.push(self.to);
                through(&|x| h(x).abs(), &ends)
            })?,
        };
        let number = if self.turned && !self.area {
            -number
        } else {
            number
        };
        // The minus of nothing is nothing.
        number.is_finite().then_some(number + 0.0)
    }

    /// Where its number is written: in the middle of what is drawn, or of its stretch when there is no such; under a single
    /// graph `aside` of the axis, on the side where less of it lies, so that it covers none of the strips.
    fn middle(&self, aside: f64) -> Vec2 {
        self.with(|f, g| {
            let (mut weight, mut sum, mut above) = (0.0, Vec2::ZERO, 0.0);
            for i in 0..MIDDLE {
                let x = self.from + self.width() * (i as f64 + 0.5) / MIDDLE as f64;
                let (f, g) = (f(x), g(x));
                let height = (f - g).abs();
                weight += height;
                above += f - g;
                sum = sum + Vec2::new(x, 0.5 * (f + g)) * height;
            }
            let middle = sum * (1.0 / weight);
            if self.g.is_none() && middle.x.is_finite() {
                return Vec2::new(middle.x, if above < 0.0 { aside } else { -aside });
            }
            if middle.is_finite() && middle.y.abs() <= MAX_ABS_COORDINATE {
                return middle;
            }
            let x = 0.5 * (self.from + self.to);
            let y = 0.5 * (f(x) + g(x));
            Vec2::new(x, if y.is_finite() { y } else { -aside })
        })
    }

    /// The region between two places of it, cut where the graphs cross, where they jump over each other and where one of them
    /// has no value.
    fn pieces(&self, from: f64, to: f64, columns: usize) -> Vec<(bool, Vec<Vec2>)> {
        self.with(|f, g| {
            let h = |x: f64| f(x) - g(x);
            let bound = |y: f64| y.clamp(-MAX_ABS_COORDINATE, MAX_ABS_COORDINATE);
            // The places of the piece that is being followed, and its two sides.
            let mut open: Vec<[f64; 3]> = Vec::new();
            let mut pieces = Vec::new();
            let mut close = |open: &mut Vec<[f64; 3]>| {
                let below = open.iter().map(|[_, f, g]| f - g).sum::<f64>() < 0.0;
                if open.len() > 1 {
                    let upper = open.iter().map(|[x, f, _]| Vec2::new(*x, *f));
                    let lower = open.iter().rev().map(|[x, _, g]| Vec2::new(*x, *g));
                    pieces.push((below, upper.chain(lower).collect()));
                }
                open.clear();
            };
            for i in 0..=columns {
                let x = from + (to - from) * i as f64 / columns as f64;
                let here = [x, bound(self.at(f, x)), bound(self.at(g, x))];
                if here.iter().any(|v| v.is_nan()) {
                    close(&mut open);
                    continue;
                }
                let height = here[1] - here[2];
                if let Some(last) = open.last().copied() {
                    let before = last[1] - last[2];
                    if height == 0.0 && before != 0.0 {
                        open.push(here);
                        close(&mut open);
                    }
                    if before * height < 0.0 {
                        let at = crossing(&h, (last[0], before), (x, height));
                        for way in [-1.0, 1.0] {
                            let beside = at + way * BESIDE[2] * self.width();
                            let sides = [at, bound(f(beside)), bound(g(beside))];
                            if sides.iter().all(|v| v.is_finite()) {
                                open.push(sides);
                            }
                            if way < 0.0 {
                                close(&mut open);
                            }
                        }
                    }
                }
                open.push(here);
            }
            close(&mut open);
            pieces
        })
    }
}

/// The highest place of `k` between two others that are lower than one between them.
fn summit(k: &dyn Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    let part = 0.5 * (5.0_f64.sqrt() - 1.0);
    let height = |x: f64| {
        let y = k(x);
        if y.is_finite() {
            y
        } else {
            f64::NEG_INFINITY
        }
    };
    let (mut a, mut b) = (high - part * (high - low), low + part * (high - low));
    let (mut at_a, mut at_b) = (height(a), height(b));
    for _ in 0..NARROWINGS {
        if at_a > at_b {
            (high, b, at_b) = (b, a, at_a);
            a = high - part * (high - low);
            at_a = height(a);
        } else {
            (low, a, at_a) = (a, b, at_b);
            b = low + part * (high - low);
            at_b = height(b);
        }
    }
    if at_a > at_b {
        a
    } else {
        b
    }
}

/// Where `h` changes its sign between two places at which it has different ones.
fn crossing(h: &dyn Fn(f64) -> f64, mut low: (f64, f64), mut high: (f64, f64)) -> f64 {
    loop {
        let x = 0.5 * (low.0 + high.0);
        if x <= low.0 || x >= high.0 {
            return x;
        }
        let y = h(x);
        if y == 0.0 || !y.is_finite() {
            return x;
        }
        if y * low.1 > 0.0 {
            low = (x, y);
        } else {
            high = (x, y);
        }
    }
}

/// What of a ring lies within a rectangle. What is cut off leaves an edge along the side it was cut at.
fn clipped(ring: Vec<Vec2>, min: Vec2, max: Vec2) -> Vec<Vec2> {
    let sides: [&dyn Fn(Vec2) -> f64; 4] =
        [&|p| p.x - min.x, &|p| max.x - p.x, &|p| p.y - min.y, &|p| {
            max.y - p.y
        }];
    sides.into_iter().fold(ring, |ring, inside| {
        let mut kept = Vec::with_capacity(ring.len());
        for (i, p) in ring.iter().enumerate() {
            let before = ring[(i + ring.len() - 1) % ring.len()];
            let (was, is) = (inside(before), inside(*p));
            if (was < 0.0) != (is < 0.0) {
                kept.push(before + (*p - before) * (was / (was - is)));
            }
            if is >= 0.0 {
                kept.push(*p);
            }
        }
        kept
    })
}

fn refused(message: impl Into<String>) -> GeometryError {
    GeometryError::Refused(message.into())
}

impl Construction {
    /// Adds a region. The names in its formulas are looked up in the figure; what `area` says of them is not read.
    pub fn add_graph_area(&mut self, area: GraphArea) -> Result<ObjectId, GeometryError> {
        let area = self.read_graph_area(area)?;
        self.push_object(ObjectKind::GraphArea(area))
    }

    /// Gives a region other ends, another rule or another number.
    pub fn set_graph_area(&mut self, id: ObjectId, area: GraphArea) -> Result<(), GeometryError> {
        let area = self.read_graph_area(area)?;
        let at = (self.objects.iter())
            .position(|o| o.id == id && matches!(o.kind, ObjectKind::GraphArea(_)))
            .ok_or(GeometryError::UnknownObject(id))?;
        let later = |of: &ObjectId| *of >= id;
        if let Some(of) = area.dependencies().into_iter().find(later) {
            let name = self.get(of).and_then(|o| o.label.clone());
            return Err(refused(format!(
                "{} was made after this region: make the region again",
                name.unwrap_or_else(|| format!("#{}", of.0))
            )));
        }
        let kept = std::mem::replace(
            &mut self.objects[at].kind,
            ObjectKind::GraphArea(area.clone()),
        );
        self.check_graph_area(id, &area).inspect_err(|_| {
            self.objects[at].kind = kept;
        })
    }

    fn read_graph_area(&self, mut area: GraphArea) -> Result<GraphArea, GeometryError> {
        self.require_plane()?;
        let mut names = BTreeMap::new();
        for number in area.numbers_mut() {
            *number = number.trim().to_string();
            for (name, id) in self.names_in_number(number)? {
                names.insert(id, name);
            }
        }
        area.refs = names.into_iter().map(|(id, name)| (name, id)).collect();
        for id in std::iter::once(area.function).chain(area.other) {
            let kind = &self.get(id).ok_or(GeometryError::UnknownObject(id))?.kind;
            if !matches!(kind, ObjectKind::Function { .. }) {
                return Err(refused("a region lies under the graph of a function"));
            }
        }
        if area.other == Some(area.function) {
            return Err(refused("a region between graphs needs two of them"));
        }
        if let Some(at) = area.sum.as_mut().and_then(|sum| sum.at.as_mut()) {
            *at = at.trim().to_string();
        }
        self.choice(None, &area)?;
        Ok(area)
    }

    /// The formula by which a sum chooses its places, read as the object `id` reads it.
    pub(crate) fn choice(
        &self,
        id: Option<ObjectId>,
        area: &GraphArea,
    ) -> Result<Option<Expr>, GeometryError> {
        let (rule, at) = match &area.sum {
            Some(sum) => (sum.rule, &sum.at),
            None => return Ok(None),
        };
        if at.is_some() != (rule == Rule::Point) {
            return Err(refused(
                "a sum at chosen points needs to know which they are",
            ));
        }
        let (mut scope, _) = self.expr_context(id);
        scope.params.push(STRIP.into());
        let read = |text: &String| crate::named::number_in(text, &scope).map_err(refused);
        at.as_ref().map(read).transpose()
    }

    /// Checks a region of a file, or one that has been changed.
    pub(crate) fn check_graph_area(
        &self,
        id: ObjectId,
        area: &GraphArea,
    ) -> Result<(), GeometryError> {
        let graph = |id: &ObjectId| {
            let kind = self.get(*id).map(|o| &o.kind);
            matches!(kind, Some(ObjectKind::Function { .. }))
        };
        self.require_plane()?;
        if !graph(&area.function)
            || area
                .other
                .is_some_and(|id| !graph(&id) || id == area.function)
        {
            return Err(GeometryError::InvalidProject(
                "a region lies between the graphs of functions".into(),
            ));
        }
        self.choice(Some(id), area)?;
        if !area.refs.is_empty() {
            return self.check_named(id);
        }
        self.numbers_now(id, &HashMap::new()).map(|_| ())
    }

    /// The region `id` with the numbers it has now, or why there is none.
    fn region_now(
        &self,
        id: ObjectId,
        area: &GraphArea,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Region, String> {
        let numbers = self.numbers_now(id, positions).map_err(|e| e.to_string())?;
        for (number, end) in numbers.iter().zip([&area.from, &area.to]) {
            if !number.is_finite() || number.abs() > MAX_ABS_COORDINATE {
                return Err(format!("{end} is not defined now"));
            }
        }
        let sum = match &area.sum {
            Some(Sum { rule, parts, .. }) => {
                let count = numbers.last().copied().unwrap_or(f64::NAN).round();
                if !(1.0..=MAX_PARTS).contains(&count) {
                    return Err(format!(
                        "a sum has 1 to {MAX_PARTS} parts, and {parts} is none"
                    ));
                }
                Some((*rule, count as usize))
            }
            None => None,
        };
        let mut chosen = Vec::new();
        if let Some(formula) = self.choice(Some(id), area).map_err(|e| e.to_string())? {
            let (_, earlier) = self.expr_context(Some(id));
            let mut env = self.expr_env(&earlier);
            for strip in 1..=sum.map_or(0, |(_, count)| count) {
                env.params.insert(STRIP, strip as f64);
                let at = formula.eval_in(f64::NAN, &env);
                if !(0.0..=1.0).contains(&at) {
                    return Err(format!(
                        "a point of a strip is chosen from 0, its left end, to 1, its right one: strip {strip} has none there"
                    ));
                }
                chosen.push(at);
            }
        }
        let program = |id: ObjectId| {
            let (scope, earlier) = self.expr_context(Some(id));
            let env: Env = self.expr_env(&earlier);
            let Some(ObjectKind::Function { expression }) = self.get(id).map(|o| &o.kind) else {
                return None;
            };
            Some(Expr::parse_in(expression, &scope).ok()?.program(&env))
        };
        let gone = || "the function is not defined now".to_string();
        Ok(Region {
            f: program(area.function).ok_or_else(gone)?,
            g: area
                .other
                .map(|id| program(id).ok_or_else(gone))
                .transpose()?,
            from: numbers[0].min(numbers[1]),
            to: numbers[0].max(numbers[1]),
            turned: numbers[0] > numbers[1],
            area: area.area,
            sum,
            chosen,
        })
    }

    /// The number of a region and where it is written at `pixels_per_unit`.
    pub(crate) fn graph_area_value(
        &self,
        id: ObjectId,
        area: &GraphArea,
        positions: &HashMap<ObjectId, Vec2>,
        pixels_per_unit: f64,
    ) -> (Option<f64>, Option<Vec2>) {
        let aside = ASIDE_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        self.region_now(id, area, positions)
            .map_or((None, None), |region| {
                (region.number(), Some(region.middle(aside)))
            })
    }

    /// Why a region has no number now.
    pub fn graph_area_problem(&self, id: ObjectId) -> Option<String> {
        let ObjectKind::GraphArea(area) = &self.get(id)?.kind else {
            return None;
        };
        let region = match self.region_now(id, area, &self.positions_for(area)) {
            Ok(region) => region,
            Err(problem) => return Some(problem),
        };
        let none = region.number().is_none();
        none.then(|| match region.sum {
            Some((rule @ (Rule::Lower | Rule::Upper), _)) => format!(
                "there is no {}: the function has no values, or no bound, on some part",
                rule.name()
            ),
            Some((rule, _)) => format!("there is no {}: the function has no value it asks for", rule.name()),
            None => "there is no number: the function has no values somewhere between the ends, or grows without a bound that counts".into(),
        })
    }

    /// What is written before the number of a region: its name, if it has one, and which number it is.
    pub(crate) fn graph_area_name(&self, id: ObjectId, area: &GraphArea) -> String {
        let number = if area.area { "area" } else { "integral" };
        let words = match &area.sum {
            Some(Sum { rule, .. }) => {
                let numbers = self.numbers_now(id, &self.positions_for(area));
                let numbers = numbers.unwrap_or_default();
                let count = numbers.last().copied().unwrap_or(f64::NAN).round();
                let of = if area.area { "area, " } else { "" };
                format!("{of}{} (n = {count})", rule.name())
            }
            None => number.to_string(),
        };
        match self.get(id).and_then(|o| o.label.as_ref()) {
            Some(name) => format!("{name}: {words}"),
            None => words,
        }
    }

    /// How a region is drawn within a picture that is `columns` places wide; `None` while its ends are not defined.
    pub fn graph_area(
        &self,
        id: ObjectId,
        frame: (Vec2, Vec2),
        columns: usize,
    ) -> Option<DrawnArea> {
        let ObjectKind::GraphArea(area) = &self.get(id)?.kind else {
            return None;
        };
        let region = self.region_now(id, area, &self.positions_for(area)).ok()?;
        let beyond = (frame.1 - frame.0) * MARGIN;
        let (min, max) = (frame.0 - beyond, frame.1 + beyond);
        let (from, to) = (region.from.max(min.x), region.to.min(max.x));
        let place = (frame.1.x - frame.0.x) / columns as f64;
        let narrow = |parts: usize| region.width() / (parts as f64) < place;
        let mut chosen = Vec::new();
        let (pieces, ends) = match region.sum {
            _ if from >= to => (Vec::new(), Vec::new()),
            Some((rule, parts)) => {
                let strips = region.strips(rule, parts).into_iter().flatten();
                let seen = strips.filter(|s| s.to > from && s.from < to);
                let pieces = if narrow(parts) {
                    joined(seen)
                } else {
                    let seen: Vec<Strip> = seen.collect();
                    for (at, s) in seen.iter().filter_map(|s| Some((s.at?, s))) {
                        chosen.push(Vec2::new(at, s.f[0]));
                        chosen.extend(region.g.as_ref().map(|_| Vec2::new(at, s.g[0])));
                    }
                    chosen.retain(|p| (min.y..=max.y).contains(&p.y));
                    seen.iter().flat_map(Strip::pieces).collect()
                };
                (pieces, Vec::new())
            }
            None => {
                let columns = (to - from) / place;
                let ends = [region.from, region.to].map(|x| {
                    let height =
                        |f: &dyn Fn(f64) -> f64| Vec2::new(x, region.at(f, x).clamp(min.y, max.y));
                    region.with(|f, g| [height(g), height(f)])
                });
                let seen = |end: &[Vec2; 2]| {
                    let within = end[0].x >= from && end[0].x <= to;
                    within && end[0].is_finite() && end[1].is_finite()
                };
                (
                    region.pieces(from, to, (columns.ceil() as usize).max(2)),
                    ends.into_iter().filter(seen).collect(),
                )
            }
        };
        Some(DrawnArea {
            pieces: (pieces.into_iter())
                .map(|(below, ring)| (below, clipped(ring, min, max)))
                .filter(|(_, ring)| ring.len() > 2)
                .collect(),
            ends,
            chosen,
            strips: region.sum.is_some_and(|(_, parts)| !narrow(parts)),
        })
    }

    /// The corners of the picture that shows the region `id`: from end to end and as high as it is, up to `TALLEST`.
    pub fn graph_area_frame(&self, id: ObjectId) -> Option<[Vec2; 2]> {
        let ObjectKind::GraphArea(area) = &self.get(id)?.kind else {
            return None;
        };
        let region = self.region_now(id, area, &self.positions_for(area)).ok()?;
        let most = TALLEST * (region.to - region.from);
        let frame = (Vec2::new(region.from, -most), Vec2::new(region.to, most));
        let drawn = self.graph_area(id, frame, MIDDLE)?;
        let heights = (drawn.pieces.iter()).flat_map(|(_, ring)| ring.iter().map(|p| p.y));
        let heights: Vec<f64> = heights.map(|y| y.clamp(-most, most)).collect();
        let low = heights.iter().copied().reduce(f64::min)?;
        let high = heights.iter().copied().reduce(f64::max)?;
        Some([Vec2::new(region.from, low), Vec2::new(region.to, high)])
    }

    /// The regions that have no ends now, or no strips.
    pub(crate) fn undefined_graph_areas(&self) -> Vec<ObjectId> {
        let undefined = |o: &&crate::GeometryObject| match &o.kind {
            ObjectKind::GraphArea(area) => {
                (self.region_now(o.id, area, &self.positions_for(area))).is_err()
            }
            _ => false,
        };
        self.objects
            .iter()
            .filter(undefined)
            .map(|o| o.id)
            .collect()
    }

    /// The places of the points when the formulas of a region ask for some.
    fn positions_for(&self, area: &GraphArea) -> HashMap<ObjectId, Vec2> {
        if area.refs.is_empty() {
            HashMap::new()
        } else {
            self.positions()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn area(function: ObjectId, from: &str, to: &str) -> GraphArea {
        GraphArea {
            function,
            other: None,
            from: from.into(),
            to: to.into(),
            area: false,
            sum: None,
            refs: Vec::new(),
        }
    }

    fn sum(rule: Rule, parts: &str) -> Option<Sum> {
        Some(Sum {
            rule,
            parts: parts.into(),
            at: None,
        })
    }

    fn number(c: &Construction, id: ObjectId) -> Option<f64> {
        let all = c.measurements(50.0);
        all.iter().find(|m| m.id == id).and_then(|m| m.value)
    }

    /// The number of a region under `formula`.
    fn under(formula: &str, change: impl FnOnce(&mut GraphArea)) -> Option<f64> {
        let mut c = Construction::new();
        let f = c.add_formula(formula).unwrap();
        let mut region = area(f, "0", "3");
        change(&mut region);
        let id = c.add_graph_area(region).unwrap();
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.objects, c.objects);
        assert_eq!(c.graph_area_problem(id).is_none(), number(&c, id).is_some());
        number(&c, id)
    }

    fn near(found: Option<f64>, wanted: f64) {
        let found = found.expect("a number");
        assert!((found - wanted).abs() < 1e-9, "{found} is not {wanted}");
    }

    #[test]
    fn the_numbers_of_a_parabola() {
        near(under("x^2", |_| {}), 9.0);
        near(
            under("x^2", |a| (a.from, a.to) = ("3".into(), "0".into())),
            -9.0,
        );
        for (rule, wanted) in [
            (Rule::Lower, 6.875),
            (Rule::Upper, 11.375),
            (Rule::Left, 6.875),
            (Rule::Right, 11.375),
            (Rule::Middle, 8.9375),
            (Rule::Trapezoid, 9.125),
        ] {
            near(under("x^2", |a| a.sum = sum(rule, "6")), wanted);
        }
    }

    #[test]
    fn lower_and_upper_sums_look_inside_the_strips() {
        let half = |a: &mut GraphArea| a.to = "pi".into();
        near(under("sin(x)", half), 2.0);
        for (rule, wanted) in [(Rule::Lower, 0.0), (Rule::Upper, PI)] {
            let found = under("sin(x)", |a| {
                half(a);
                a.sum = sum(rule, "1");
            });
            near(found, wanted);
        }
        // The value 1 is run to but not reached.
        near(
            under("x - floor(x)", |a| a.sum = sum(Rule::Upper, "1")),
            3.0,
        );
        near(under("floor(x)", |a| a.sum = sum(Rule::Lower, "3")), 3.0);
        assert_eq!(under("1/x", |a| a.sum = sum(Rule::Upper, "4")), None);
        near(under("1/x", |a| a.sum = sum(Rule::Lower, "1")), 1.0);
        assert_eq!(under("ln(x)", |a| a.sum = sum(Rule::Lower, "4")), None);
    }

    #[test]
    fn what_has_no_integral_has_no_number() {
        let both = |a: &mut GraphArea| (a.from, a.to) = ("-1".into(), "1".into());
        assert_eq!(under("1/x", both), None);
        assert_eq!(under("sqrt(x)", both), None);
        assert_eq!(under("x^2", |a| a.sum = sum(Rule::Left, "0")), None);
        near(under("abs(x)/x", both), 0.0);
    }

    #[test]
    fn an_area_counts_what_lies_below_as_well() {
        let whole = |a: &mut GraphArea| (a.from, a.to) = ("0".into(), "2pi".into());
        near(under("sin(x)", whole), 0.0);
        let found = under("sin(x)", |a| {
            whole(a);
            a.area = true;
        });
        near(found, 4.0);
        // Two triangles, as they are drawn.
        let found = under("x - 1", |a| {
            (a.area, a.sum) = (true, sum(Rule::Trapezoid, "1"));
        });
        near(found, 2.5);
    }

    #[test]
    fn a_region_follows_sliders_points_and_graphs() {
        let mut c = Construction::new();
        c.set_parameter(crate::Parameter {
            name: "n".into(),
            value: 6.0,
            min: 1.0,
            max: 20.0,
            step: None,
        })
        .unwrap();
        let f = c.add_formula("f(x) = x^2").unwrap();
        let g = c.add_formula("g(x) = 2x").unwrap();
        let a = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        c.set_label(a, Some("A".into())).unwrap();
        let mut region = area(f, "x(A)", "3");
        region.sum = sum(Rule::Upper, "n");
        let id = c.add_graph_area(region.clone()).unwrap();
        near(number(&c, id), 11.375);
        assert_eq!(c.measure_name(id), "upper sum (n = 6)");
        c.set_label(id, Some("S".into())).unwrap();
        assert_eq!(c.measure_name(id), "S: upper sum (n = 6)");
        let text = c.add_text("S = {S:3}", Vec2::ZERO, None).unwrap();
        assert_eq!(c.live_texts()[&text].shown, "S = 11.375");
        c.move_point(a, Vec2::new(3.0, 1.0)).unwrap();
        near(number(&c, id), 0.0);
        c.set_label(a, Some("B".into())).unwrap();
        let ObjectKind::GraphArea(now) = &c.get(id).unwrap().kind else {
            unreachable!()
        };
        assert_eq!((now.from.as_str(), now.refs.len()), ("x(B)", 1));
        // Between two graphs, from where they cross to where they cross again.
        let mut between = area(f, "0", "2");
        between.other = Some(g);
        c.set_graph_area(id, between).unwrap();
        near(number(&c, id), -4.0 / 3.0);
        assert!(Construction::from_json(&c.to_json().unwrap()).is_ok());
        assert!(c.add_graph_area(area(a, "0", "1")).is_err());
        assert!(c.add_graph_area(area(f, "x", "1")).is_err());
        assert_eq!(c.remove_object(g).unwrap(), [g, id]);
        assert_eq!(c.live_texts()[&text].shown, "S = ?");
    }

    #[test]
    fn a_region_is_drawn_above_and_below() {
        let mut c = Construction::new();
        let f = c.add_formula("x^2 - 1").unwrap();
        let id = c.add_graph_area(area(f, "0", "2")).unwrap();
        let frame = (Vec2::new(-4.0, -4.0), Vec2::new(4.0, 4.0));
        let drawn = c.graph_area(id, frame, 400).unwrap();
        let size = |ring: &[Vec2]| {
            let twice = (0..ring.len()).map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                a.x * b.y - b.x * a.y
            });
            0.5 * twice.sum::<f64>().abs()
        };
        let sizes: Vec<(bool, f64)> = (drawn.pieces.iter())
            .map(|(below, ring)| (*below, size(ring)))
            .collect();
        assert_eq!((sizes.len(), drawn.ends.len()), (2, 2));
        for ((below, size), (wanted, number)) in sizes
            .into_iter()
            .zip([(true, 2.0 / 3.0), (false, 4.0 / 3.0)])
        {
            assert_eq!(below, wanted);
            assert!((size - number).abs() < 1e-3, "{size} is not {number}");
        }
    }
    #[test]
    fn narrow_strips_are_drawn_as_one() {
        let mut c = Construction::new();
        let f = c.add_formula("x^2 - 1").unwrap();
        let mut region = area(f, "-2", "2");
        region.sum = sum(Rule::Middle, "1000");
        let id = c.add_graph_area(region).unwrap();
        let drawn = |wide: f64, columns| {
            let frame = (Vec2::new(-wide, -9.0), Vec2::new(wide, 9.0));
            let drawn = c.graph_area(id, frame, columns).unwrap();
            let points: usize = drawn.pieces.iter().map(|(_, ring)| ring.len()).sum();
            (drawn.pieces.len(), points, drawn.strips)
        };
        assert_eq!(drawn(4.0, 400), (3, 4000, false));
        assert_eq!(drawn(4.0, 4000), (1000, 4000, true));
    }

    #[test]
    fn a_region_lies_under_the_graph_of_an_integral() {
        let mut c = Construction::new();
        c.add_formula("f(x) = 3x^2 - 3").unwrap();
        // x^3 - 3x, which is above the axis from -1.73 to 0 and below it from there to 1.73.
        let sum_of = c.add_formula("integral(f, 0, x)").unwrap();
        let root = 3.0_f64.sqrt();
        for (to, both) in [(root, 4.5), (2.0, 2.25 + 2.5)] {
            let mut region = area(sum_of, "-sqrt(3)", &to.to_string());
            region.area = true;
            let id = c.add_graph_area(region).unwrap();
            assert!((number(&c, id).expect("an area") - both).abs() < 1e-9);
        }
    }

    #[test]
    fn a_sum_takes_its_heights_where_it_is_told_to() {
        let at = |place: &str| {
            under("x^2", |a| {
                a.sum = sum(Rule::Point, "6");
                a.sum.as_mut().unwrap().at = Some(place.into());
            })
        };
        near(at("0"), 6.875);
        near(at("1"), 11.375);
        near(at("1/2"), 8.9375);
        // Another place on every strip: its left end on the first three, its right end on the others.
        let ends = [0.0, 0.5, 1.0, 2.0, 2.5, 3.0_f64];
        near(
            at("if(i <= 3, 0, 1)"),
            ends.iter().map(|x| 0.5 * x * x).sum(),
        );
        let anywhere = at("abs(fractionalPart(1000sin(i)))").unwrap();
        assert!(6.875 < anywhere && anywhere < 11.375);
        assert_eq!(at("i"), None);

        let mut c = Construction::new();
        let slide = |c: &mut Construction, value: f64| {
            c.set_parameter(crate::Parameter {
                name: "t".into(),
                value,
                min: 0.0,
                max: 1.0,
                step: None,
            })
            .unwrap();
        };
        slide(&mut c, 0.0);
        let f = c.add_formula("f(x) = x^2").unwrap();
        let mut region = area(f, "0", "3");
        region.sum = Some(Sum {
            rule: Rule::Point,
            parts: "3".into(),
            at: Some(" t ".into()),
        });
        let id = c.add_graph_area(region.clone()).unwrap();
        near(number(&c, id), 5.0);
        slide(&mut c, 1.0);
        near(number(&c, id), 14.0);
        let frame = (Vec2::new(-1.0, -10.0), Vec2::new(4.0, 10.0));
        let chosen = c.graph_area(id, frame, 400).unwrap().chosen;
        assert_eq!(chosen, [1.0, 2.0, 3.0].map(|x| Vec2::new(x, x * x)));
        assert!(c.remove_parameter("t").is_err());
        // Nothing else is chosen from, and no other rule chooses.
        for (rule, at) in [
            (Rule::Point, None),
            (Rule::Left, Some("0")),
            (Rule::Point, Some("x")),
            (Rule::Point, Some("s")),
        ] {
            let mut other = region.clone();
            other.sum = sum(rule, "3");
            other.sum.as_mut().unwrap().at = at.map(str::to_string);
            assert!(c.set_graph_area(id, other).is_err(), "{rule:?} at {at:?}");
        }
    }

    #[test]
    fn the_number_stands_beside_the_axis() {
        let mut c = Construction::new();
        let f = c.add_formula("x^2").unwrap();
        let g = c.add_formula("-1").unwrap();
        for (id, up) in [(f, -1.0), (g, 1.0)] {
            c.add_graph_area(area(id, "-1", "1")).unwrap();
            let anchor = c.measurements(50.0).last().unwrap().anchor;
            assert!((anchor - Vec2::new(0.0, up * ASIDE_PX / 50.0)).length() < 1e-9);
        }
    }

    #[test]
    fn halves_that_cancel_leave_nothing() {
        let whole = |a: &mut GraphArea| a.to = "2pi".into();
        assert_eq!(under("2sin(x)", whole), Some(0.0));
        for rule in [Rule::Left, Rule::Middle, Rule::Trapezoid] {
            let found = under("2sin(x)", |a| {
                whole(a);
                a.sum = sum(rule, "10");
            });
            assert_eq!(found, Some(0.0));
        }
    }

    #[test]
    fn a_picture_has_room_for_a_region() {
        let mut c = Construction::new();
        let f = c.add_formula("f(x) = x^2/3").unwrap();
        let id = c.add_graph_area(area(f, "0", "3")).unwrap();
        let corners = c.graph_area_frame(id).unwrap();
        assert_eq!(corners, [Vec2::new(0.0, 0.0), Vec2::new(3.0, 3.0)]);
        let scene = crate::export::build_scene(&c).unwrap();
        assert!(scene.min.x < 0.0 && scene.max.x > 3.0 && scene.max.y > 3.0);
        // A strip a pole goes through has no bound, so the picture is only so high.
        let g = c.add_formula("1/x").unwrap();
        let pole = c.add_graph_area(area(g, "-1", "1")).unwrap();
        let [low, high] = c.graph_area_frame(pole).unwrap();
        assert_eq!((low.y, high.y), (-6.0, 6.0));
        c.set_graph_area(pole, area(g, "2", "2")).unwrap();
        assert_eq!(c.graph_area_frame(pole), None);
        assert_eq!(c.graph_area_frame(g), None);
    }

    #[test]
    fn regions_are_of_the_flat_plane() {
        let mut c = Construction::new();
        let f = c.add_formula("x^2").unwrap();
        let id = c.add_graph_area(area(f, "0", "1")).unwrap();
        for k in [-1.0, 1.0] {
            assert_eq!(c.bend_blockers(k, false).objects, [f, id]);
        }
        for family in [
            crate::geometry::GeometryFamily::Minkowski,
            crate::geometry::GeometryFamily::Riemannian,
        ] {
            assert!(c.switch_blockers(family).objects.contains(&id));
        }
    }
}
