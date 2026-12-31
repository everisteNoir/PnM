//! The finite plane: its coordinates are the integers mod a prime `p`, so it has `p²` points and every line has `p` of
//! them.
//!
//! A residue is written centred, from `-(p - 1) / 2` to `(p - 1) / 2`, and the plane is drawn as the square of its points,
//! one unit apart. Everything is worked out in whole numbers mod `p`, without tolerances. Parallels, perpendiculars
//! (`u · v = 0`), midpoints and conics are there as in the ordinary plane; a circle is all points with one quadrance
//! `Q = (Δx)² + (Δy)²` from its centre. There is no order, so there are no segments, rays, angles or lengths.
//!
//! A line goes over a side of the square and comes back on the opposite one. It is drawn along its shortest direction, as
//! on a torus, and on a torus the 3D view shows it.

use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

use crate::export::{Scene, ScenePath, ScenePoint, SceneRegion};
use crate::export_marks::with_texts;
use crate::geometry::{FiniteConfig, GeometryConfig, GeometryFamily};
use crate::measure::{Measurement, Quantity};
use crate::quotient::{Glue, NEXT_RUN};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, Dash, GeometryError, ObjectId, ObjectKind, Style, Vec2};

/// The prime a new finite plane counts by.
pub const DEFAULT_MODULUS: i64 = 7;
/// Two conics that have no line in common meet at most this often; one of them being a circle, a line or both, less.
const MOST_MEETINGS: usize = 4;
/// The colour and the strengths of the points and lines of the plane itself in 3D.
const GRID_COLOR: &str = "#8aa0b8";
const GRID_LINES: f64 = 0.22;
const GRID_POINTS: f64 = 0.5;
/// The width of an export, whose pixels the sizes in it are in.
const EXPORT_PX: f64 = 1200.0;
/// How many straight pieces a line has in 3D for each time round the torus.
const ROUND: f64 = 96.0;

/// What there is of a straight piece outside the rings of a radius round some points.
fn outside([a, b]: [Vec2; 2], points: &[Place], radius: f64) -> Vec<Vec<Vec2>> {
    let (long, mut runs, mut from) = (a.distance(b), Vec::new(), 0.0);
    let way = (b - a) * (1.0 / long);
    let mut inside: Vec<(f64, f64)> = (points.iter())
        .filter_map(|p| {
            let to = vec2(*p) - a;
            let (along, off) = (to.x * way.x + to.y * way.y, to.x * way.y - to.y * way.x);
            let half = (radius * radius - off * off).sqrt();
            (half > 0.0).then_some((along - half, along + half))
        })
        .collect();
    inside.sort_by(|x, y| x.0.total_cmp(&y.0));
    inside.push((long, long));
    for (enters, leaves) in inside {
        if enters.min(long) > from {
            runs.push(vec![a + way * from, a + way * enters.min(long)]);
        }
        from = leaves.max(from);
    }
    runs
}

/// Whether a finite plane may count by `p`: the primes from 3 to 23. Mod 2 there are no midpoints, and more points than
/// 23 × 23 are too close to be told apart.
pub fn is_modulus(p: i64) -> bool {
    matches!(p, 3 | 5 | 7 | 11 | 13 | 17 | 19 | 23)
}

/// A point of the plane, or a direction in it: two residues.
type Place = (i64, i64);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Curve {
    /// The line through a point along a direction.
    Line { at: Place, along: Place },
    /// `a x² + b xy + c y² + d x + e y + f = 0`, from 0 to `p - 1` each and the first that is not 0 being 1. Circles are
    /// among them.
    Conic([i64; 6]),
}

/// The integers mod a prime.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Residues(i64);

impl Residues {
    /// The residue of `n` from 0 to `p - 1`.
    fn residue(self, n: i64) -> i64 {
        n.rem_euclid(self.0)
    }

    /// The largest coordinate.
    fn half(self) -> i64 {
        (self.0 - 1) / 2
    }

    /// The residue of `n` as it is written: the one closest to 0.
    fn centred(self, n: i64) -> i64 {
        self.residue(n + self.half()) - self.half()
    }

    fn place(self, x: i64, y: i64) -> Place {
        (self.centred(x), self.centred(y))
    }

    /// `1 / n`, for an `n` that is not 0: `n` to the power of `p - 2`.
    fn inverse(self, n: i64) -> i64 {
        (0..self.0 - 2).fold(1, |power, _| self.residue(power * n))
    }

    /// The point nearest to a position; outside the square that is one on its side.
    fn nearest(self, at: Vec2) -> Place {
        let half = self.half() as f64;
        let whole = |v: f64| v.round().clamp(-half, half) as i64;
        (whole(at.x), whole(at.y))
    }

    /// Every point of the plane, from left to right and each column from the bottom up.
    fn places(self) -> impl Iterator<Item = Place> {
        let half = self.half();
        (-half..=half).flat_map(move |x| (-half..=half).map(move |y| (x, y)))
    }

    /// `(Δx)² + (Δy)²`, from 0 to `p - 1`.
    fn quadrance(self, a: Place, b: Place) -> i64 {
        self.residue((b.0 - a.0).pow(2) + (b.1 - a.1).pow(2))
    }

    fn holds(self, curve: Curve, (x, y): Place) -> bool {
        self.residue(match curve {
            Curve::Line { at, along } => (x - at.0) * along.1 - (y - at.1) * along.0,
            Curve::Conic([a, b, c, d, e, f]) => (a * x + b * y + d) * x + (c * y + e) * y + f,
        }) == 0
    }

    /// The points of a curve.
    fn on(self, curve: Curve) -> Vec<Place> {
        self.places().filter(|at| self.holds(curve, *at)).collect()
    }

    fn line(self, a: Place, b: Place) -> Option<Curve> {
        let along = self.place(b.0 - a.0, b.1 - a.1);
        (along != (0, 0)).then_some(Curve::Line { at: a, along })
    }

    fn circle(self, center: Place, through: Place) -> Curve {
        let (x, y) = center;
        let level = x * x + y * y - self.quadrance(center, through);
        Curve::Conic([1, 0, 1, -2 * x, -2 * y, level].map(|n| self.residue(n)))
    }

