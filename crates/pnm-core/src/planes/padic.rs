//! The p-adic plane: a coordinate is a whole number by its digits to the base `p`, the last one first, and two numbers are close
//! when many of these agree.
//!
//! It is drawn as a square of `p × p` squares, one for each last digit of `x` and of `y`, each of them again `p × p` squares for
//! the digit before, and so on. Two points are `p^-k` apart when the smallest square that has both is `k` levels deep. So
//! circles are these squares, every point in one is its centre, and of two circles one is inside the other or they are apart.
//! Of the three sides of a triangle the two longer ones are equal.
//!
//! Numbers are kept mod a power of `p`, each with the count of its digits that are known. What is computed from them has
//! fewer: dividing by `p` takes one away. Nothing is said of the others. The last digits alone are the plane over the
//! integers mod `p` (see `finite`), and the squares of the first level stand as its points do.

use super::raised::{dressed, figure, ground};
use super::{Built, Drawn, Plane};
use crate::export::{Scene, ScenePath};
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Style, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The prime a new plane has.
const USUAL: i64 = 3;
/// Half the side of the square that is the plane, for every prime.
const HALF: f64 = 5.0;
/// How much of a square its `p × p` squares take, along a side.
const FILLED: f64 = 0.85;
/// The smallest square that is drawn, in pixels: of the plane itself, and of a line.
const GRID_PX: f64 = 8.0;
const LINE_PX: f64 = 3.0;
/// The size from which squares come in on the screen, of the plane and of a line. They are there in full at twice that, before
/// the next ones come: no square takes as much as half of the one it is in.
const COME_PX: f64 = 12.0;
const LINE_COME_PX: f64 = 2.0;
/// The most squares a line is drawn with when nobody says which part of it is seen, and the most of anything that are
/// looked through at one level.
const MOST_SQUARES: i64 = 800;
const MOST_SEEN: usize = 20_000;
/// The same for the squares and the lines in space.
const MOST_GROUND: i64 = 1_100;
const MOST_RAISED: i64 = 130;
/// How high the tree is beside the side of the square, and how much is left to go up after each digit.
const HEIGHT: f64 = 0.6;
const LEFT: f64 = 0.55;
/// The strengths of the squares and of the branches of the plane itself in space, and of the branches of the figure.
const SQUARES: f64 = 0.35;
const TWIGS: f64 = 0.2;
const BRANCHES: f64 = 0.7;
/// The width of an export, whose pixels the sizes in it are in.
const EXPORT_PX: f64 = 1200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Padic {
    pub p: i64,
}

impl Default for Padic {
    fn default() -> Self {
        Self { p: USUAL }
    }
}

/// A point: two numbers mod `p^known`. As a place of the picture it is the middle of a square, `known` levels deep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    x: i64,
    y: i64,
    known: u32,
}

/// The places `at + t·along` for the whole numbers `t`, all of it mod `p^at.known`. One of the numbers of `along` is not
/// divisible by `p`, so these are all places of the line with whole coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    at: Place,
    along: (i64, i64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Curve {
    Line(Line),
    /// A circle, with all that is in it: a square of the picture.
    Ball(Place),
    /// A triangle: the smallest square that has all three corners, and the one that has the two closest.
    Triangle([Place; 3]),
}

#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Place>,
    curves: HashMap<ObjectId, Curve>,
}

/// The part of the picture that is looked at: its middle and half its width and height.
#[derive(Clone, Copy)]
struct Window(Vec2, Vec2);

impl Window {
    const ALL: Self = Self(Vec2::ZERO, Vec2::new(f64::INFINITY, f64::INFINITY));

    fn between(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self(
            Vec2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0),
            Vec2::new((x1 - x0).abs() / 2.0, (y1 - y0).abs() / 2.0),
        )
    }
}

impl Padic {
    /// How many digits are kept: as many as leave room for the product of two numbers.
    fn digits(self) -> u32 {
        match self.p {
            2 => 30,
            3 => 19,
            5 => 13,
            _ => 11,
        }
    }

    fn power(self, k: u32) -> i64 {
        self.p.pow(k)
    }

    /// How often `n` can be divided by `p`, as far as that is known.
    fn order(self, n: i64, known: u32) -> u32 {
        let mut n = n.rem_euclid(self.power(known));
        if n == 0 {
            return known;
        }
        let mut order = 0;
        while n % self.p == 0 {
            n /= self.p;
            order += 1;
        }
        order
    }

    /// `1 / n` mod `p^known`, for an `n` that `p` does not divide.
    fn inverse(self, n: i64, known: u32) -> i64 {
        let all = self.power(known);
        let (mut r, mut next, mut s, mut other) = (all, n.rem_euclid(all), 0, 1);
        while next != 0 {
            let times = r / next;
            (r, next) = (next, r - times * next);
            (s, other) = (other, s - times * other);
        }
        s.rem_euclid(all)
    }

    /// The last digit of a number: for an odd `p` the one closest to 0, so that the picture has 0 in the middle.
    fn digit(self, n: i64) -> i64 {
        let half = (self.p - 1) / 2;
        (n + half).rem_euclid(self.p) - half
    }

    /// How much smaller each level is.
    fn ratio(self) -> f64 {
        FILLED / self.p as f64
    }

    /// Half the side of a square of a level.
    fn half(self, level: u32) -> f64 {
        HALF * self.ratio().powi(level as i32)
    }

    /// How far apart the squares of two last digits that follow each other are, middle to middle.
    fn step(self) -> f64 {
        2.0 * HALF * (1.0 - self.ratio()) / (self.p - 1) as f64
    }

    /// Where a digit is beside the middle of its square, which 0 and 1 are on either side of, in steps.
    fn offset(self, digit: i64) -> f64 {
        digit as f64 - if self.p == 2 { 0.5 } else { 0.0 }
    }

    /// A coordinate of the picture for a number of which `known` digits are known.
    fn drawn(self, n: i64, known: u32) -> f64 {
        let mut offsets = [0.0; 30];
        let mut n = n.rem_euclid(self.power(known));
        for offset in &mut offsets[..known as usize] {
            let digit = self.digit(n);
            *offset = self.offset(digit);
            n = (n - digit) / self.p;
        }
        let deeper = offsets[..known as usize].iter().rev();
        self.step() * deeper.fold(0.0, |rest, offset| offset + self.ratio() * rest)
    }

    /// The number with so many digits that is drawn nearest to a coordinate, digit by digit.
    fn read(self, at: f64, count: u32) -> i64 {
        let (half, mut at) = ((self.p - 1) / 2, at / self.step());
        let (mut n, mut step) = (0, 1);
        for _ in 0..count {
            let digit = if self.p == 2 {
                i64::from(at >= 0.0)
            } else {
                at.round().clamp(-half as f64, half as f64) as i64
            };
            n += digit * step;
            step *= self.p;
            at = (at - self.offset(digit)) / self.ratio();
        }
        n
    }

    fn place(self, x: i64, y: i64, known: u32) -> Place {
        let all = self.power(known);
        Place {
            x: x.rem_euclid(all),
            y: y.rem_euclid(all),
            known,
        }
    }

    /// The point drawn nearest to a place of the picture whose first `count` digits are those, and the rest 0.
    fn nearest(self, at: Vec2, count: u32) -> Place {
        let [x, y] = [at.x, at.y].map(|at| self.read(at, count));
        self.place(x, y, self.digits())
    }

    fn middle(self, place: Place) -> Vec2 {
        Vec2::new(
            self.drawn(place.x, place.known),
            self.drawn(place.y, place.known),
        )
    }

    /// The square of a level, no deeper than what is known, that a point is in.
    fn square(self, place: Place, level: u32) -> Place {
        self.place(place.x, place.y, level.min(place.known))
    }

