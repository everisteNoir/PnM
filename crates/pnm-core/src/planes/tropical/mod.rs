//! The tropical plane: a sum is the larger of two numbers and a product their ordinary sum.
//!
//! A line is where two of `x + a`, `y + b` and `c` are the largest of the three: three rays from one vertex, to the left, down
//! and up to the right. Two lines meet in one place whatever their position, and five places have one conic through them:
//! where there would be more, the one that stays when everything is moved a little is taken. A curve of degree `d` has `d`
//! rays each way, and two curves meet as often as the product of their degrees, counted with multiplicity.
//!
//! An ordinary curve drawn on paper with logarithmic axes is nearly such a one. `thin` says how nearly (see `amoeba`).

mod amoeba;
mod poly;

use super::raised::{figure, ground};
use super::{Built, Drawn, Plane};
use crate::space::{Item, ItemKind, Vec3};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, MAX_ABS_COORDINATE,
};
use poly::{corner, terms_of, Edge, Path, Poly, EXPONENTS, MOST_DEGREE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How far a ray is drawn.
const REACH: f64 = 1.0e5;
/// Half the side of the square that the 3D view shows, at least and at most, and by how much more than the figure.
const WINDOW: std::ops::RangeInclusive<f64> = 5.0..=40.0;
const ROOM: f64 = 1.25;
/// How steep the roof is where it is steepest along an axis.
const STEEP: f64 = 0.5;
/// The strengths of the faces of the roof and of its border.
const FACES: f64 = 0.22;
const BORDER: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tropical {
    /// How close the picture of lines and curves is to the tropical one: 1 is that itself, and at 0 they are drawn as
    /// ordinary ones are on logarithmic axes of base e. The base grows on the way.
    pub thin: f64,
    /// The curve whose roof the 3D view shows; the last one that is shown, unless there is this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof: Option<ObjectId>,
}

impl Default for Tropical {
    fn default() -> Self {
        Self {
            thin: 1.0,
            roof: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Shape {
    /// A line or a curve of a higher degree.
    Curve(Poly),
    /// The part of a line between two places.
    Path(Path),
}

impl Shape {
    /// The whole curve it is a part of.
    fn poly(&self) -> Poly {
        match self {
            Self::Curve(poly) => *poly,
            Self::Path(path) => Poly::line(path.corner),
        }
    }

    fn holds(&self, p: Vec2) -> bool {
        match self {
            Self::Curve(_) => true,
            Self::Path(path) => path.holds(p),
        }
    }
}

#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Vec2>,
    shapes: HashMap<ObjectId, Shape>,
}

/// Every place where two shapes meet, as often as they meet there.
fn meetings(a: &Shape, b: &Shape) -> Vec<Vec2> {
    let all = a.poly().meetings(&b.poly());
    all.into_iter()
        .filter(|(p, _)| p.is_valid() && a.holds(*p) && b.holds(*p))
        .flat_map(|(p, times)| std::iter::repeat_n(p, times as usize))
        .collect()
}

fn figure_of(c: &Construction) -> Figure {
    let mut ordered: Vec<_> = c.objects.iter().collect();
    ordered.sort_by_key(|o| o.id);
    let mut figure = Figure::default();
    for object in ordered {
        if let Some(at) = point(&figure, &object.kind) {
            figure.points.insert(object.id, at);
        } else if let Some(shape) = shape(&figure, &object.kind) {
            figure.shapes.insert(object.id, shape);
        }
    }
    figure
}

fn point(figure: &Figure, kind: &ObjectKind) -> Option<Vec2> {
    match kind {
        ObjectKind::Point { position } => Some(*position),
        ObjectKind::Intersection {
            first,
            second,
            index,
            ..
        } => {
            let (a, b) = (figure.shapes.get(first)?, figure.shapes.get(second)?);
            meetings(a, b).get(usize::from(*index)).copied()
        }
        ObjectKind::PointOn {
            curve, parameter, ..
        } => match figure.shapes.get(curve)? {
            Shape::Curve(poly) => poly.place(parameter.clamp(0.0, poly.range().next_down())),
            Shape::Path(path) => Some(path.place(parameter.clamp(0.0, 1.0))),
        }
        .filter(|p| p.is_valid()),
        _ => None,
    }
}

fn shape(figure: &Figure, kind: &ObjectKind) -> Option<Shape> {
    let at = |id: &ObjectId| figure.points.get(id).copied();
    match kind {
        ObjectKind::Line { start, end } => {
            Some(Shape::Curve(Poly::line(corner(at(start)?, at(end)?))))
        }
        ObjectKind::Segment { start, end } => Path::between(at(start)?, at(end)?).map(Shape::Path),
        ObjectKind::ConicFive { points } => {
            let places = points.iter().map(at).collect::<Option<Vec<_>>>()?;
            Poly::through(&places).map(Shape::Curve)
        }
        ObjectKind::Built {
            what: Built::TropicalCurve,
            numbers,
            ..
        } => Poly::new(numbers).map(Shape::Curve),
        _ => None,
    }
}

/// The sides of a polygon in one closed run.
fn outline(figure: &Figure, vertices: &[ObjectId]) -> Option<Vec<Vec2>> {
    let corners = vertices.iter().map(|v| figure.points.get(v).copied());
    let corners = corners.collect::<Option<Vec<_>>>()?;
    let mut out = vec![*corners.first()?];
    for (i, a) in corners.iter().enumerate() {
        let side = Path::between(*a, corners[(i + 1) % corners.len()])?;
        out.extend(side.corners().into_iter().skip(1));
    }
    Some(out)
}

/// The two ends of an edge as it is drawn.
fn ends(edge: &Edge) -> [Vec2; 2] {
    let (mut min, mut max) = (edge.min, edge.max);
    if max == f64::INFINITY {
        max = min + REACH;
    } else if min == f64::NEG_INFINITY {
        min = max - REACH;
    }
    [min, max].map(|s| edge.place(s))
}

fn flat(runs: Vec<Vec<Vec2>>) -> Vec<f64> {
    let mut out = Vec::new();
    for run in runs {
        if !out.is_empty() {
            out.extend([f64::NAN, f64::NAN]);
        }
        out.extend(run.iter().flat_map(|p| [p.x, p.y]));
    }
    out
}

/// The roof over a square in the middle of the plane, `height` of its full height up.
struct Roof {
    poly: Option<Poly>,
    half: f64,
    height: f64,
}

impl Roof {
    fn corner(&self) -> Vec2 {
        Vec2::new(self.half, self.half)
    }

    /// What of its steepness a term has in space.
    fn scale(&self, poly: &Poly) -> f64 {
        self.height * STEEP / poly.degree() as f64
    }

    /// The place of the roof over one of the plane. The term without `x` and `y` is level, and the largest far to the lower
    /// left; there the roof lies on the ground.
    fn over(&self, p: Vec2) -> Vec3 {
        let z = self.poly.map_or(0.0, |poly| {
            (poly.value(p) - poly.numbers()[0]) * self.scale(&poly)
        });
        Vec3::new(p.x, p.y, z)
    }

    fn holds(&self, p: Vec2) -> bool {
        p.x.abs().max(p.y.abs()) <= self.half
    }

    /// A straight piece of the plane on the roof, as far as the square goes: it bends where it goes over an edge.
    fn lay(&self, a: Vec2, b: Vec2) -> Vec<Vec3> {
        let corner = self.corner();
        let way = b - a;
        let Some((from, to)) =
            crate::export::clip_parameters(a, way, 0.0, 1.0, corner * -1.0, corner)
        else {
            return Vec::new();
        };
        let mut at = vec![from, to];
        if let Some(poly) = &self.poly {
            let terms = 0..poly.numbers().len();
            let leads = terms.map(|k| (poly.term(k, a), poly.term(k, b)));
            let leads: Vec<(f64, f64)> = leads.collect();
            for (i, (a, b)) in leads.iter().enumerate() {
                for (c, d) in &leads[i + 1..] {
                    let (apart, then) = (a - c, b - d);
                    let met = apart / (apart - then);
                    if apart * then < 0.0 && met > from && met < to {
                        at.push(met);
                    }
                }
            }
            at.sort_by(f64::total_cmp);
        }
        let mut out: Vec<Vec3> = at.into_iter().map(|t| self.over(a + way * t)).collect();
        // Most of the terms that are equal somewhere are below the roof there.
        let straight = |a: Vec3, b: Vec3, c: Vec3| {
            b.sub(a).cross(c.sub(a)).length() <= crate::PARAMETER_TOLERANCE * self.half
        };
        let mut kept: Vec<Vec3> = Vec::with_capacity(out.len());
        for p in out.drain(..) {
            while kept.len() > 1 && straight(kept[kept.len() - 2], kept[kept.len() - 1], p) {
                kept.pop();
            }
            kept.push(p);
        }
        kept
    }
}

impl Tropical {
    /// The base of the logarithms is `e^(1/this)`.
    fn softness(&self) -> f64 {
        1.0 - self.thin
    }

    /// A curve as it is drawn.
    fn drawn(&self, poly: &Poly, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Vec<Vec2>> {
        let (base, tolerance) = (self.softness(), tolerance_px / pixels_per_unit);
        // No side of the band is farther than this from the tropical curve.
        let wide = base * (poly.numbers().len() as f64).ln();
        if wide > tolerance {
            amoeba::sides(poly, base, tolerance)
        } else {
            poly.edges().iter().map(|e| ends(e).to_vec()).collect()
        }
    }

    fn roof(&self, c: &Construction, figure: &Figure, height: f64) -> Roof {
        let curve = |o: &&GeometryObject| match figure.shapes.get(&o.id) {
            Some(Shape::Curve(poly)) if !o.hidden => Some(*poly),
            _ => None,
        };
        let chosen = self.roof.and_then(|id| c.get(id));
        let last = || c.objects.iter().rev().find_map(|o| curve(&o));
        let poly = chosen.and_then(|o| curve(&o)).or_else(last);
        let vertices = poly.iter().flat_map(Poly::vertices).map(|(p, _)| p);
        let far = figure
            .points
            .values()
            .copied()
            .chain(vertices)
            .fold(0.0, |far: f64, p| far.max(p.x.abs()).max(p.y.abs()));
        Roof {
            poly,
            half: (ROOM * far).clamp(*WINDOW.start(), *WINDOW.end()),
            height,
        }
    }
}

impl Plane for Tropical {
    fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.thin)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Text { .. }
                | ObjectKind::Built {
                    what: Built::TropicalCurve,
                    ..
                }
        )
    }

    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        let fits = |o: &GeometryObject| match &o.kind {
            ObjectKind::Built { of, numbers, .. } => {
                of.is_empty()
                    && (2..=MOST_DEGREE).any(|d| terms_of(d) == numbers.len())
                    && numbers.iter().all(|n| n.abs() <= MAX_ABS_COORDINATE)
            }
            _ => true,
        };
        if c.objects.iter().all(fits) {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "a tropical curve has 6 numbers, or 10 for degree 3, none of them too large".into(),
            ))
        }
    }

    fn most_meetings(&self) -> usize {
        MOST_DEGREE * MOST_DEGREE
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        figure_of(c).points
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        figure_of(c).shapes.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = figure_of(c);
        match c.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Polygon { vertices }) => outline(&figure, vertices).is_some(),
            Some(ObjectKind::Text { .. }) => true,
            _ => figure.points.contains_key(&id) || figure.shapes.contains_key(&id),
        }
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let shapes = figure_of(c).shapes;
        let both = shapes.get(&first).zip(shapes.get(&second));
        both.map_or_else(Vec::new, |(a, b)| meetings(a, b))
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        Some(match figure_of(c).shapes.get(&curve)? {
            Shape::Curve(poly) => (0.0, poly.range()),
            Shape::Path(_) => (0.0, 1.0),
        })
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        match figure_of(c).shapes.get(&curve)? {
            Shape::Curve(poly) => poly.nearest(near),
            Shape::Path(path) => Some(path.nearest(near)),
        }
        .filter(|t| t.is_finite())
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let figure = figure_of(c);
        let drawn = |object: &GeometryObject| {
            let runs = match (&object.kind, figure.shapes.get(&object.id)) {
                (ObjectKind::Polygon { vertices }, _) => vec![outline(&figure, vertices)?],
                (_, Some(Shape::Curve(poly))) => self.drawn(poly, pixels_per_unit, tolerance_px),
                (_, Some(Shape::Path(path))) => vec![path.corners()],
                _ => return None,
            };
            Some((object.id, flat(runs)))
        };
        c.objects.iter().filter_map(drawn).collect()
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((1.0, 0, Vec2::ZERO))
    }

    /// The flat picture on the roof of a curve: over every place stands the largest of its terms there. The roof is convex,
    /// each of its faces belongs to one term, and its edges stand over the curve.
    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let figure_now = figure_of(c);
        let roof = self.roof(c, &figure_now, rise);
        let corner = roof.corner();
        let mut out = Vec::new();
        let corners = [
            corner * -1.0,
            Vec2::new(corner.x, -corner.y),
            corner,
            Vec2::new(-corner.x, corner.y),
        ];
        let border = (0..4).flat_map(|i| roof.lay(corners[i], corners[(i + 1) % 4]));
        out.push(ground(Item::polyline(None, vec![border.collect()]), BORDER));
        for poly in roof.poly.iter().filter(|_| rise > 0.0) {
            for term in 0..poly.numbers().len() {
                let region = poly.region(term, corner * -1.0, corner);
                if region.is_empty() {
                    continue;
                }
                let ring = region.iter().map(|(p, _)| roof.over(*p)).collect();
                let face = Item {
                    kind: ItemKind::Polygon { ring },
                    ..Item::point(None, Vec3::new(0.0, 0.0, 0.0))
                };
                out.push(ground(face, FACES * rise));
            }
        }
        // As fine as on a screen where the square is a thousand pixels wide.
        let curves = self.curves(c, 500.0 / roof.half, 0.25);
        out.extend(figure(c, curves, &|a, b| roof.lay(a, b), &|p| {
            roof.holds(p).then(|| roof.over(p))
        }));
        out
    }

    fn under(&self, c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let roof = self.roof(c, &figure_of(c), 1.0);
        let at = |t: f64| Vec2::new(origin.x + t * direction.x, origin.y + t * direction.y);
        // How far the ray is above the plane of one term, and how that changes along it.
        let met = |level: Vec3, height: f64| {
            let above = origin.z - height - level.x * origin.x - level.y * origin.y;
            let falls = level.x * direction.x + level.y * direction.y - direction.z;
            above / falls
        };
        let Some(poly) = &roof.poly else {
            let t = met(Vec3::new(0.0, 0.0, 0.0), 0.0);
            return Some(at(t)).filter(|p| t > 0.0 && p.is_valid() && roof.holds(*p));
        };
        let scale = roof.scale(poly);
        let faces = (0..poly.numbers().len()).filter_map(|term| {
            let (i, j) = EXPONENTS[term];
            let slope = Vec3::new(f64::from(i) * scale, f64::from(j) * scale, 0.0);
            let t = met(slope, (poly.numbers()[term] - poly.numbers()[0]) * scale);
            let p = at(t);
            let on = t > 0.0 && p.is_valid() && roof.holds(p);
            (on && poly
                .nearly_largest(p, crate::PARAMETER_TOLERANCE)
                .contains(&term))
            .then_some((t, p))
        });
        let nearest = faces.min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(nearest.1)
    }

    /// The curve is taken hold of where it is nearest: an edge goes to both sides, and a vertex every way, while the terms
    /// that are not equal there stay as they are.
    fn pulled(
        &self,
        c: &Construction,
        id: ObjectId,
        from: Vec2,
        to: Vec2,
        reach: f64,
    ) -> Option<Vec<f64>> {
        let ObjectKind::Built { numbers, .. } = &c.get(id)?.kind else {
            return None;
        };
        let poly = Poly::new(numbers)?;
        let held = poly.nearly_largest(from, reach);
        let exponent = |term: &usize| {
            let (i, j) = EXPONENTS[*term];
            Vec2::new(f64::from(i), f64::from(j))
        };
        let sum = held.iter().fold(Vec2::ZERO, |sum, k| sum + exponent(k));
        let middle = sum * (1.0 / held.len() as f64);
        let (way, mut out) = (to - from, numbers.clone());
        for term in &held {
            let more = exponent(term) - middle;
            out[*term] -= more.x * way.x + more.y * way.y;
        }
        Some(out)
    }

    /// * `preview` `[kind, x0, y0, x1, y1]`: the segment (0) or line (1) through two places that are not in the figure yet, as
    ///   runs.
    /// * `edges` `[id]`: for each edge of a line or curve the exponents of its two terms, which are the ends of the edge of the
    ///   subdivision that belongs to it, its weight, its lattice length (infinite for a ray) and its two ends as they are
    ///   drawn: `i0, j0, i1, j1, weight, length, x0, y0, x1, y1`.
    /// * `vertices` `[id]`: `x, y` and the multiplicity of each vertex, twice the area of its cell of the subdivision.
    /// * `terms` `[id, x0, y0, x1, y1]`: for each term `i, j`, its number, and the middle of where it is the largest in a
    ///   window, NaN where it is not.
    /// * `meetings` `[id, id]`: `x, y` and the multiplicity of each place where two of them meet.
    fn ask(&self, c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let figure = figure_of(c);
        let shape = |n: usize| {
            let id = with.get(n).map(|id| ObjectId(*id as u32))?;
            figure.shapes.get(&id)
        };
        match (what, with) {
            ("preview", [kind, x0, y0, x1, y1]) => {
                let (a, b) = (Vec2::new(*x0, *y0), Vec2::new(*x1, *y1));
                flat(match *kind as i64 {
                    0 => Path::between(a, b).iter().map(Path::corners).collect(),
                    1 => {
                        let line = Poly::line(corner(a, b));
                        line.edges().iter().map(|e| ends(e).to_vec()).collect()
                    }
                    _ => Vec::new(),
                })
            }
            ("edges", _) => shape(0).map_or_else(Vec::new, |s| {
                let edges = s.poly().edges().into_iter();
                let row = |edge: Edge| {
                    let ((i, j), (k, l)) = (EXPONENTS[edge.terms.0], EXPONENTS[edge.terms.1]);
                    let [a, b] = ends(&edge);
                    let whole = [i, j, k, l, edge.weight].map(f64::from);
                    let rest = [edge.max - edge.min, a.x, a.y, b.x, b.y];
                    whole.into_iter().chain(rest)
                };
                edges.flat_map(row).collect()
            }),
            ("vertices", _) => shape(0).map_or_else(Vec::new, |s| {
                let vertices = s.poly().vertices().into_iter();
                vertices
                    .flat_map(|(p, area)| [p.x, p.y, f64::from(area)])
                    .collect()
            }),
            ("terms", [_, x0, y0, x1, y1]) => shape(0).map_or_else(Vec::new, |s| {
                let (poly, min, max) = (s.poly(), Vec2::new(*x0, *y0), Vec2::new(*x1, *y1));
                let row = |(term, number): (usize, &f64)| {
                    let region = poly.region(term, min, max);
                    let sum = region.iter().fold(Vec2::ZERO, |sum, (p, _)| sum + *p);
                    let middle = sum * (1.0 / region.len() as f64);
                    let (i, j) = EXPONENTS[term];
                    [f64::from(i), f64::from(j), *number, middle.x, middle.y]
                };
                poly.numbers().iter().enumerate().flat_map(row).collect()
            }),
            ("meetings", _) => {
                let both = shape(0).zip(shape(1));
                both.map_or_else(Vec::new, |(a, b)| {
                    let all = a.poly().meetings(&b.poly()).into_iter();
                    all.filter(|(p, _)| a.holds(*p) && b.holds(*p))
                        .flat_map(|(p, times)| [p.x, p.y, f64::from(times)])
                        .collect()
                })
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