    /// The conic through five points, when there is just one: the solution of five equations for its six numbers.
    fn conic(self, through: &[Place]) -> Option<Curve> {
        let mut rows: Vec<[i64; 6]> = through
            .iter()
            .map(|(x, y)| [x * x, x * y, y * y, *x, *y, 1].map(|n| self.residue(n)))
            .collect();
        let mut leads = Vec::new();
        for row in 0..rows.len() {
            let from = leads.last().map_or(0, |lead| lead + 1);
            // None left: one of the equations follows from the others.
            let (found, lead) = (from..6).find_map(|column| {
                let row = (row..rows.len()).find(|r| rows[*r][column] != 0)?;
                Some((row, column))
            })?;
            rows.swap(row, found);
            let over = self.inverse(rows[row][lead]);
            let clean = rows[row].map(|n| self.residue(n * over));
            for other in &mut rows {
                let by = other[lead];
                for (n, m) in other.iter_mut().zip(clean) {
                    *n = self.residue(*n - by * m);
                }
            }
            rows[row] = clean;
            leads.push(lead);
        }
        let free = (0..6).find(|column| !leads.contains(column))?;
        let mut out = [0; 6];
        out[free] = 1;
        for (row, lead) in rows.iter().zip(&leads) {
            out[*lead] = self.residue(-row[free]);
        }
        let over = self.inverse(*out.iter().find(|n| **n != 0)?);
        Some(Curve::Conic(out.map(|n| self.residue(n * over))))
    }

    /// The points two curves have in common, from left to right and one above the other from the bottom up. Curves that
    /// have a whole line in common, or are the same, do not meet.
    fn meetings(self, a: Curve, b: Curve) -> Vec<Place> {
        let mut common = self.on(a);
        common.retain(|at| self.holds(b, *at));
        let most = match (a, b) {
            (Curve::Line { .. }, Curve::Line { .. }) => 1,
            (Curve::Conic(_), Curve::Conic(_)) => MOST_MEETINGS,
            _ => 2,
        };
        // Mod 3 a line has no more points than two conics can share, and an isotropic circle may be one point.
        let whole_line = || {
            let on = |line| common.iter().filter(|at| self.holds(line, **at)).count() as i64;
            let mut pairs = common.iter().flat_map(|a| common.iter().map(|b| (*a, *b)));
            pairs.any(|(a, b)| self.line(a, b).is_some_and(|line| on(line) == self.0))
        };
        if common.len() > most || a == b || whole_line() {
            return Vec::new();
        }
        common
    }

    /// The shortest of the multiples of a direction; of those as long the one that rises less, and to the right.
    fn shortest(self, (u, v): Place) -> Place {
        (1..self.0)
            .map(|k| self.place(k * u, k * v))
            .min_by_key(|(x, y)| (x * x + y * y, y.abs(), -x, -y))
            .unwrap_or((u, v))
    }

    /// Where a line that goes on along its shortest direction `(u, v)` is on a side of the square, from the first side after
    /// `at` until it is back there, and in how many parts of a step that is counted.
    fn sides(self, at: Place, (u, v): Place) -> (Vec<i64>, i64) {
        let p = self.0;
        let (wide, high) = (u.abs().max(1), v.abs().max(1));
        // On a side x or y is half of `p` and any number of `p` more. After `p` steps the line is back. The parts of a step
        // make all of these places whole, so that one through a corner is one.
        let parts = 2 * wide * high;
        let cuts = |from: i64, step: i64, other: i64| {
            (0..step.abs()).map(move |k| {
                (((2 * k + 1) * p - 2 * from) * step.signum() * other).rem_euclid(parts * p)
            })
        };
        let mut sides: BTreeSet<i64> = cuts(at.0, u, high).chain(cuts(at.1, v, wide)).collect();
        sides.extend(sides.first().map(|first| first + parts * p));
        (sides.into_iter().collect(), parts)
    }

    /// A line as it is drawn: from point to point along its shortest direction, in pieces from one side of the square to
    /// another.
    fn pieces(self, at: Place, along: Place) -> Vec<[Vec2; 2]> {
        let (p, (u, v)) = (self.0, self.shortest(along));
        let (sides, parts) = self.sides(at, (u, v));
        let on = |way: f64| vec2(at) + vec2((u, v)) * (way / parts as f64);
        sides
            .windows(2)
            .map(|w| {
                let (from, to) = (w[0] as f64, w[1] as f64);
                let middle = on((from + to) / 2.0) * (1.0 / p as f64);
                let square = Vec2::new(middle.x.round(), middle.y.round()) * p as f64;
                [on(from) - square, on(to) - square]
            })
            .collect()
    }

    /// The strokes of a line: its pieces, with the mark of a new run between them.
    fn strokes(self, at: Place, along: Place) -> Vec<f64> {
        let mut run = Vec::new();
        for [a, b] in self.pieces(at, along) {
            if !run.is_empty() {
                run.extend([f64::NAN, NEXT_RUN]);
            }
            run.extend([a.x, a.y, b.x, b.y]);
        }
        run
    }

    /// The points of a curve one after another, as numbers. Those of a line are in the order in which its strokes come to them.
    fn dots(self, curve: Curve) -> Vec<f64> {
        let on = match curve {
            Curve::Line { at, along } => {
                let (u, v) = self.shortest(along);
                let (sides, parts) = self.sides(at, (u, v));
                let first = sides[0].div_euclid(parts) + 1;
                let step = |k| self.place(at.0 + k * u, at.1 + k * v);
                (first..first + self.0).map(step).collect()
            }
            _ => self.on(curve),
        };
        on.into_iter()
            .flat_map(|(x, y)| [x as f64, y as f64])
            .collect()
    }

    /// The square as a torus.
    pub(crate) fn glue(self) -> Glue {
        Glue {
            width: self.0 as f64,
            height: self.0 as f64,
            twisted: false,
            strip: false,
        }
    }
}

fn vec2((x, y): Place) -> Vec2 {
    Vec2::new(x as f64, y as f64)
}

/// The points and curves of a document that there are.
#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Place>,
    curves: HashMap<ObjectId, Curve>,
}

impl Figure {
    fn point(&self, residues: Residues, kind: &ObjectKind) -> Option<Place> {
        let at = |id: &ObjectId| self.points.get(id).copied();
        match kind {
            ObjectKind::Point { position } => Some(residues.nearest(*position)),
            ObjectKind::Midpoint { a, b } => {
                let (a, b) = (at(a)?, at(b)?);
                let half = residues.inverse(2);
                Some(residues.place((a.0 + b.0) * half, (a.1 + b.1) * half))
            }
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => {
                let (a, b) = (self.curves.get(first)?, self.curves.get(second)?);
                residues.meetings(*a, *b).get(usize::from(*index)).copied()
            }
            _ => None,
        }
    }