    /// The level of the smallest square that has two points, `k` for a distance of `p^-k`. `None` where they agree in all
    /// that is known of them: then they may be one or not.
    fn common(self, a: Place, b: Place) -> Option<u32> {
        let known = a.known.min(b.known);
        let level = self
            .order(b.x - a.x, known)
            .min(self.order(b.y - a.y, known));
        (level < known).then_some(level)
    }

    fn distance(self, a: Place, b: Place) -> Option<f64> {
        match self.common(a, b) {
            Some(level) => Some(1.0 / self.power(level) as f64),
            // All digits there are: the same point.
            None if a == b && a.known == self.digits() => Some(0.0),
            None => None,
        }
    }

    /// The line through two points. Its direction is what they are apart, divided by `p` as often as that goes.
    fn line(self, a: Place, b: Place) -> Option<Line> {
        let level = self.common(a, b)?;
        let (known, over) = (a.known.min(b.known) - level, self.power(level));
        let all = self.power(a.known.min(b.known));
        let way = |from: i64, to: i64| (to - from).rem_euclid(all) / over;
        Some(Line {
            at: self.place(a.x, a.y, known),
            along: (way(a.x, b.x), way(a.y, b.y)),
        })
    }

    /// The line through a point with a direction of which so much is known.
    fn line_along(self, at: Place, (u, v): (i64, i64), known: u32) -> Line {
        let at = self.square(at, known);
        let all = self.power(at.known);
        Line {
            at,
            along: (u.rem_euclid(all), v.rem_euclid(all)),
        }
    }

    fn on(self, line: Line, t: i64) -> Place {
        let t = t.rem_euclid(self.power(line.at.known));
        let (u, v) = line.along;
        self.place(line.at.x + t * u, line.at.y + t * v, line.at.known)
    }

    /// Where two lines meet, when that has whole coordinates. The more digits their directions share, the fewer of it are
    /// known.
    fn meeting(self, a: Line, b: Line) -> Option<Place> {
        let known = a.at.known.min(b.at.known);
        let all = self.power(known);
        let cross = |(a, b): (i64, i64), (c, d): (i64, i64)| (a * d - b * c).rem_euclid(all);
        let reduced = |(u, v): (i64, i64)| (u % all, v % all);
        let (one, two) = (reduced(a.along), reduced(b.along));
        let apart = reduced((b.at.x - a.at.x, b.at.y - a.at.y));
        let (turn, way) = (cross(one, two), cross(apart, two));
        let order = self.order(turn, known);
        if order == known || self.order(way, known) < order {
            return None;
        }
        let (left, over) = (known - order, self.power(order));
        let t = (way / over) % self.power(left) * self.inverse(turn / over, left);
        Some(self.square(self.on(a, t % self.power(left)), left))
    }

    /// Halfway between two points: there for an odd `p`, and for 2 when the last digits agree.
    fn halfway(self, a: Place, b: Place) -> Option<Place> {
        let known = a.known.min(b.known);
        let all = self.power(known);
        let sums = [a.x + b.x, a.y + b.y].map(|n| n.rem_euclid(all));
        if self.p == 2 {
            return (known > 1 && sums.iter().all(|n| n % 2 == 0))
                .then(|| self.place(sums[0] / 2, sums[1] / 2, known - 1));
        }
        let half = self.inverse(2, known);
        Some(self.place(sums[0] * half, sums[1] * half, known))
    }

    /// The place on a line whose squares are nearest to a place of the picture, each among those beside it.
    fn nearest_on(self, line: Line, near: Vec2) -> i64 {
        let mut t = 0;
        for k in 0..line.at.known {
            let away = |t: i64| {
                let square = self.square(self.on(line, t), k + 1);
                self.middle(square).distance(near)
            };
            let next = (0..self.p).map(|digit| t + digit * self.power(k));
            let best = next.min_by(|a, b| away(*a).total_cmp(&away(*b)));
            t = best.unwrap_or(t);
        }
        t
    }

    /// The deepest level whose squares are at least so large on the screen.
    fn finest(self, pixels_per_unit: f64, least: f64) -> u32 {
        let large = |level: &u32| 2.0 * self.half(*level) * pixels_per_unit >= least;
        (1..=self.digits()).take_while(large).last().unwrap_or(1)
    }

    /// The same where there are `each` times as many at every level, and no more than `most` of them.
    fn finest_of(self, pixels_per_unit: f64, least: f64, each: i64, most: i64) -> u32 {
        let level = self.finest(pixels_per_unit, least);
        let few = |level: &u32| each.pow(*level) <= most;
        (1..=level).take_while(few).last().unwrap_or(1)
    }

    /// How strong the squares of a level are, which come in from a size on the screen on.
    fn strength(self, level: u32, pixels_per_unit: f64, from: f64) -> f64 {
        (2.0 * self.half(level) * pixels_per_unit / from - 1.0).clamp(0.0, 1.0)
    }

    fn seen(self, square: Place, Window(middle, half): Window) -> bool {
        let (at, more) = (self.middle(square), self.half(square.known));
        (at.x - middle.x).abs() <= half.x + more && (at.y - middle.y).abs() <= half.y + more
    }

    /// The squares of each level down to `level` that a window has something of, from the whole on.
    fn grid(self, level: u32, window: Window) -> Vec<Vec<Place>> {
        let mut out = vec![vec![self.place(0, 0, 0)]];
        for k in 0..level {
            let step = self.power(k);
            let last = &out[k as usize];
            if last.len() as i64 * self.p * self.p > MOST_SEEN as i64 {
                break;
            }
            let inside = |s: &Place| {
                let (x, y) = (s.x, s.y);
                let digits = (0..self.p).flat_map(|i| (0..self.p).map(move |j| (i, j)));
                digits
                    .map(|(i, j)| self.place(x + i * step, y + j * step, k + 1))
                    .collect::<Vec<_>>()
            };
            let next = last.iter().flat_map(inside);
            let next = next.filter(|s| self.seen(*s, window)).collect();
            out.push(next);
        }
        out
    }

    /// The squares of a line, by level like those of the grid: `p` in each of the level before.
    fn squares(self, line: Line, level: u32, window: Window) -> Vec<Vec<Place>> {
        let mut out = vec![vec![self.place(0, 0, 0)]];
        let mut steps = vec![0];
        for k in 0..level.min(line.at.known) {
            if steps.len() as i64 * self.p > MOST_SEEN as i64 {
                break;
            }
            let next = steps
                .iter()
                .flat_map(|t| (0..self.p).map(move |digit| t + digit * self.power(k)));
            let next = next.map(|t| (t, self.square(self.on(line, t), k + 1)));
            let (kept, squares) = next.filter(|(_, s)| self.seen(*s, window)).unzip();
            steps = kept;
            out.push(squares);
        }
        out
    }

    /// What a window shows of a line, as the outlines of its squares after `NaN` and minus the strength of each: the smallest
    /// ones that can be told apart and, while these come in, the ones they are in. It begins with a place of the first.
    fn near(self, line: Line, pixels_per_unit: f64, window: Window) -> Vec<f64> {
        let finest = self.finest(pixels_per_unit, LINE_COME_PX);
        let level = finest.min(line.at.known);
        let come = if level == 1 || level < finest {
            1.0
        } else {
            self.strength(level, pixels_per_unit, LINE_COME_PX)
        };
        let levels = self.squares(line, level, window);
        let mut out = Vec::new();
        for (squares, strength) in levels.iter().rev().zip([come, 1.0 - come]) {
            for square in squares.iter().filter(|_| strength > 0.0) {
                let corners = self.outline(*square);
                if out.is_empty() {
                    out.extend([corners[0].x, corners[0].y]);
                }
                out.extend([f64::NAN, -strength]);
                out.extend(corners.iter().flat_map(|p| [p.x, p.y]));
            }
        }
        out
    }