    fn curve(&self, residues: Residues, kind: &ObjectKind) -> Option<Curve> {
        let at = |id: &ObjectId| self.points.get(id).copied();
        let along = |id: &ObjectId| match self.curves.get(id) {
            Some(Curve::Line { along, .. }) => Some(*along),
            _ => None,
        };
        match kind {
            ObjectKind::Line { start, end } => residues.line(at(start)?, at(end)?),
            ObjectKind::Parallel { through, reference } => Some(Curve::Line {
                at: at(through)?,
                along: along(reference)?,
            }),
            ObjectKind::Perpendicular { through, reference } => {
                let (u, v) = along(reference)?;
                Some(Curve::Line {
                    at: at(through)?,
                    along: (-v, u),
                })
            }
            ObjectKind::Circle { center, through } => {
                Some(residues.circle(at(center)?, at(through)?))
            }
            ObjectKind::ConicFive { points } => {
                let through: Vec<Place> = points.iter().map(at).collect::<Option<_>>()?;
                residues.conic(&through)
            }
            _ => None,
        }
    }
}

impl Construction {
    /// Whether this document is a plane over the integers mod a prime.
    pub fn is_finite_plane(&self) -> bool {
        self.geometry.family == GeometryFamily::Finite
    }

    /// An empty finite plane.
    pub fn new_finite() -> Self {
        Self {
            geometry: GeometryConfig::new(GeometryFamily::Finite),
            ..Self::new()
        }
    }

    pub(crate) fn residues(&self) -> Residues {
        Residues(self.geometry.finite.map_or(DEFAULT_MODULUS, |f| f.p))
    }