    /// The squares a curve is drawn with, for this many pixels to a unit.
    fn shown(self, curve: Curve, pixels_per_unit: f64, window: Window) -> Vec<Place> {
        match curve {
            Curve::Line(line) => {
                let level = self.finest(pixels_per_unit, LINE_PX);
                self.squares(line, level, window).pop().unwrap_or_default()
            }
            Curve::Ball(square) => vec![square],
            Curve::Triangle(corners) => self.around(corners).map_or_else(Vec::new, |(all, two)| {
                let mut out = vec![all, two];
                out.dedup();
                out
            }),
        }
    }

    /// The smallest square that has all corners of a triangle, and the one that has the two closest; the same when its sides
    /// are equal. `None` when two corners are one, as far as is known.
    fn around(self, [a, b, c]: [Place; 3]) -> Option<(Place, Place)> {
        let sides = [
            (self.common(a, b)?, a),
            (self.common(b, c)?, b),
            (self.common(c, a)?, c),
        ];
        let least = sides.iter().min_by_key(|s| s.0)?;
        let most = sides.iter().max_by_key(|s| s.0)?;
        Some((self.square(a, least.0), self.square(most.1, most.0)))
    }

    /// The outline of a square, anticlockwise and closed.
    fn outline(self, square: Place) -> [Vec2; 5] {
        let (at, half) = (self.middle(square), self.half(square.known));
        [
            (-half, -half),
            (half, -half),
            (half, half),
            (-half, half),
            (-half, -half),
        ]
        .map(|(x, y)| at + Vec2::new(x, y))
    }

    fn figure(self, c: &Construction) -> Figure {
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        let mut figure = Figure::default();
        for object in ordered {
            if let Some(at) = self.point(&figure, &object.kind) {
                figure.points.insert(object.id, at);
            } else if let Some(curve) = self.curve(&figure, &object.kind) {
                figure.curves.insert(object.id, curve);
            }
        }
        figure
    }

    fn point(self, figure: &Figure, kind: &ObjectKind) -> Option<Place> {
        let at = |id: &ObjectId| figure.points.get(id).copied();
        let line = |id: &ObjectId| match figure.curves.get(id) {
            Some(Curve::Line(line)) => Some(*line),
            _ => None,
        };
        match kind {
            ObjectKind::Point { position } => Some(self.nearest(*position, self.digits())),
            ObjectKind::Midpoint { a, b } => self.halfway(at(a)?, at(b)?),
            ObjectKind::Intersection {
                first,
                second,
                index: 0,
                ..
            } => self.meeting(line(first)?, line(second)?),
            ObjectKind::PointOn {
                curve, parameter, ..
            } => Some(self.on(line(curve)?, self.read(*parameter, self.digits()))),
            _ => None,
        }
    }

    fn curve(self, figure: &Figure, kind: &ObjectKind) -> Option<Curve> {
        let at = |id: &ObjectId| figure.points.get(id).copied();
        let along = |id: &ObjectId| match figure.curves.get(id) {
            Some(Curve::Line(line)) => Some((line.along, line.at.known)),
            _ => None,
        };
        Some(match kind {
            ObjectKind::Line { start, end } => Curve::Line(self.line(at(start)?, at(end)?)?),
            ObjectKind::Parallel { through, reference } => {
                let (along, known) = along(reference)?;
                Curve::Line(self.line_along(at(through)?, along, known))
            }
            ObjectKind::Perpendicular { through, reference } => {
                let ((u, v), known) = along(reference)?;
                Curve::Line(self.line_along(at(through)?, (-v, u), known))
            }
            ObjectKind::Circle { center, through } => {
                let (center, through) = (at(center)?, at(through)?);
                Curve::Ball(self.square(center, self.common(center, through)?))
            }
            ObjectKind::Built {
                what: Built::PadicTriangle,
                of,
                ..
            } => {
                let corners = [at(of.first()?)?, at(of.get(1)?)?, at(of.get(2)?)?];
                self.around(corners)?;
                Curve::Triangle(corners)
            }
            _ => return None,
        })
    }