    pub(crate) fn finite_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Text { .. }
        )
    }

    pub(crate) fn validate_finite(&self) -> Result<(), GeometryError> {
        let wrong = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        if !self.solids.is_empty() || !self.constraints.is_empty() {
            return wrong("solids and constraints are not supported in a finite plane");
        }
        for object in &self.objects {
            if !Self::finite_kind_supported(&object.kind) {
                return wrong("some of these objects are not supported in a finite plane");
            }
            if matches!(object.kind, ObjectKind::Point { position } if self.finite_nearest(position) != position)
            {
                return wrong("a point of a finite plane is at two whole numbers of its square");
            }
        }
        Ok(())
    }

    /// The point of the plane nearest to `at`; outside the square that is one on its side.
    pub fn finite_nearest(&self, at: Vec2) -> Vec2 {
        vec2(self.residues().nearest(at))
    }

    /// Puts every free point on the point of the plane nearest to it.
    pub(crate) fn snap_to_places(&mut self) {
        let residues = self.residues();
        for object in &mut self.objects {
            if let ObjectKind::Point { position } = &mut object.kind {
                *position = vec2(residues.nearest(*position));
            }
        }
    }

    /// The same figure mod `p`: a free point keeps its two numbers where the square still has them.
    pub(crate) fn with_modulus(&self, p: i64) -> Result<Self, GeometryError> {
        if !self.is_finite_plane() || !is_modulus(p) {
            return Err(GeometryError::InvalidProject(
                "a finite plane counts by a prime from 3 to 23".into(),
            ));
        }
        let mut out = self.clone();
        out.geometry.finite = Some(FiniteConfig { p });
        out.snap_to_places();
        Ok(out)
    }

    fn finite_figure(&self) -> Figure {
        let residues = self.residues();
        let mut ordered: Vec<_> = self.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        let mut figure = Figure::default();
        for object in ordered {
            if let Some(at) = figure.point(residues, &object.kind) {
                figure.points.insert(object.id, at);
            } else if let Some(curve) = figure.curve(residues, &object.kind) {
                figure.curves.insert(object.id, curve);
            }
        }
        figure
    }

    pub(crate) fn finite_positions(&self) -> HashMap<ObjectId, Vec2> {
        let points = self.finite_figure().points;
        points.into_iter().map(|(id, at)| (id, vec2(at))).collect()
    }

    pub(crate) fn finite_curve_defined(&self, id: ObjectId) -> bool {
        self.finite_figure().curves.contains_key(&id)
    }

    pub(crate) fn finite_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let figure = self.finite_figure();
        matches!(
            object.kind,
            ObjectKind::Measure { .. } | ObjectKind::Text { .. }
        ) || figure.points.contains_key(&id)
            || figure.curves.contains_key(&id)
    }

    /// Where two curves meet, in the order that the number of an intersection counts: from left to right, and one above
    /// the other from the bottom up.
    pub(crate) fn finite_meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let curves = self.finite_figure().curves;
        let (Some(a), Some(b)) = (curves.get(&first), curves.get(&second)) else {
            return Vec::new();
        };
        let meetings = self.residues().meetings(*a, *b);
        meetings.into_iter().map(vec2).collect()
    }

    /// Every line as it is drawn, in ID order: pieces inside the square from one side to another, with the mark of a new run
    /// between them.
    pub(crate) fn finite_curves(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let (residues, figure) = (self.residues(), self.finite_figure());
        let mut out: Vec<(ObjectId, Vec<f64>)> = figure
            .curves
            .iter()
            .filter_map(|(id, curve)| {
                let Curve::Line { at, along } = curve else {
                    return None;
                };
                Some((*id, residues.strokes(*at, *along)))
            })
            .collect();
        out.sort_unstable_by_key(|(id, _)| *id);
        out
    }

    /// The points of every line, circle and conic, `x0, y0, x1, y1, …`, in ID order; none in other geometries.
    pub fn finite_dots(&self) -> Vec<(ObjectId, Vec<f64>)> {
        if !self.is_finite_plane() {
            return Vec::new();
        }
        let (residues, figure) = (self.residues(), self.finite_figure());
        let mut out: Vec<(ObjectId, Vec<f64>)> = figure
            .curves
            .iter()
            .map(|(id, curve)| (*id, residues.dots(*curve)))
            .collect();
        out.sort_unstable_by_key(|(id, _)| *id);
        out
    }

    /// The line through two places, or the circle about the first through the second, while the second is still being chosen:
    /// its strokes, which a circle has none of, and its points. There are none of either while the two are one place.
    pub fn finite_preview(&self, circle: bool, from: Vec2, to: Vec2) -> [Vec<f64>; 2] {
        let residues = self.residues();
        let (from, to) = (residues.nearest(from), residues.nearest(to));
        match residues.line(from, to) {
            Some(_) if circle => [Vec::new(), residues.dots(residues.circle(from, to))],
            Some(line @ Curve::Line { at, along }) => {
                [residues.strokes(at, along), residues.dots(line)]
            }
            _ => Default::default(),
        }
    }

    pub(crate) fn finite_measurements(&self) -> Vec<Measurement> {
        let (residues, figure) = (self.residues(), self.finite_figure());
        self.objects
            .iter()
            .filter_map(|o| {
                let ObjectKind::Measure { targets, .. } = &o.kind else {
                    return None;
                };
                let ends = match targets[..] {
                    [a, b] => figure.points.get(&a).zip(figure.points.get(&b)),
                    _ => None,
                };
                Some(Measurement {
                    id: o.id,
                    value: ends.map(|(a, b)| residues.quadrance(*a, *b) as f64),
                    // Midway as it is drawn: between two points here there is nothing.
                    anchor: ends.map_or(Vec2::new(f64::NAN, f64::NAN), |(a, b)| {
                        (vec2(*a) + vec2(*b)) * 0.5
                    }),
                    dimension: None,
                })
            })
            .collect()
    }

    /// The square as it is exported: its points small, those of a curve open rings with thin lines from one to the next, and
    /// those of the figure filled.
    pub(crate) fn finite_scene(&self) -> Scene {
        let residues = self.residues();
        let side = residues.0 as f64 / 2.0;
        let corner = Vec2::new(side, side);
        let (min, max) = with_texts(self, corner * -1.1, corner * 1.1);
        // Dots and rings of a radius in pixels, as what every export fills or draws in its colour and strength.
        let pixel = (max.x - min.x) / EXPORT_PX;
        let ring = |at: Place, radius: f64, corners: u8| -> Vec<Vec2> {
            let turn = |i: u8| TAU * f64::from(i % corners) / f64::from(corners);
            let corner = |t: f64| vec2(at) + Vec2::new(t.cos(), t.sin()) * (radius * pixel);
            (0..=corners).map(|i| corner(turn(i))).collect()
        };
        let faint = Style {
            width: Some(1.0),
            opacity: Some(0.35),
            ..Style::default()
        };
        let border = [(-side, -side), (side, -side), (side, side), (-side, side)];
        let border = border.iter().cycle().take(5);
        let mut scene = Scene {
            min,
            max,
            regions: vec![SceneRegion {
                rings: residues.places().map(|at| ring(at, 2.0, 12)).collect(),
                whole: true,
                strength: 0.35,
                style: faint.clone(),
            }],
            textures: Vec::new(),
            points: Vec::new(),
            lines: Vec::new(),
            circles: Vec::new(),
            polygons: Vec::new(),
            paths: vec![ScenePath {
                runs: vec![border.map(|(x, y)| Vec2::new(*x, *y)).collect()],
                filled: false,
                style: faint,
            }],
            texts: Vec::new(),
            shapes: Vec::new(),
        };
        let figure = self.finite_figure();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let style = object.style.clone().unwrap_or_default();
            if let Some(curve) = figure.curves.get(&object.id) {
                let (on, mut radius) = (residues.on(*curve), 5.0);
                let mut drawn = |runs: Vec<Vec<Vec2>>, style: Style| {
                    scene.paths.push(ScenePath {
                        runs,
                        filled: false,
                        style,
                    });
                };
                if let Curve::Line { at, along } = curve {
                    radius = 2.8;
                    let pieces = residues.pieces(*at, *along).into_iter();
                    let thin = Style {
                        width: Some(style.width.unwrap_or(2.0) / 2.0),
                        ..style.clone()
                    };
                    let runs = pieces.flat_map(|piece| outside(piece, &on, radius * pixel));
                    drawn(runs.collect(), thin);
                }
                let rings = on.iter().map(|at| ring(*at, radius, 32)).collect();
                let solid = Style {
                    width: Some(style.width.unwrap_or(2.0) * 0.8),
                    dash: Dash::default(),
                    ..style
                };
                drawn(rings, solid);
            } else if let Some(at) = figure.points.get(&object.id) {
                let label = object.label.clone();
                scene.points.push(ScenePoint {
                    label: label.unwrap_or_else(|| format!("P{}", object.id.0)),
                    position: vec2(*at),
                    derived: !matches!(object.kind, ObjectKind::Point { .. }),
                    style,
                });
            }
        }
        scene
    }

    /// The plane on a torus in space as 3D items: its points, the closed lines `x = c` and `y = c` through them, and the
    /// figure, all of it `rise` of the way from the flat picture. The points of a line, circle or conic are point items with
    /// its number.
    pub fn finite_items(&self, rise: f64) -> Vec<Item> {
        let (residues, figure) = (self.residues(), self.finite_figure());
        let glue = residues.glue();
        let place = |p: Vec2| glue.risen(p, rise);
        let lay = |a: Vec2, b: Vec2| -> Vec<Vec3> {
            let steps = (a.distance(b) / glue.width * ROUND).ceil().max(1.0);
            let at = |i: i32| place(a + (b - a) * (f64::from(i) / steps));
            (0..=steps as i32).map(at).collect()
        };
        let (half, side) = (residues.half(), glue.width / 2.0);
        let across = (-half..=half).flat_map(|c| {
            let c = c as f64;
            [
                lay(Vec2::new(c, -side), Vec2::new(c, side)),
                lay(Vec2::new(-side, c), Vec2::new(side, c)),
            ]
        });
        let mut grid = Item::polyline(None, across.collect());
        grid.color = Some(GRID_COLOR.into());
        grid.opacity = GRID_LINES;
        let mut out = vec![grid];
        out.extend(residues.places().map(|at| {
            let mut point = Item::point(None, place(vec2(at)));
            point.color = Some(GRID_COLOR.into());
            point.opacity = GRID_POINTS;
            point
        }));
        let numbers: HashMap<ObjectId, (f64, Vec2)> = self
            .finite_measurements()
            .into_iter()
            .filter_map(|m| Some((m.id, (m.value?, m.anchor))))
            .collect();
        let (texts, live) = (self.text_positions(), self.live_texts());
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let written = |label: String, at: Vec2| {
                let position = place(at);
                Item {
                    label: Some(label),
                    kind: ItemKind::Label { position },
                    ..Item::point(None, position)
                }
            };
            let mut items = Vec::new();
            if let Some(curve) = figure.curves.get(&object.id) {
                if let Curve::Line { at, along } = curve {
                    let pieces = residues.pieces(*at, *along);
                    let runs = pieces.iter().map(|[a, b]| lay(*a, *b)).collect();
                    items.push(Item::polyline(None, runs));
                }
                let on = residues.on(*curve).into_iter();
                items.extend(on.map(|at| Item::point(None, place(vec2(at)))));
            } else if let Some(at) = figure.points.get(&object.id) {
                let label = object.label.clone();
                let label = label.unwrap_or_else(|| format!("P{}", object.id.0));
                items.push(Item::point(Some(label), place(vec2(*at))));
            } else if let Some((value, at)) = numbers.get(&object.id) {
                let text = format!("{} = {value}", Quantity::Quadrance.symbol());
                items.push(written(text, *at));
            } else if let (ObjectKind::Text { content, .. }, Some(at)) =
                (&object.kind, texts.get(&object.id))
            {
                let shown = live.get(&object.id).map_or(content, |text| &text.shown);
                items.push(written(shown.clone(), *at));
            }
            let style = object.style.clone().unwrap_or_default();
            for mut item in items {
                item.id = Some(object.id.0);
                item.color = style.color.clone();
                item.opacity = style.opacity.unwrap_or(item.opacity);
                out.push(item);
            }
        }
        // A point stands over the lines and circles through its place.
        out.sort_by_key(|item| item.label.is_some());
        out
    }

    /// The place of the square under a ray of the 3D view, before it is taken to the nearest point.
    pub fn finite_under(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        self.residues().glue().under(origin, direction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
    use crate::history::History;

    const PRIMES: [i64; 8] = [3, 5, 7, 11, 13, 17, 19, 23];

    fn plane(p: i64) -> Construction {
        Construction::new_finite().with_modulus(p).unwrap()
    }

    fn point(c: &mut Construction, (x, y): Place) -> ObjectId {
        c.add_point(vec2((x, y))).unwrap()
    }

    /// Whole numbers from 0 to `below - 1`, always the same ones.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, below: i64) -> i64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as i64 % below
        }
        fn place(&mut self, r: Residues) -> Place {
            (self.roll(r.0) - r.half(), self.roll(r.0) - r.half())
        }
        fn places<const N: usize>(&mut self, r: Residues) -> [Place; N] {
            let mut out = Vec::new();
            while out.len() < N {
                let at = self.place(r);
                if !out.contains(&at) {
                    out.push(at);
                }
            }
            out.try_into().unwrap()
        }
    }

    /// Every line once: the upright ones, and those of each slope through each point of the axis.
    fn every_line(r: Residues) -> Vec<Curve> {
        let all = -r.half()..=r.half();
        let steep = all.clone().map(|x| Curve::Line {
            at: (x, 0),
            along: (0, 1),
        });
        let slopes = all.clone().flat_map(|slope| {
            all.clone().map(move |y| Curve::Line {
                at: (0, y),
                along: (1, slope),
            })
        });
        steep.chain(slopes).collect()
    }

    #[test]
    fn residues_are_centred_and_every_one_but_zero_has_an_inverse() {
        for p in PRIMES {
            let r = Residues(p);
            for n in -100..=100 {
                let c = r.centred(n);
                assert!(c.abs() <= r.half() && (n - c) % p == 0);
                if r.residue(n) != 0 {
                    assert_eq!(r.residue(n * r.inverse(n)), 1);
                }
            }
            assert_eq!(r.places().count() as i64, p * p);
        }
        assert!((-5..100).filter(|n| is_modulus(*n)).eq(PRIMES));
    }

    #[test]
    fn it_is_an_affine_plane_for_every_prime() {
        for p in PRIMES {
            let r = Residues(p);
            let lines = every_line(r);
            assert_eq!(lines.len() as i64, p * p + p);
            let points: Vec<Vec<Place>> = lines.iter().map(|l| r.on(*l)).collect();
            assert!(points.iter().all(|on| on.len() as i64 == p));
            // Two points are on one line, the one that is drawn through them.
            let origin = (0, 0);
            for b in r.places().filter(|b| *b != origin) {
                let through = |line: &&Vec<Place>| line.contains(&origin) && line.contains(&b);
                assert_eq!(points.iter().filter(through).count(), 1);
                let line = r.on(r.line(origin, b).unwrap());
                assert!(points.contains(&line) && line.contains(&origin) && line.contains(&b));
            }
            assert!(r.line(origin, origin).is_none());
            // Through a point beside a line there is one that does not meet it, and all others meet it once.
            let mut dice = Dice(p as u64);
            for _ in 0..40 {
                let [a, b, c] = dice.places(r);
                let line = r.line(a, b).unwrap();
                if r.holds(line, c) {
                    continue;
                }
                let through = lines.iter().filter(|l| r.holds(**l, c));
                let meets: Vec<usize> = through.map(|l| r.meetings(line, *l).len()).collect();
                assert_eq!(meets.iter().filter(|n| **n == 0).count(), 1);
                assert_eq!(meets.iter().filter(|n| **n == 1).count() as i64, p);
            }
            // Three points that are not on one line.
            assert!(!r.holds(r.line((0, 0), (1, 0)).unwrap(), (0, 1)));
        }
    }

    #[test]
    fn a_circle_has_the_points_its_quadrance_says() {
        for p in PRIMES {
            let r = Residues(p);
            let squares = p % 4 == 1; // whether -1 is a square
            for center in [(0, 0), (1, -1), (r.half(), 1)] {
                for through in r.places().filter(|q| *q != center) {
                    let q = r.quadrance(center, through);
                    let points = r.on(r.circle(center, through));
                    assert!(points.iter().all(|at| r.quadrance(center, *at) == q));
                    assert!(points.contains(&through) && r.quadrance(through, center) == q);
                    let many = match (q, squares) {
                        (0, true) => 2 * p - 1,
                        (0, false) => 1,
                        (_, true) => p - 1,
                        (_, false) => p + 1,
                    };
                    assert_eq!(points.len() as i64, many, "p = {p}, Q = {q}");
                }
            }
            // Of quadrance 0 about a point that is no other's there is only the point itself.
            assert!(r
                .places()
                .all(|at| { squares || (r.quadrance((0, 0), at) == 0) == (at == (0, 0)) }));
        }
    }

    #[test]
    fn midpoints_parallels_and_perpendiculars_are_as_in_the_plane() {
        for p in PRIMES {
            let r = Residues(p);
            let mut dice = Dice(7 * p as u64);
            for _ in 0..25 {
                let [a, b, d] = dice.places(r);
                let mut c = plane(p);
                let [a, b, d] = [a, b, d].map(|at| point(&mut c, at));
                let [m, n] = [c.add_midpoint(a, b).unwrap(), c.add_midpoint(b, a).unwrap()];
                let line = c.add_line(a, b).unwrap();
                let upright = c.add_perpendicular(d, line).unwrap();
                let twice = c.add_perpendicular(d, upright).unwrap();
                let parallel = c.add_parallel(d, line).unwrap();
                let at = c.positions();
                assert_eq!(at[&m], at[&n]);
                let figure = c.finite_figure();
                let place = |id: ObjectId| figure.points[&id];
                let points = |id: ObjectId| r.on(figure.curves[&id]);
                assert!(points(line).contains(&place(m)));
                assert_eq!(
                    r.quadrance(place(a), place(m)),
                    r.quadrance(place(m), place(b))
                );
                assert_eq!(points(twice), points(parallel));
                let own = r.holds(figure.curves[&line], place(d));
                assert_eq!(points(parallel) == points(line), own);
                let Curve::Line { along: (u, v), .. } = figure.curves[&line] else {
                    panic!("a line");
                };
                // A direction of quadrance 0 is perpendicular to itself.
                let isotropic = r.residue(u * u + v * v) == 0;
                assert!(!isotropic || p % 4 == 1);
                assert_eq!(c.finite_meetings(line, upright).is_empty(), isotropic);
            }
        }
    }

    #[test]
    fn the_conic_through_five_points_of_a_circle_is_that_circle() {
        for p in PRIMES {
            let r = Residues(p);
            let mut dice = Dice(31 * p as u64);
            for _ in 0..40 {
                let [center, through] = dice.places(r);
                let circle = r.circle(center, through);
                let points = r.on(circle);
                if r.quadrance(center, through) != 0 && points.len() >= 5 {
                    assert_eq!(r.conic(&points[..5]), Some(circle));
                    assert_eq!(r.conic(&points[points.len() - 5..]), Some(circle));
                }
                // Any five that say one conic are on it, in whatever order they come.
                let mut five: [Place; 5] = dice.places(r);
                let Some(conic) = r.conic(&five) else {
                    continue;
                };
                assert!(five.iter().all(|at| r.holds(conic, *at)));
                five.reverse();
                assert_eq!(r.conic(&five), Some(conic));
            }
            // Four on one line and one beside it are on a line pair for every line through that one.
            if p > 3 {
                assert_eq!(r.conic(&[(-1, 0), (0, 0), (1, 0), (2, 0), (0, 1)]), None);
            }
            // Three on one line and two beside it are on two lines.
            let two = r
                .conic(&[(-1, 0), (0, 0), (1, 0), (0, 1), (1, -1)])
                .unwrap();
            assert_eq!(r.on(two).len() as i64, 2 * p - 1);
        }
    }

    #[test]
    fn meetings_are_on_both_curves_and_in_one_order() {
        for p in PRIMES {
            let r = Residues(p);
            let mut dice = Dice(101 * p as u64);
            for _ in 0..60 {
                let [a, b, d, e] = dice.places(r);
                let (line, circle, other) = (r.line(a, b).unwrap(), r.circle(d, e), r.circle(a, d));
                let conic = r.conic(&dice.places::<5>(r)).unwrap_or(circle);
                for (f, g, most) in [
                    (line, circle, 2),
                    (line, conic, 2),
                    (circle, other, 2),
                    (circle, conic, 4),
                ] {
                    let common = r.meetings(f, g);
                    assert!(common.len() <= most, "{common:?}");
                    assert!(common.iter().all(|at| r.holds(f, *at) && r.holds(g, *at)));
                    assert!(common.is_sorted());
                    assert_eq!(common, r.meetings(g, f));
                    // None is left out unless the curves have a line in common, or are the same.
                    let all = r.on(f).into_iter().filter(|at| r.holds(g, *at)).count();
                    assert!(
                        common.len() == all || common.is_empty() && (all as i64 >= p || f == g)
                    );
                }
                assert!(r.meetings(circle, circle).is_empty() && r.meetings(line, line).is_empty());
            }
        }
        let mut c = plane(7);
        let [o, a, b, d] = [(0, 0), (1, 0), (0, 1), (3, 2)].map(|at| point(&mut c, at));
        let circle = c.add_circle(o, a).unwrap();
        let line = c.add_line(a, b).unwrap();
        let first = c.add_intersection(circle, line, 0).unwrap();
        let second = c.add_intersection(line, circle, 1).unwrap();
        assert_eq!(c.positions()[&first], Vec2::new(0.0, 1.0));
        assert_eq!(c.positions()[&second], Vec2::new(1.0, 0.0));
        let near = c.add_intersection_near(circle, line, Vec2::new(2.0, 0.0));
        assert_eq!(c.positions()[&near.unwrap()], Vec2::new(1.0, 0.0));
        assert!(c.add_intersection(circle, line, 2).is_err());
        let beside = c.add_parallel(d, line).unwrap();
        assert!(c.add_intersection(beside, line, 0).is_err());
        assert!(c.add_intersection(line, line, 0).is_err());
        c.validate().unwrap();
    }

    #[test]
    fn a_line_is_drawn_through_its_points_from_side_to_side() {
        for p in PRIMES {
            let r = Residues(p);
            let side = p as f64 / 2.0;
            for line in every_line(r) {
                let Curve::Line { at, along } = line else {
                    panic!("a line");
                };
                let d = r.shortest(along);
                assert_eq!(r.residue(d.0 * along.1 - d.1 * along.0), 0);
                let pieces = r.pieces(at, along);
                let whole: f64 = pieces.iter().map(|[a, b]| a.distance(*b)).sum();
                assert!((whole - p as f64 * vec2(d).length()).abs() < 1e-9);
                for [a, b] in &pieces {
                    for end in [a, b] {
                        assert!(
                            (end.x.abs().max(end.y.abs()) - side).abs() < 1e-9,
                            "{end:?}"
                        );
                    }
                }
                // Each of its points is on just one piece, and no other point of the plane is on any.
                for place in r.places() {
                    let at = vec2(place);
                    let through = |[a, b]: &&[Vec2; 2]| {
                        (a.distance(at) + at.distance(*b) - a.distance(*b)).abs() < 1e-9
                    };
                    let many = pieces.iter().filter(through).count();
                    assert_eq!(many, usize::from(r.holds(line, place)), "p = {p}, {line:?}");
                }
            }
        }
        // The shortest direction of slope 3 mod 7 falls by one over two to the right.
        assert_eq!(Residues(7).shortest((1, 3)), (2, -1));
    }

    #[test]
    fn a_curve_is_seen_before_its_second_point_is_put_down() {
        let mut c = plane(7);
        let ends = [(0, 0), (2, 1)].map(|at| point(&mut c, at));
        let line = c.add_line(ends[0], ends[1]).unwrap();
        let circle = c.add_circle(ends[0], ends[1]).unwrap();
        // The pointer is only near the place.
        let near = |circle| c.finite_preview(circle, Vec2::new(0.2, -0.1), Vec2::new(1.7, 1.4));
        let dots = c.finite_dots();
        let of = |id: ObjectId| {
            dots.iter()
                .find(|(found, _)| *found == id)
                .unwrap()
                .1
                .clone()
        };
        let [strokes, points] = near(false);
        assert_eq!(points, of(line));
        assert_eq!(strokes.len(), c.finite_curves()[0].1.len());
        // The points come as the strokes reach them.
        let mut pieces = strokes.split(|n| n.is_nan() || *n == NEXT_RUN);
        let (mut piece, mut last) = (pieces.next().unwrap(), 0.0);
        for on in points.chunks(2) {
            let on = Vec2::new(on[0], on[1]);
            loop {
                if let [x0, y0, x1, y1] = piece {
                    let (from, to) = (Vec2::new(*x0, *y0), Vec2::new(*x1, *y1));
                    let way = (on - from).length();
                    if (way + (to - on).length() - (to - from).length()).abs() < 1e-9 && way > last
                    {
                        last = way;
                        break;
                    }
                }
                (piece, last) = (pieces.next().unwrap(), 0.0);
            }
        }
        assert_eq!(near(true), [Vec::new(), of(circle)]);
        let nothing = c.finite_preview(true, Vec2::new(0.2, 0.0), Vec2::new(-0.3, 0.1));
        assert!(nothing.iter().all(Vec::is_empty));
    }

    #[test]
    fn points_snap_and_stay_in_the_square() {
        let mut c = plane(7);
        let a = c.add_point(Vec2::new(0.4, -1.6)).unwrap();
        assert_eq!(c.positions()[&a], Vec2::new(0.0, -2.0));
        let mut history = History::new();
        history.move_point(&mut c, a, Vec2::new(0.3, -2.4)).unwrap();
        assert!(!history.can_undo());
        history.move_point(&mut c, a, Vec2::new(90.0, 1.2)).unwrap();
        history.move_point(&mut c, a, Vec2::new(90.0, 2.2)).unwrap();
        assert_eq!(c.positions()[&a], Vec2::new(3.0, 2.0));
        assert_eq!(history.undo_len(), 1);
        assert!(history.undo(&mut c));
        assert_eq!(c.positions()[&a], Vec2::new(0.0, -2.0));
        assert!(history.redo(&mut c));
        assert_eq!(c.positions()[&a], Vec2::new(3.0, 2.0));
        let made = history.record_duplicate(&mut c, &[a], Vec2::new(0.4, -0.4));
        // To the left, for there is no room on the right.
        let copy = c.objects().last().unwrap().id;
        assert!(made.is_ok() && copy != a);
        assert_eq!(c.positions()[&copy], Vec2::new(2.0, 3.0));
        c.validate().unwrap();
    }

    #[test]
    fn quadrance_is_measured_and_everything_with_an_order_is_refused() {
        let mut c = plane(7);
        let [a, b, d] = [(0, 0), (3, 2), (-1, 2)].map(|at| point(&mut c, at));
        let q = c.add_measure(Quantity::Quadrance, vec![a, b]).unwrap();
        let m = &c.measurements(50.0)[0];
        assert_eq!(
            (m.id, m.value, m.anchor),
            (q, Some(6.0), Vec2::new(1.5, 1.0))
        );
        assert!(c.add_measure(Quantity::Distance, vec![a, b]).is_err());
        let line = c.add_line(a, b).unwrap();
        assert!(c.add_measure(Quantity::Slope, vec![line]).is_err());
        let before = c.clone();
        let refused = [
            c.add_segment(a, b),
            c.add_ray(a, b),
            c.add_polygon(&[a, b, d]),
            c.add_angle(a, b, d),
            c.add_perpendicular_bisector(a, b),
            c.add_reflection(d, line),
            c.add_circle_radius(a, 2.0),
        ];
        for one in refused {
            let message = one.unwrap_err().to_string();
            assert!(message.contains("finite plane"), "{message}");
        }
        assert_eq!(c, before);
        let mut flat = Construction::new();
        let [a, b] =
            [(0.0, 0.0), (1.0, 0.0)].map(|(x, y)| flat.add_point(Vec2::new(x, y)).unwrap());
        assert!(flat.add_measure(Quantity::Quadrance, vec![a, b]).is_err());
    }

    fn figure(p: i64) -> Construction {
        let mut c = plane(p);
        let five = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1)].map(|at| point(&mut c, at));
        let line = c.add_line(five[0], five[4]).unwrap();
        c.add_circle(five[0], five[1]).unwrap();
        c.add_conic_through(&five).unwrap();
        c.add_perpendicular(five[1], line).unwrap();
        c.add_measure(Quantity::Quadrance, vec![five[0], five[4]])
            .unwrap();
        c.add_text("mod p", Vec2::new(-1.0, 0.5), None).unwrap();
        c.set_label(line, Some("g".into())).unwrap();
        c.show_name(line, true).unwrap();
        c
    }

    #[test]
    fn a_file_comes_back_and_bad_ones_are_refused() {
        for p in PRIMES {
            let c = figure(p);
            assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        }
        let json = figure(7).to_json().unwrap().replace([' ', '\n'], "");
        let config = r#""geometry":{"family":"finite","model":"finite_grid","finite":{"p":7}}"#;
        assert!(json.contains(config), "{json}");
        let read = |config: &str| {
            Construction::from_json(
                &json.replace(r#""model":"finite_grid","finite":{"p":7}"#, config),
            )
        };
        assert!(read(r#""model":"finite_grid","finite":{"p":7}"#).is_ok());
        for p in ["4", "1", "29", "2", "0", "-7", "7.5", "null"] {
            let config = format!(r#""model":"finite_grid","finite":{{"p":{p}}}"#);
            assert!(read(&config).is_err(), "{p}");
        }
        assert!(read(r#""model":"finite_grid""#).is_err());
        assert!(read(r#""model":"cartesian","finite":{"p":7}"#).is_err());
        assert!(read(r#""model":"finite_grid","finite":{"p":7,"q":1}"#).is_err());
        // Another family has no prime, and a point is on the grid and in the square.
        let flat = Construction::new().to_json().unwrap();
        let odd = flat.replacen('{', r#"{"geometry":{"finite":{"p":7}},"#, 1);
        assert!(Construction::from_json(&flat).is_ok() && Construction::from_json(&odd).is_err());
        for at in [0.5, 4.0] {
            let mut c = figure(7);
            c.objects[0].kind = ObjectKind::Point {
                position: Vec2::new(at, 0.0),
            };
            assert!(c.validate().is_err());
        }
    }

    #[test]
    fn another_prime_keeps_what_fits_and_one_drag_is_one_step() {
        let mut c = plane(11);
        let [a, b] = [(5, -4), (1, 1)].map(|at| point(&mut c, at));
        let before = c.clone();
        let mut history = History::new();
        history.set_modulus(&mut c, 7).unwrap();
        assert_eq!(c.positions()[&a], Vec2::new(3.0, -3.0));
        history.set_modulus(&mut c, 3).unwrap();
        assert_eq!(c.positions()[&a], Vec2::new(1.0, -1.0));
        history.set_modulus(&mut c, 23).unwrap();
        // The way through the small square has not moved it.
        assert_eq!(c.positions()[&a], Vec2::new(5.0, -4.0));
        assert_eq!(c.positions()[&b], Vec2::new(1.0, 1.0));
        assert_eq!(history.undo_len(), 1);
        history.begin_gesture();
        history.set_modulus(&mut c, 23).unwrap();
        assert_eq!(history.undo_len(), 1);
        history.set_modulus(&mut c, 5).unwrap();
        assert_eq!(history.undo_len(), 2);
        assert!(history.set_modulus(&mut c, 9).is_err());
        assert!(history.undo(&mut c));
        assert!(history.undo(&mut c));
        assert_eq!(c, before);
        assert!(history.redo(&mut c));
        assert_eq!(c.geometry.finite, Some(FiniteConfig { p: 23 }));
        assert!(history.set_modulus(&mut Construction::new(), 7).is_err());
    }

    #[test]
    fn the_flat_plane_becomes_finite_and_comes_back() {
        let mut c = Construction::new();
        let [a, b, d] = [(0.2, 0.1), (9.0, 1.4), (-0.3, 2.6)]
            .map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let line = c.add_line(a, b).unwrap();
        let circle = c.add_circle(a, d).unwrap();
        let segment = c.add_segment(a, d).unwrap();
        let mut history = History::new();
        let target = GeometryFamily::Finite;
        let report = history.switch_plane(&mut c, target, false).unwrap();
        assert_eq!(report.blockers.objects, [segment]);
        assert!(!c.is_finite_plane());
        let report = history.switch_plane(&mut c, target, true).unwrap();
        assert!(report.blockers.is_empty() && c.is_finite_plane());
        let at = c.positions();
        assert_eq!(at[&a], Vec2::ZERO);
        assert_eq!(at[&b], Vec2::new(3.0, 1.0));
        assert_eq!(at[&d], Vec2::new(0.0, 3.0));
        assert!(c.finite_curve_defined(line) && c.finite_curve_defined(circle));
        let q = c.add_measure(Quantity::Quadrance, vec![a, b]).unwrap();
        let flat = GeometryFamily::Euclidean;
        let report = history.switch_plane(&mut c, flat, false).unwrap();
        assert_eq!(report.blockers.objects, [q]);
        history.switch_plane(&mut c, flat, true).unwrap();
        assert_eq!(c.geometry, GeometryConfig::default());
        assert_eq!(c.circle_geometries()[&circle], (Vec2::ZERO, 3.0));
        assert!(c.finite_dots().is_empty());
    }

    #[test]
    fn it_is_drawn_exported_and_laid_on_a_torus() {
        for p in PRIMES {
            let mut c = figure(p);
            let circle = c.objects()[6].id;
            c.show_name(circle, true).unwrap();
            let lines = c.view_curves(c.view_map(), 50.0, 0.25);
            assert_eq!(lines.len(), 2);
            let dots = c.finite_dots();
            assert_eq!(dots.len(), 4);
            assert!(dots[0].1.len() as i64 == 2 * p && dots[0].0 == lines[0].0);
            assert!(c.circle_geometries().is_empty() && c.conic_geometries().is_empty());
            let options = ExportOptions::default();
            let svg = to_svg(&c, &options).unwrap();
            assert!(svg.contains(">Q = 1</text>") && svg.contains(">mod p</text>"));
            assert!(svg.contains(">g</text>") && svg.contains(">a</text>"));
            // The points of the plane are one shape, and those of a curve are open rings, at which its thin line ends.
            let shapes: Vec<&str> = svg.lines().filter(|l| l.contains("fill-rule")).collect();
            assert_eq!(shapes.len(), 1);
            assert_eq!(shapes[0].matches('M').count(), (p * p) as usize);
            let scene = c.finite_scene();
            let round = |path: &&ScenePath| path.runs.iter().all(|run| run.len() == 33);
            let rings: Vec<usize> = (scene.paths.iter().filter(round))
                .map(|path| path.runs.len())
                .collect();
            let many: Vec<usize> = dots.iter().map(|(_, at)| at.len() / 2).collect();
            assert_eq!(rings, many);
            let places: Vec<Vec2> = (dots[0].1.chunks(2))
                .map(|at| Vec2::new(at[0], at[1]))
                .collect();
            let thin = &scene.paths[1].runs;
            assert!(thin.len() as i64 >= p);
            assert!((thin.iter().flatten())
                .all(|end| places.iter().all(|at| at.distance(*end) > 0.005)));
            assert_eq!(svg.matches("<circle").count(), 5);
            assert!(!to_pdf(&c, &options).unwrap().is_empty());
            assert!(!to_tikz(&c, &options).unwrap().is_empty());

            let items = c.finite_items(1.0);
            let points = |i: &&Item| matches!(i.kind, ItemKind::Point { .. });
            let marks = (p * p) as usize + many.iter().sum::<usize>() + 5;
            assert_eq!(items.iter().filter(points).count(), marks);
            assert!(items.iter().all(|i| i.validate().is_ok()));
            let named = |text: &str| items.iter().any(|i| i.label.as_deref() == Some(text));
            assert!(named("Q = 1") && named("mod p"));
            // A press from above on the highest point of the torus is on y = p / 4.
            let hit = c.finite_under(Vec3::new(1.0, 0.0, 5.0), Vec3::new(0.0, 0.0, -1.0));
            let hit = hit.unwrap();
            assert!(
                hit.x.abs() < 0.05 && (hit.y - p as f64 / 4.0).abs() < 0.05,
                "{hit:?}"
            );
        }
    }
}