    /// The outlines of squares as a curve is drawn.
    fn runs(self, squares: &[Place]) -> Vec<f64> {
        let mut out = Vec::with_capacity(squares.len() * 12);
        for square in squares {
            if !out.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend(self.outline(*square).iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    /// The place over the middle of a square in the tree, `rise` of the way up. A digit more is a step up, each smaller than
    /// the one before.
    fn node(self, square: Place, rise: f64) -> Vec3 {
        let at = self.middle(square);
        let up = 1.0 - LEFT.powi(square.known as i32);
        Vec3::new(at.x, at.y, rise * self.height() * up)
    }

    /// How high the tree is, where the points are.
    fn height(self) -> f64 {
        HEIGHT * 2.0 * self.half(0)
    }

    /// The branches between the squares of each level and those of the level before they are in.
    fn branches(self, levels: &[Vec<Place>], rise: f64) -> Vec<Vec<Vec3>> {
        let later = levels.iter().skip(1).flatten();
        later
            .map(|s| [self.square(*s, s.known - 1), *s].map(|s| self.node(s, rise)))
            .map(|ends| ends.to_vec())
            .collect()
    }

    /// The way through the tree from a level up to a point.
    fn way(self, to: Place, from: u32, rise: f64) -> Vec<Vec3> {
        let nodes = (from..=to.known).map(|level| self.node(self.square(to, level), rise));
        let at = self.middle(to);
        let top = Vec3::new(at.x, at.y, rise * self.height());
        nodes.chain([top]).collect()
    }

    fn raised(self, squares: &[Place], rise: f64) -> Item {
        let runs = squares.iter().map(|s| {
            let z = self.node(*s, rise).z;
            let corners = self.outline(*s).into_iter();
            corners.map(|p| Vec3::new(p.x, p.y, z)).collect()
        });
        Item::polyline(None, runs.collect())
    }
}

fn row(plane: Padic, square: Place) -> [f64; 4] {
    let at = plane.middle(square);
    [
        at.x,
        at.y,
        plane.half(square.known),
        f64::from(square.known),
    ]
}

impl Plane for Padic {
    fn is_valid(&self) -> bool {
        matches!(self.p, 2 | 3 | 5 | 7)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
                | ObjectKind::Built {
                    what: Built::PadicTriangle,
                    ..
                }
        )
    }

    fn measures(&self, quantity: Quantity) -> bool {
        matches!(quantity, Quantity::Distance | Quantity::Radius)
    }

    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        let point = |id: &ObjectId| c.get(*id).is_some_and(|o| o.kind.is_point());
        let fits = |o: &GeometryObject| match &o.kind {
            ObjectKind::Built { of, numbers, .. } => {
                let different = matches!(of[..], [a, b, c] if a != b && b != c && c != a);
                different && of.iter().all(point) && numbers.is_empty()
            }
            _ => true,
        };
        if c.objects.iter().all(fits) {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "a triangle needs three different points".into(),
            ))
        }
    }

    fn admit(&self, at: Vec2) -> Option<Vec2> {
        at.is_finite()
            .then(|| self.middle(self.nearest(at, self.digits())))
    }

    /// The copy is the figure with a small multiple of one power of `p` added to all numbers, which changes no distance. The
    /// power is the last whose squares are `by` from one to the next, and no point comes to lie on one that is there.
    fn beside(&self, c: &Construction, at: &[Vec2], by: Vec2) -> Option<Vec<Vec2>> {
        let (digits, least) = (self.digits(), by.x.abs().max(by.y.abs()));
        let wide = |level: &u32| self.step() * self.ratio().powi(*level as i32) >= least;
        let level = (0..digits).take_while(wide).last().unwrap_or(0);
        let step = self.power(level);
        let free: Vec<Place> = at.iter().map(|p| self.nearest(*p, digits)).collect();
        let points = self.figure(c).points.into_values();
        let taken: HashSet<Place> = points.collect();
        let moved = |(i, j): (i64, i64)| -> Vec<Place> {
            let (x, y) = (i * step, j * step);
            let to = free.iter().map(|p| self.place(p.x + x, p.y + y, digits));
            to.collect()
        };
        // The way of `by` first, and then farther round.
        let way = |by: f64| if by < 0.0 { -1 } else { 1 };
        let round = |r: i64| {
            let all = (-r..=r).flat_map(move |i| (-r..=r).map(move |j| (-i, -j)));
            all.filter(move |(i, j)| i.abs().max(j.abs()) == r)
        };
        let copies = (1..self.power(digits - level))
            .flat_map(round)
            .map(|(i, j)| moved((i * way(by.x), j * way(by.y))));
        let mut apart = copies.filter(|copy| copy.iter().all(|p| !taken.contains(p)));
        Some(apart.next()?.into_iter().map(|p| self.middle(p)).collect())
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        let points = self.figure(c).points.into_iter();
        points.map(|(id, at)| (id, self.middle(at))).collect()
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.figure(c).curves.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = self.figure(c);
        let words = |o: &GeometryObject| {
            matches!(o.kind, ObjectKind::Measure { .. } | ObjectKind::Text { .. })
        };
        figure.points.contains_key(&id)
            || figure.curves.contains_key(&id)
            || c.get(id).is_some_and(words)
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let curves = self.figure(c).curves;
        let met = match (curves.get(&first), curves.get(&second)) {
            (Some(Curve::Line(a)), Some(Curve::Line(b))) => self.meeting(*a, *b),
            _ => None,
        };
        met.map(|at| self.middle(at)).into_iter().collect()
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        let line = matches!(self.figure(c).curves.get(&curve)?, Curve::Line(_));
        line.then(|| (-self.half(0), self.half(0)))
    }

    /// The parameter of a place is its `t` as a coordinate of the picture would be drawn, so that it too is close to those
    /// of the places close by.
    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let Curve::Line(line) = *self.figure(c).curves.get(&curve)? else {
            return None;
        };
        Some(self.drawn(self.nearest_on(line, near), line.at.known))
    }

    /// Every curve as the outlines of its squares.
    fn curves(&self, c: &Construction, pixels_per_unit: f64, _tolerance_px: f64) -> Vec<Drawn> {
        let curves = self.figure(c).curves;
        let level = self.finest_of(pixels_per_unit, LINE_PX, self.p, MOST_SQUARES);
        let drawn = |object: &GeometryObject| {
            let squares = match curves.get(&object.id)? {
                Curve::Line(line) => self.squares(*line, level, Window::ALL).pop()?,
                other => self.shown(*other, pixels_per_unit, Window::ALL),
            };
            Some((object.id, self.runs(&squares)))
        };
        c.objects.iter().filter_map(drawn).collect()
    }

    fn measurements(&self, c: &Construction, _pixels_per_unit: f64) -> Vec<Measurement> {
        let points = self.figure(c).points;
        let measured = |o: &GeometryObject| {
            let ObjectKind::Measure { targets, .. } = &o.kind else {
                return None;
            };
            let ends = match (&targets[..], targets.first().and_then(|id| c.get(*id))) {
                ([a, b], _) => Some((*a, *b)),
                (_, Some(target)) => match target.kind {
                    ObjectKind::Circle { center, through } => Some((center, through)),
                    _ => None,
                },
                _ => None,
            };
            let ends = ends.and_then(|(a, b)| points.get(&a).zip(points.get(&b)));
            let anchor = |(a, b): (&Place, &Place)| (self.middle(*a) + self.middle(*b)) * 0.5;
            Some(Measurement {
                id: o.id,
                value: ends.and_then(|(a, b)| self.distance(*a, *b)),
                // Midway as it is drawn: what is there belongs to neither.
                anchor: ends.map_or(Vec2::new(f64::NAN, f64::NAN), anchor),
                dimension: None,
            })
        };
        c.objects.iter().filter_map(measured).collect()
    }

    /// The usual picture on the squares of the plane.
    fn scene(&self, c: &Construction) -> Option<Scene> {
        let mut scene = crate::export_curved::scene(c);
        let corner = Vec2::new(self.half(0), self.half(0)) * 1.05;
        scene.min = Vec2::new(scene.min.x.min(-corner.x), scene.min.y.min(-corner.y));
        scene.max = Vec2::new(scene.max.x.max(corner.x), scene.max.y.max(corner.y));
        let level = self.finest(EXPORT_PX / scene.width(), 1.5 * GRID_PX);
        let grid = self.grid(level, Window::ALL).into_iter();
        let paths = grid.map(|squares| ScenePath {
            runs: squares.iter().map(|s| self.outline(*s).to_vec()).collect(),
            filled: false,
            style: Style {
                width: Some(1.0),
                opacity: Some(0.35),
                ..Style::default()
            },
        });
        scene.paths.splice(0..0, paths);
        Some(scene)
    }

    /// The tree of the digits. Each square of a level has its node over its middle, and the points are at the top: the ways
    /// up to two of them part where their digits begin to differ.
    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let figure_now = self.figure(c);
        let level = self.finest_of(f64::INFINITY, GRID_PX, self.p * self.p, MOST_GROUND);
        let grid = self.grid(level, Window::ALL);
        let all: Vec<Place> = grid.iter().flatten().copied().collect();
        let twigs = Item::polyline(None, self.branches(&grid, rise));
        let mut out = vec![
            ground(self.raised(&all, rise), SQUARES),
            ground(twigs, TWIGS * rise),
        ];
        let level = self.finest_of(f64::INFINITY, LINE_PX, self.p, MOST_RAISED);
        for object in c.objects.iter().filter(|o| !o.hidden) {
            let (squares, ways) = match (
                figure_now.curves.get(&object.id),
                figure_now.points.get(&object.id),
            ) {
                (Some(Curve::Line(line)), _) => {
                    let levels = self.squares(*line, level, Window::ALL);
                    let ways = self.branches(&levels, rise);
                    (levels.last().cloned().unwrap_or_default(), ways)
                }
                (Some(Curve::Triangle(corners)), _) => {
                    let squares = self.shown(Curve::Triangle(*corners), 1.0, Window::ALL);
                    let from = squares.first().map_or(0, |s| s.known);
                    let ways = corners.iter().map(|p| self.way(*p, from, rise));
                    (squares, ways.collect())
                }
                (Some(Curve::Ball(square)), _) => {
                    let mut way = self.way(*square, 0, rise);
                    way.pop();
                    (vec![*square], vec![way])
                }
                (None, Some(at)) => (Vec::new(), vec![self.way(*at, 0, rise)]),
                _ => continue,
            };
            if !squares.is_empty() {
                out.push(dressed(object, self.raised(&squares, rise)));
            }
            let mut ways = dressed(object, Item::polyline(None, ways));
            ways.opacity *= BRANCHES * rise;
            out.push(ways);
        }
        let top = rise * self.height();
        let mut told = figure(c, Vec::new(), &|_, _| Vec::new(), &|p| {
            p.is_finite().then(|| Vec3::new(p.x, p.y, top))
        });
        // A distance goes down to where the branches of its points part, for this is what it says.
        for item in &mut told {
            let kind = item.id.and_then(|id| c.get(ObjectId(id))).map(|o| &o.kind);
            let (Some(ObjectKind::Measure { targets, .. }), ItemKind::Label { position }) =
                (kind, &mut item.kind)
            else {
                continue;
            };
            let way = |id: Option<&ObjectId>| {
                let at = figure_now.points.get(id?)?;
                Some(self.way(*at, 0, rise))
            };
            if let (Some(a), Some(b)) = (way(targets.first()), way(targets.get(1))) {
                let both = a.iter().zip(&b).take_while(|(a, b)| a == b);
                if let Some((parts, _)) = both.last() {
                    *position = position.add(parts.sub(*position).scale(rise));
                }
            }
        }
        out.extend(told);
        out
    }

    fn under(&self, _c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let along = (self.height() - origin.z) / direction.z;
        let at = origin.add(direction.scale(along));
        Some(Vec2::new(at.x, at.y)).filter(|p| along > 0.0 && p.is_valid())
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((1.0, 0, Vec2::ZERO))
    }

    /// A free point keeps its two numbers, the ones closest to 0 that have these digits, and has them to the other base.
    fn changed(&self, c: &mut Construction) {
        let Some(super::PlaneConfig::Padic(was)) = c.geometry.plane else {
            return;
        };
        let all = was.power(was.digits());
        let whole = |at: f64| {
            let n = was.read(at, was.digits()).rem_euclid(all);
            if n > all / 2 {
                n - all
            } else {
                n
            }
        };
        let moved = |at: f64| self.drawn(whole(at), self.digits());
        for object in &mut c.objects {
            match &mut object.kind {
                ObjectKind::Point { position } => {
                    *position = Vec2::new(moved(position.x), moved(position.y));
                }
                ObjectKind::PointOn { parameter, .. } => *parameter = moved(*parameter),
                _ => {}
            }
        }
    }

    /// * `grid` `[x0, y0, x1, y1, pixels per unit]`: the outlines of the squares of the plane in a window, of every level that can
    ///   be seen at this scale, each begun by NaN and then minus its strength: the smallest ones come in with the scale.
    /// * `squares` `[pixels per unit, x0, y0, x1, y1]`: every line in a window as its ID, how many places follow, and these:
    ///   the outlines of its smallest squares, with the strengths of the grid.
    /// * `squares` `[id, pixels per unit, x0, y0, x1, y1]`: the smallest squares of a line, that of a circle, or those of a
    ///   triangle, first the one that has all of it: `x, y, half, level` each.
    /// * `place` `[x, y, pixels per unit]`: the point that a place of the picture means at this scale: the digits that can be
    ///   seen, and then 0.
    /// * `preview` `[kind, x0, y0, x1, y1]`: the line (1) through two places that are not in the figure yet, or the circle (3)
    ///   about the first through the second, as the outlines of its squares.
    /// * `number` `[id]`: how many digits of a point are known, and then `x, y` for each, the last one first, from 0 to
    ///   `p - 1`.
    /// * `sides` `[id]`: the levels where the corners of a triangle part, `k` for a side of `p^-k`: of the first and second,
    ///   the second and third, the third and first.
    fn ask(&self, c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let figure = self.figure(c);
        let id = with.first().map(|id| ObjectId(*id as u32));
        let curve = || id.and_then(|id| figure.curves.get(&id)).copied();
        match (what, with) {
            ("grid", [x0, y0, x1, y1, scale]) => {
                let level = self.finest(*scale, COME_PX);
                let grid = self.grid(level, Window::between(*x0, *y0, *x1, *y1));
                let run = |s: &Place| {
                    let corners = self.outline(*s).into_iter();
                    let corners = corners.flat_map(|p| [p.x, p.y]);
                    let strength = self.strength(s.known, *scale, COME_PX);
                    [f64::NAN, -strength].into_iter().chain(corners)
                };
                grid.iter().flatten().flat_map(run).collect()
            }
            ("squares", [scale, x0, y0, x1, y1]) => {
                let window = Window::between(*x0, *y0, *x1, *y1);
                let line = |object: &GeometryObject| match figure.curves.get(&object.id)? {
                    Curve::Line(line) => Some((object.id, self.near(*line, *scale, window))),
                    _ => None,
                };
                let lines = c.objects.iter().filter_map(line);
                let told = |(id, run): (ObjectId, Vec<f64>)| {
                    [f64::from(id.0), (run.len() / 2) as f64]
                        .into_iter()
                        .chain(run)
                };
                lines.flat_map(told).collect()
            }
            ("squares", [_, scale, x0, y0, x1, y1]) => curve().map_or_else(Vec::new, |curve| {
                let squares = self.shown(curve, *scale, Window::between(*x0, *y0, *x1, *y1));
                squares.iter().flat_map(|s| row(*self, *s)).collect()
            }),
            ("place", [x, y, scale]) => {
                let count = self.finest(*scale, GRID_PX);
                let at = self.middle(self.nearest(Vec2::new(*x, *y), count));
                vec![at.x, at.y]
            }
            ("preview", [kind, x0, y0, x1, y1]) => {
                let [a, b] = [(x0, y0), (x1, y1)]
                    .map(|(x, y)| self.nearest(Vec2::new(*x, *y), self.digits()));
                let squares = match *kind as i64 {
                    1 => self.line(a, b).and_then(|line| {
                        let level = self.finest_of(f64::INFINITY, LINE_PX, self.p, MOST_SQUARES);
                        self.squares(line, level, Window::ALL).pop()
                    }),
                    3 => self.common(a, b).map(|level| vec![self.square(a, level)]),
                    _ => None,
                };
                squares.map_or_else(Vec::new, |squares| self.runs(&squares))
            }
            ("number", _) => {
                let point = id.and_then(|id| figure.points.get(&id));
                point.map_or_else(Vec::new, |at| {
                    let digit = |n: i64, k: u32| (n / self.power(k) % self.p) as f64;
                    let digits = (0..at.known).flat_map(|k| [digit(at.x, k), digit(at.y, k)]);
                    [f64::from(at.known)].into_iter().chain(digits).collect()
                })
            }
            ("sides", _) => match curve() {
                Some(Curve::Triangle([a, b, c])) => [(a, b), (b, c), (c, a)]
                    .iter()
                    .filter_map(|(a, b)| self.common(*a, *b).map(f64::from))
                    .collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::PlaneConfig;
    use super::*;
    use crate::geometry::GeometryFamily;
    use crate::PARAMETER_TOLERANCE;

    const PRIMES: [i64; 4] = [2, 3, 5, 7];

    /// Numbers that look drawn by lot, always the same ones.
    struct Dice(u64);

    impl Dice {
        fn number(&mut self, below: i64) -> i64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as i64 % below
        }

        /// A point, as often as not close to another one.
        fn place(&mut self, plane: Padic, near: Option<Place>) -> Place {
            let all = plane.power(plane.digits());
            let (x, y) = (self.number(all), self.number(all));
            let level = self.number(5) as u32;
            match near.filter(|_| level > 1) {
                Some(p) => {
                    let step = plane.power(level);
                    plane.place(p.x + step * (x / step), p.y + step * (y / step), p.known)
                }
                None => plane.place(x, y, plane.digits()),
            }
        }
    }

    fn document(p: i64) -> Construction {
        Construction::new_plane(PlaneConfig::Padic(Padic { p }))
    }

    /// The point with these whole coordinates.
    fn point(c: &mut Construction, p: i64, x: i64, y: i64) -> ObjectId {
        let plane = Padic { p };
        c.add_point(plane.middle(plane.place(x, y, plane.digits())))
            .unwrap()
    }

    fn number(c: &Construction, id: ObjectId) -> Vec<f64> {
        c.ask_plane("number", &[f64::from(id.0)])
    }

    /// The two coordinates of a point of which everything is known.
    fn whole(c: &Construction, p: i64, id: ObjectId) -> (i64, i64) {
        let digits = number(c, id);
        let of = |at: usize| {
            let digits = digits[1..].iter().skip(at).step_by(2).rev();
            digits.fold(0, |n, digit| n * p + *digit as i64)
        };
        (of(0), of(1))
    }

    #[test]
    fn a_place_of_the_picture_is_one_number_and_back() {
        let mut dice = Dice(1);
        for p in PRIMES {
            let plane = Padic { p };
            let all = plane.power(plane.digits());
            // The product of two numbers has room.
            assert!(all.checked_mul(all).is_some());
            for n in (0..2000).map(|_| dice.number(all)).chain([0, 1, all - 1]) {
                let at = plane.drawn(n, plane.digits());
                assert!(at.abs() <= HALF);
                assert_eq!(plane.read(at, plane.digits()).rem_euclid(all), n);
            }
            for n in [1, p - 1, p + 1, all - 1] {
                assert_eq!(n * plane.inverse(n, plane.digits()) % all, 1);
            }
        }
        // 0 is in the middle for an odd prime, and -1 and 1 are on either side of it.
        let three = Padic { p: 3 };
        assert_eq!(three.drawn(0, 19), 0.0);
        assert_eq!(three.drawn(1, 19), -three.drawn(-1, 19));
        // 9 is two levels deeper than 1.
        let ratio = three.ratio() * three.ratio();
        assert!((three.drawn(9, 19) - ratio * three.drawn(1, 19)).abs() < 1e-12);
    }

    #[test]
    fn distances_are_powers_of_the_prime() {
        let three = Padic { p: 3 };
        let at = |x, y| three.place(x, y, 19);
        // |9| = 1/9, |10 - 1| = 1/9, and of two coordinates the larger distance counts.
        assert_eq!(three.distance(at(0, 0), at(9, 0)), Some(1.0 / 9.0));
        assert_eq!(three.distance(at(1, 5), at(10, 5)), Some(1.0 / 9.0));
        assert_eq!(three.distance(at(0, 0), at(3, 1)), Some(1.0));
        assert_eq!(three.distance(at(7, 7), at(7, 7)), Some(0.0));
        // Two numbers that agree as far as they are known need not be the same.
        let rough = three.place(0, 0, 4);
        assert_eq!(three.distance(rough, at(81, 0)), None);
        assert_eq!(three.distance(rough, at(27, 0)), Some(1.0 / 27.0));
    }

    #[test]
    fn a_side_is_never_longer_than_both_others_and_the_two_longer_ones_are_equal() {
        let mut dice = Dice(2);
        for p in PRIMES {
            let plane = Padic { p };
            for _ in 0..1000 {
                let a = dice.place(plane, None);
                let b = dice.place(plane, Some(a));
                let c = dice.place(plane, Some(b));
                let side = |a, b| plane.distance(a, b).unwrap();
                let mut sides = [side(a, b), side(b, c), side(c, a)];
                sides.sort_by(f64::total_cmp);
                assert_eq!(sides[1], sides[2], "{a:?} {b:?} {c:?}");
                // What is seen is the same: they are in one square down to the level they part at.
                if let Some(level) = plane.common(a, b) {
                    assert_eq!(plane.square(a, level), plane.square(b, level));
                    assert_ne!(plane.square(a, level + 1), plane.square(b, level + 1));
                    let apart = plane.middle(a) - plane.middle(b);
                    let wide = apart.x.abs().max(apart.y.abs());
                    assert!(wide <= 2.0 * plane.half(level));
                    assert!(wide > 2.0 * plane.half(level) * (1.0 - FILLED) / p as f64);
                }
            }
        }
    }

    #[test]
    fn of_two_circles_one_is_in_the_other_or_they_are_apart() {
        let mut dice = Dice(3);
        for p in PRIMES {
            let plane = Padic { p };
            for _ in 0..500 {
                let a = dice.place(plane, None);
                let b = dice.place(plane, Some(a));
                let c = dice.place(plane, Some(a));
                let d = dice.place(plane, Some(c));
                let circle = |center, through| {
                    plane
                        .common(center, through)
                        .map(|level| plane.square(center, level))
                };
                let (Some(one), Some(two)) = (circle(a, b), circle(c, d)) else {
                    continue;
                };
                // Every point of a circle is its centre: one as far from it as the edge gives the same circle.
                assert_eq!(circle(b, a), Some(one));
                let apart = plane.middle(one) - plane.middle(two);
                let far = apart.x.abs().max(apart.y.abs());
                let (small, large) = {
                    let (m, n) = (plane.half(one.known), plane.half(two.known));
                    (m.min(n), m.max(n))
                };
                let nested = far <= large - small + PARAMETER_TOLERANCE;
                assert!(nested || far > large + small, "{one:?} {two:?}");
                // And so it is in numbers.
                let level = one.known.min(two.known);
                assert_eq!(nested, plane.square(one, level) == plane.square(two, level));
            }
        }
    }

    #[test]
    fn lines_meet_where_the_fractions_say_and_no_digit_is_claimed_that_is_not_known() {
        let mut dice = Dice(4);
        for p in PRIMES {
            let plane = Padic { p };
            let order = |mut n: i64| {
                let mut order = 0;
                while n != 0 && n % p == 0 {
                    n /= p;
                    order += 1;
                }
                if n == 0 {
                    i64::MAX
                } else {
                    order
                }
            };
            let (mut met, mut missed) = (0, 0);
            for _ in 0..2000 {
                let n: Vec<i64> = (0..8).map(|_| dice.number(61) - 30).collect();
                let at = |i: usize| plane.place(n[2 * i], n[2 * i + 1], plane.digits());
                let (Some(one), Some(two)) = (plane.line(at(0), at(1)), plane.line(at(2), at(3)))
                else {
                    continue;
                };
                // The meeting as two fractions with one denominator.
                let (u, v) = (n[2] - n[0], n[3] - n[1]);
                let (s, t) = (n[6] - n[4], n[7] - n[5]);
                let under = u * t - v * s;
                let way = (n[4] - n[0]) * t - (n[5] - n[1]) * s;
                let (x, y) = (n[0] * under + way * u, n[1] * under + way * v);
                let whole = under != 0 && order(x).min(order(y)) >= order(under);
                match plane.meeting(one, two) {
                    Some(at) => {
                        met += 1;
                        assert!(whole, "{p} {n:?}");
                        let all = plane.power(at.known);
                        assert_eq!((at.x * under - x) % all, 0, "{p} {n:?}");
                        assert_eq!((at.y * under - y) % all, 0, "{p} {n:?}");
                        assert!(at.known > 0);
                    }
                    None => {
                        missed += 1;
                        assert!(!whole, "{p} {n:?}");
                    }
                }
            }
            assert!(met > 500 && missed > 100, "{met} {missed}");
        }
    }

    #[test]
    fn the_last_digit_is_the_finite_plane() {
        let mut dice = Dice(5);
        for p in [3, 5, 7] {
            let plane = Padic { p };
            for _ in 0..60 {
                let n: Vec<i64> = (0..8).map(|_| dice.number(1000)).collect();
                let residue = |n: i64| plane.digit(n) as f64;
                let (mut deep, mut finite) = (
                    document(p),
                    Construction::new_finite().with_modulus(p).unwrap(),
                );
                let mut ids = Vec::new();
                let mut places = Vec::new();
                for i in 0..4 {
                    let (x, y) = (n[2 * i], n[2 * i + 1]);
                    places.push(Vec2::new(residue(x), residue(y)));
                    ids.push(point(&mut deep, p, x, y));
                    assert_eq!(finite.add_point(places[i]).unwrap(), ids[i]);
                }
                if places[0] == places[1] || places[2] == places[3] {
                    continue;
                }
                let first = |c: &Construction, id| {
                    let digits = number(c, id);
                    Vec2::new(residue(digits[1] as i64), residue(digits[2] as i64))
                };
                let mut made = Vec::new();
                for c in [&mut deep, &mut finite] {
                    let line = c.add_line(ids[0], ids[1]).unwrap();
                    let other = c.add_line(ids[2], ids[3]).unwrap();
                    let beside = c.add_parallel(ids[2], line).unwrap();
                    let across = c.add_perpendicular(ids[2], line).unwrap();
                    let half = c.add_midpoint(ids[0], ids[1]).unwrap();
                    made = vec![line, other, beside, across, half];
                }
                let half = made[4];
                assert_eq!(first(&deep, half), finite.positions()[&half]);
                // Every line has the squares of the first level where the other has its points.
                let figure = plane.figure(&deep);
                let dots: HashMap<_, _> = finite.finite_dots().into_iter().collect();
                for id in &made[..4] {
                    let Curve::Line(line) = figure.curves[id] else {
                        panic!("no line");
                    };
                    let squares = plane.squares(line, 1, Window::ALL).pop().unwrap();
                    let mut seen: Vec<_> = squares
                        .iter()
                        .map(|s| (residue(s.x), residue(s.y)))
                        .collect();
                    let mut there: Vec<_> = dots[id].chunks(2).map(|d| (d[0], d[1])).collect();
                    seen.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    there.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    assert_eq!(seen, there);
                }
                // Where the finite lines meet the others do too. Parallel or equal ones may meet deeper down.
                if let Ok(met) = finite.add_intersection(made[0], made[1], 0) {
                    assert_eq!(deep.add_intersection(made[0], made[1], 0).unwrap(), met);
                    assert_eq!(first(&deep, met), finite.positions()[&met]);
                }
            }
        }
    }

    #[test]
    fn halves_are_there_where_two_has_an_inverse() {
        let mut c = document(3);
        let (a, b) = (point(&mut c, 3, 0, 0), point(&mut c, 3, 1, 4));
        let half = c.add_midpoint(a, b).unwrap();
        // 1/2 = (1 + 3^19) / 2 mod 3^19.
        assert_eq!(whole(&c, 3, half), ((1 + 3_i64.pow(19)) / 2, 2));
        let mut c = document(2);
        let (a, b) = (point(&mut c, 2, 0, 0), point(&mut c, 2, 1, 4));
        assert!(c.add_midpoint(a, b).is_err());
        let even = point(&mut c, 2, 6, 4);
        let half = c.add_midpoint(a, even).unwrap();
        assert_eq!(whole(&c, 2, half), (3, 2));
        // Dividing by 2 takes a digit away.
        assert_eq!(number(&c, half)[0], 29.0);
    }

    #[test]
    fn a_point_stays_on_its_line() {
        for p in PRIMES {
            let plane = Padic { p };
            let mut c = document(p);
            let (a, b) = (point(&mut c, p, 1, 2), point(&mut c, p, 1 + p, 5));
            let line = c.add_line(a, b).unwrap();
            let held = c.add_point_on(line, Vec2::new(2.0, -1.0)).unwrap();
            let on = |c: &Construction| {
                let (x, y) = whole(c, p, held);
                // (x - 1) · 3 = (y - 2) · p, by the direction (p, 3).
                let all = plane.power(number(c, held)[0] as u32);
                ((x - 1) * 3 - (y - 2) * p) % all == 0
            };
            assert!(on(&c), "{p}");
            // Put where it is, it stays there; and it comes to a point of the line that is asked for.
            let at = c.positions()[&held];
            c.move_point(held, at).unwrap();
            assert_eq!(c.positions()[&held], at);
            c.move_point(held, c.positions()[&b]).unwrap();
            assert!(
                c.positions()[&held].distance(c.positions()[&b]) < 1e-6,
                "{p}"
            );
            assert!(on(&c));
        }
    }

    #[test]
    fn what_is_drawn_and_asked() {
        let mut c = document(3);
        let (a, b, d) = (
            point(&mut c, 3, 0, 0),
            point(&mut c, 3, 9, 0),
            point(&mut c, 3, 3, 6),
        );
        let line = c.add_line(a, d).unwrap();
        let circle = c.add_circle(a, b).unwrap();
        let triangle = c
            .add_built(Built::PadicTriangle, vec![a, b, d], Vec::new())
            .unwrap();
        assert!(c
            .add_built(Built::PadicTriangle, vec![a, b, b], Vec::new())
            .is_err());
        let apart = c.add_measure(Quantity::Distance, vec![b, d]).unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        let values: HashMap<_, _> = (c.measurements(1.0).into_iter())
            .map(|m| (m.id, m.value))
            .collect();
        assert_eq!(values[&apart], Some(1.0 / 3.0));
        assert_eq!(values[&radius], Some(1.0 / 9.0));
        // Of 10 units at 50 pixels the squares of the levels have 141.7, 40.1, 11.4 and 3.2 pixels, and the next 0.9.
        let curves: HashMap<_, _> = c
            .view_curves(c.view_map(), 50.0, 0.25)
            .into_iter()
            .collect();
        assert_eq!(curves[&line].len(), 81 * 10 + 80 * 2);
        assert_eq!(curves[&circle].len(), 10);
        assert_eq!(curves[&triangle].len(), 22);
        // At 80 pixels to a unit the squares of the third level have 18.2, half as much again as where they come in.
        let grid = c.ask_plane("grid", &[-5.0, -5.0, 5.0, 5.0, 80.0]);
        assert_eq!(grid.len(), 12 * (1 + 9 + 81 + 729));
        assert!(grid.chunks(12).all(|s| s[0].is_nan()));
        let coming = grid.chunks(12).filter(|s| s[1] > -1.0);
        let strengths: Vec<f64> = coming.map(|s| -s[1]).collect();
        let strength = 160.0 * Padic { p: 3 }.half(3) / COME_PX - 1.0;
        assert!(strength > 0.5 && strength < 0.53);
        assert_eq!(strengths, vec![strength; 729]);
        // Close to the middle there are less of them, and deeper ones: those of the sixth level have 15.5 pixels at 3000.
        let close = c.ask_plane("grid", &[-0.05, -0.05, 0.05, 0.05, 3000.0]);
        assert!(close.len() < grid.len());
        let sides = close.chunks(12).map(|s| s[4] - s[2]);
        let least = sides.fold(f64::INFINITY, f64::min);
        assert!((least - 2.0 * Padic { p: 3 }.half(6)).abs() < 1e-12);
        let id = f64::from(line.0);
        let squares = c.ask_plane("squares", &[id, 50.0, -5.0, -5.0, 5.0, 5.0]);
        assert_eq!(squares.len(), 4 * 81);
        // The same for every line of the figure, here this one: the squares of 3.2 pixels are more than half there, and those
        // they are in less.
        let all = c.ask_plane("squares", &[50.0, -5.0, -5.0, 5.0, 5.0]);
        assert_eq!(all[..2], [id, 1.0 + 6.0 * (81.0 + 27.0)]);
        assert_eq!(all.len(), 2 + 2 * all[1] as usize);
        let strengths: Vec<f64> = all[4..].chunks(12).map(|s| -s[1]).collect();
        assert!(strengths[..81].iter().all(|s| *s > 0.6 && *s < 0.63));
        assert!(strengths[81..].iter().all(|s| *s > 0.37 && *s < 0.4));
        // b and d agree with a in the last digit, and a and b in two.
        let sides = c.ask_plane("sides", &[f64::from(triangle.0)]);
        assert_eq!(sides, [2.0, 1.0, 1.0]);
        // A place of the picture means the point whose first digits can be seen there.
        let at = c.ask_plane("place", &[0.1, -0.1, 50.0]);
        assert_eq!(at, [0.0, 0.0]);
        let [p, q] = [a, d].map(|id| c.positions()[&id]);
        // Of a line before it is made there are as many squares as the bound allows: 3^6 of 800.
        let preview = c.ask_plane("preview", &[1.0, p.x, p.y, q.x, q.y]);
        assert_eq!(preview.len(), 729 * 10 + 728 * 2);
        let preview = c.ask_plane("preview", &[3.0, p.x, p.y, q.x, q.y]);
        assert_eq!(preview.len(), 10);
        let none = c.ask_plane("preview", &[1.0, p.x, p.y, p.x, p.y]);
        assert!(none.is_empty());
    }

    #[test]
    fn a_copy_lands_beside_the_figure_and_is_as_large() {
        for p in PRIMES {
            let plane = Padic { p };
            let mut c = document(p);
            let corners = [(0, 0), (1, 0), (p, 1)].map(|(x, y)| point(&mut c, p, x, y));
            let line = c.add_line(corners[0], corners[2]).unwrap();
            let triangle = c
                .add_built(Built::PadicTriangle, corners.to_vec(), Vec::new())
                .unwrap();
            let sides = |c: &Construction, id: ObjectId| c.ask_plane("sides", &[f64::from(id.0)]);
            let mut history = crate::History::default();
            // By 24 pixels, as the app does, and again and again: no copy comes to lie on what is there already.
            for (scale, times) in [(52.0, 4), (1000.0, 3)] {
                let by = Vec2::new(24.0 / scale, -24.0 / scale);
                for _ in 0..times {
                    let made = history.record_duplicate(&mut c, &[triangle, line], by);
                    let [copy, _] = made.unwrap()[..] else {
                        unreachable!()
                    };
                    assert_eq!(sides(&c, copy), sides(&c, triangle));
                    let ObjectKind::Built { of, .. } = &c.get(copy).unwrap().kind else {
                        unreachable!()
                    };
                    let at = |id: ObjectId| {
                        let (x, y) = whole(&c, p, id);
                        plane.place(x, y, plane.digits())
                    };
                    let steps = of.iter().zip(corners).map(|(copy, of)| {
                        let (to, from) = (at(*copy), at(of));
                        assert!(plane.distance(to, from).unwrap() > 0.0);
                        plane.place(to.x - from.x, to.y - from.y, plane.digits())
                    });
                    let steps: HashSet<Place> = steps.collect();
                    assert_eq!(steps.len(), 1);
                }
            }
            let points = c.objects().iter().filter(|o| o.kind.is_point());
            let places: HashSet<(i64, i64)> = points.map(|o| whole(&c, p, o.id)).collect();
            assert_eq!(places.len(), 3 * 8);
            c.validate().unwrap();
            assert!(history.undo(&mut c));
        }
        // The first copy is where it is seen: one of the squares of the second level beside, for 3 at the usual scale.
        let mut c = document(3);
        let a = point(&mut c, 3, 0, 0);
        let copies = crate::History::default()
            .record_duplicate(&mut c, &[a], Vec2::new(0.46, -0.46))
            .unwrap();
        assert_eq!(whole(&c, 3, copies[0]), (3, 3i64.pow(19) - 3));
    }

    #[test]
    fn a_figure_is_kept_in_a_file_and_exported() {
        for p in PRIMES {
            let mut c = document(p);
            let ids = [(0, 0), (1, 3), (4, 1), (9, 8)].map(|(x, y)| point(&mut c, p, x, y));
            let line = c.add_line(ids[0], ids[1]).unwrap();
            c.add_circle(ids[2], ids[3]).unwrap();
            c.add_parallel(ids[2], line).unwrap();
            c.add_point_on(line, Vec2::new(1.0, 1.0)).unwrap();
            let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(back, c);
            assert_eq!(back.positions(), c.positions());
            crate::export::to_svg(&c, &Default::default()).unwrap();
        }
        let text = document(3).to_json().unwrap();
        for (from, to) in [("\"p\": 3", "\"p\": 4"), ("\"p\": 3", "\"q\": 3")] {
            let text = text.replace("\"p\":3", "\"p\": 3").replace(from, to);
            assert!(Construction::from_json(&text).is_err(), "{to}");
        }
        // A point that is not where one with so many digits is drawn.
        let mut c = document(3);
        let id = c.add_point(Vec2::new(0.3, 0.3)).unwrap();
        for object in &mut c.objects {
            object.kind = ObjectKind::Point {
                position: Vec2::new(0.3, 2.0),
            };
        }
        assert!(c.positions().contains_key(&id) && c.validate().is_err());
    }

    #[test]
    fn to_another_prime_a_point_takes_its_numbers() {
        let mut c = document(3);
        let a = point(&mut c, 3, 4, -7);
        for p in [5, 2, 7, 3] {
            c = c.with_plane(PlaneConfig::Padic(Padic { p })).unwrap();
            let all = Padic { p }.power(Padic { p }.digits());
            assert_eq!(whole(&c, p, a), (4, all - 7));
        }
        assert!(c.with_plane(PlaneConfig::Padic(Padic { p: 11 })).is_err());
    }

    #[test]
    fn a_distance_stands_where_the_branches_part() {
        let mut c = document(3);
        let all = [0, 3, 1].map(|x| point(&mut c, 3, x, 0));
        let near = c
            .add_measure(Quantity::Distance, vec![all[0], all[1]])
            .unwrap();
        let far = c
            .add_measure(Quantity::Distance, vec![all[0], all[2]])
            .unwrap();
        let height = |id: ObjectId, rise: f64| {
            let items = c.plane_items(rise);
            let found = items.iter().find(|i| i.id == Some(id.0)).unwrap();
            let ItemKind::Label { position } = found.kind else {
                panic!("no words")
            };
            position.z
        };
        // 0 and 3 agree in their last digit and 0 and 1 in none, which is further down.
        assert!(height(far, 1.0) < height(near, 1.0));
        assert_eq!(height(far, 0.0), height(near, 0.0));
    }

    #[test]
    fn the_tree_rises_from_the_picture() {
        let mut c = document(3);
        let (a, b) = (point(&mut c, 3, 1, 2), point(&mut c, 3, 10, 2));
        c.add_line(a, b).unwrap();
        let places = |items: &[Item]| {
            let mut out = Vec::new();
            for item in items {
                match &item.kind {
                    ItemKind::Polyline { runs } => out.extend(runs.iter().flatten().copied()),
                    ItemKind::Point { position } => out.push(*position),
                    _ => {}
                }
            }
            out
        };
        assert!(places(&c.plane_items(0.0)).iter().all(|p| p.z == 0.0));
        let risen = c.plane_items(1.0);
        let top = HEIGHT * 2.0 * HALF;
        assert!(places(&risen).iter().all(|p| (0.0..=top).contains(&p.z)));
        // The ways up to 1 and 10 are one as far as the node of the second level, and two from there.
        let way = |id: ObjectId| {
            let runs = risen.iter().find_map(|item| match &item.kind {
                ItemKind::Polyline { runs } if item.id == Some(id.0) => Some(runs[0].clone()),
                _ => None,
            });
            runs.unwrap()
        };
        let (one, two) = (way(a), way(b));
        assert_eq!(one[..3], two[..3]);
        assert!(one[3] != two[3]);
        assert_eq!(one.last().unwrap().z, top);
        let at = c.positions()[&a];
        let down = Vec3::new(0.0, 0.0, -2.0);
        let under = c.plane_under(Vec3::new(at.x, at.y, 40.0), down).unwrap();
        assert!(under.distance(at) < 1e-12);
    }

    #[test]
    fn it_is_entered_from_the_flat_plane_and_left_again() {
        let mut c = Construction::new();
        let ids = [(-2.0, 1.0), (3.0, -1.0), (0.0, 2.0), (1.0, -2.0)]
            .map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let line = c.add_line(ids[0], ids[1]).unwrap();
        c.add_circle(ids[2], ids[3]).unwrap();
        c.add_midpoint(ids[0], ids[1]).unwrap();
        c.add_parallel(ids[2], line).unwrap();
        c.add_point_on(line, Vec2::new(0.0, 0.0)).unwrap();
        c.add_segment(ids[0], ids[3]).unwrap();
        let blocked = c.switched(GeometryFamily::Padic, false).unwrap();
        assert_eq!(blocked.unwrap_err().objects.len(), 1);
        let deep = c.switched(GeometryFamily::Padic, true).unwrap().unwrap();
        assert_eq!(deep.objects().len(), c.objects().len() - 1);
        for id in ids {
            // To the nearest place, which is no farther than the gaps between the squares.
            assert!(deep.positions()[&id].distance(c.positions()[&id]) < 1.1);
        }
        let flat = deep.switched(GeometryFamily::Euclidean, false).unwrap();
        assert_eq!(flat.unwrap().objects().len(), c.objects().len() - 1);
    }
}
