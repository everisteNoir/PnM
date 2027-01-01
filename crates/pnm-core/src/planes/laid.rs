//! The figure of a plane laid on a surface in space.

use super::Plane;
use crate::elliptic::{PEN_DOWN, PEN_UP, RING};
use crate::marks::angle_mark;
use crate::measure::{Quantity, DIMENSION_OFFSET_PX};
use crate::quotient::fill;
use crate::space::{Item, ItemKind, Vec3};
use crate::surfaces::{ANGLE_ARC, ANGLE_WORDS, DIMENSION_OFFSET};
use crate::{Construction, GeometryObject, ObjectKind, Vec2};
use std::collections::HashMap;

/// The colour of the lines that show a surface, and how strong they are.
const GROUND: &str = "#8aa0b8";
const FAINT: f64 = 0.22;

/// A surface that the places of a plane lie on.
pub(super) struct Raised<'a> {
    /// How many units of the plane one of space has, where the two are alike.
    pub unit: f64,
    /// The longest step that is taken straight, in units of the plane.
    pub step: f64,
    /// Where a place lies, and which part of the surface it was found on: a line is not drawn from one part to another.
    pub place: &'a dyn Fn(Vec2) -> Option<(Vec3, bool)>,
}

/// The runs of a drawn curve, without the stretches that only close a region.
fn strokes(curve: &[f64]) -> Vec<Vec<Vec2>> {
    let mut out: Vec<Vec<Vec2>> = vec![Vec::new()];
    let (mut last, mut up) = (None, false);
    for p in curve.chunks(2) {
        if !p[0].is_nan() {
            let at = Vec2::new(p[0], p[1]);
            last = Some(at);
            if let (false, Some(run)) = (up, out.last_mut()) {
                run.push(at);
            }
            continue;
        }
        up = p[1] == PEN_UP;
        out.push(Vec::new());
        if let (true, Some(run)) = (p[1] == PEN_DOWN, out.last_mut()) {
            run.extend(last);
        }
    }
    out.retain(|run| run.len() > 1);
    out
}

/// The rings of a drawn region.
fn rings(curve: &[f64]) -> Vec<Vec<Vec2>> {
    let mut out: Vec<Vec<Vec2>> = vec![Vec::new()];
    for p in curve.chunks(2) {
        if !p[0].is_nan() {
            if let Some(ring) = out.last_mut() {
                ring.push(Vec2::new(p[0], p[1]));
            }
        } else if p[1] == RING {
            out.push(Vec::new());
        }
    }
    out.retain(|ring| ring.len() > 2);
    out
}

/// How far apart in space two places of a line may be.
const SMOOTH: f64 = 0.08;

/// Where a place lies and on which part of the surface, if it is on it.
type Placed = Option<(Vec3, bool)>;

impl Raised<'_> {
    /// The places between `a` and `b`, as many as the line needs to look smooth where the surface is stretched.
    fn between(&self, a: Vec2, b: Vec2, ends: [Placed; 2], deep: u32, out: &mut Vec<Placed>) {
        let far = match ends {
            [Some((p, one)), Some((q, other))] => one != other || q.sub(p).length() > SMOOTH,
            _ => false,
        };
        if deep > 0 && far {
            let middle = (a + b) * 0.5;
            let at = (self.place)(middle);
            self.between(a, middle, [ends[0], at], deep - 1, out);
            out.push(at);
            self.between(middle, b, [at, ends[1]], deep - 1, out);
        }
    }

    pub fn lay(&self, run: &[Vec2]) -> Vec<Vec<Vec3>> {
        let mut places: Vec<Placed> = Vec::new();
        for pair in run.windows(2) {
            let d = pair[1] - pair[0];
            let steps = (d.length() / self.step).ceil().clamp(1.0, 1000.0) as usize;
            let (mut a, mut start) = (pair[0], (self.place)(pair[0]));
            for i in 1..=steps {
                let b = pair[0] + d * (i as f64 / steps as f64);
                let end = (self.place)(b);
                places.push(start);
                self.between(a, b, [start, end], 5, &mut places);
                (a, start) = (b, end);
            }
        }
        places.extend(run.last().map(|p| (self.place)(*p)));
        let mut out: Vec<Vec<Vec3>> = Vec::new();
        let mut part = None;
        for place in places {
            if let Some((at, on)) = place {
                if part != Some(on) {
                    out.push(Vec::new());
                }
                out.last_mut().into_iter().for_each(|run| run.push(at));
            }
            part = place.map(|(_, on)| on);
        }
        out.retain(|run| run.len() > 1);
        out
    }

    /// Lines that show the surface itself.
    pub fn ground(&self, runs: &[Vec<Vec2>]) -> Item {
        let runs = runs.iter().flat_map(|run| self.lay(run)).collect();
        let mut item = Item::polyline(None, runs);
        item.opacity = FAINT;
        item.color = Some(GROUND.into());
        item
    }

    /// Everything of a construction that can be seen.
    pub fn items(&self, plane: &dyn Plane, c: &Construction) -> Vec<Item> {
        let mut out = Vec::new();
        // In a picture where a unit of space has 100 pixels.
        let pixels = 100.0 / self.unit;
        let curves: HashMap<_, _> = plane.curves(c, pixels, 0.25).into_iter().collect();
        let positions = plane.positions(c);
        let line = |object: &GeometryObject, runs: &[Vec<Vec2>], opacity: f64| {
            let laid = runs.iter().flat_map(|run| self.lay(run)).collect();
            let mut item = Item::polyline(None, laid);
            let style = object.style.as_ref();
            item.id = Some(object.id.0);
            item.color = style.and_then(|s| s.color.clone());
            item.opacity = style.and_then(|s| s.opacity).unwrap_or(1.0) * opacity;
            item
        };
        let words = |object: &GeometryObject, words: String, at: Vec2| {
            Some(Item {
                id: Some(object.id.0),
                label: Some(words),
                hidden: false,
                color: object.style.as_ref().and_then(|s| s.color.clone()),
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label {
                    position: (self.place)(at)?.0,
                },
            })
        };
        let seen = || c.objects.iter().filter(|o| !o.hidden);
        for object in seen() {
            let Some(curve) = curves.get(&object.id) else {
                continue;
            };
            out.push(line(object, &strokes(curve), 1.0));
            if matches!(object.kind, ObjectKind::Polygon { .. }) {
                let rings = rings(curve);
                let faces = rings.iter().flat_map(|ring| self.paved(ring)).collect();
                let mut inside = Item::polyline(Some("fill".into()), faces);
                inside.id = Some(object.id.0);
                inside.color = object.style.as_ref().and_then(|s| s.color.clone());
                inside.opacity = 0.16;
                out.push(inside);
            }
        }
        for (id, vertex, first, sweep, size) in plane.angles(c) {
            let Some(object) = c.get(id).filter(|o| !o.hidden) else {
                continue;
            };
            let radius = ANGLE_ARC * self.unit;
            let at = |part: f64, radius: f64| {
                let (sin, cos) = (first + sweep * part).sin_cos();
                vertex + Vec2::new(cos, sin) * radius
            };
            let mark = angle_mark(object.style.as_ref(), sweep, c.is_right_angle(size));
            let run = |run: &Vec<(f64, f64)>| {
                let places = run.iter().map(|(part, away)| at(*part, radius * away));
                places.collect()
            };
            let runs: Vec<Vec<Vec2>> = mark.runs.iter().map(run).collect();
            out.push(line(object, &runs, 0.85));
            if !object.style.as_ref().is_some_and(|s| s.size_hidden) {
                let away = radius * (ANGLE_WORDS + mark.outward);
                out.extend(words(
                    object,
                    format!("{:.1}°", size.to_degrees()),
                    at(0.5, away),
                ));
            }
        }
        for m in plane.measurements(c, DIMENSION_OFFSET_PX / (DIMENSION_OFFSET * self.unit)) {
            let Some(object) = c.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, .. } = &object.kind else {
                continue;
            };
            if let Some(d) = &m.dimension {
                let runs: Vec<Vec<Vec2>> = std::iter::once(&d.line)
                    .chain(d.feet.iter())
                    .flat_map(|run| run.split(|p| p.x.is_nan()))
                    .map(<[Vec2]>::to_vec)
                    .collect();
                out.push(line(object, &runs, 0.7));
            }
            // No signal arrives, so there is nothing to say.
            if *quantity == Quantity::Redshift && m.value.is_none() {
                continue;
            }
            let text = if plane.is_spacetime() && *quantity != Quantity::Redshift {
                crate::export_marks::interval_text(m.value.unwrap_or(f64::NAN))
            } else {
                let value = m
                    .value
                    .map_or("undefined".into(), crate::sconstruct::measure_number);
                format!("{} = {value}", quantity.symbol())
            };
            out.extend(words(object, text, m.anchor));
        }
        let (texts, live) = (c.text_positions(), c.live_texts());
        for object in seen() {
            if let (ObjectKind::Text { content, .. }, Some(at)) =
                (&object.kind, texts.get(&object.id))
            {
                let shown = live.get(&object.id).map_or(content, |text| &text.shown);
                out.extend(words(object, shown.clone(), *at));
            }
        }
        // The points lie over the rest.
        for object in seen().filter(|o| o.kind.is_point()) {
            let place = positions.get(&object.id).and_then(|at| (self.place)(*at));
            let Some((at, _)) = place else {
                continue;
            };
            let mut point = Item::point(object.drawn_name(), at);
            point.id = Some(object.id.0);
            point.color = object.style.as_ref().and_then(|s| s.color.clone());
            out.push(point);
        }
        out
    }

    /// The inside of a ring as small triangles that lie on the surface.
    fn paved(&self, ring: &[Vec2]) -> Vec<Vec<Vec3>> {
        let sum = ring.iter().fold(Vec2::ZERO, |sum, p| sum + *p);
        let mut rim = ring.to_vec();
        rim.extend(ring.first());
        let faces = fill(sum * (1.0 / ring.len() as f64), &rim);
        let laid = |face: [Vec2; 3]| {
            let places = face.iter().map(|p| Some((self.place)(*p)?.0));
            places.collect::<Option<Vec<Vec3>>>()
        };
        faces.into_iter().filter_map(laid).collect()
    }
}

/// A corner of a triangle: its place in the plane and in space.
pub(super) type Corner = (Vec2, Vec3);

/// The place under a ray, among triangles that make up a surface.
pub(super) fn under(
    faces: impl IntoIterator<Item = [Corner; 3]>,
    origin: Vec3,
    direction: Vec3,
) -> Option<Vec2> {
    let mut best: Option<(f64, Vec2)> = None;
    for [(a, p), (b, q), (c, r)] in faces {
        let (e, f) = (q.sub(p), r.sub(p));
        let h = direction.cross(f);
        let det = e.dot(h);
        let size = e.length() * f.length() * direction.length();
        if det.abs() <= crate::RELATIVE_TOLERANCE * size {
            continue;
        }
        let s = origin.sub(p);
        let k = s.cross(e);
        let (u, v) = (s.dot(h) / det, direction.dot(k) / det);
        let t = f.dot(k) / det;
        let slack = crate::PARAMETER_TOLERANCE;
        let met = u >= -slack && v >= -slack && u + v <= 1.0 + slack && t > 0.0;
        if met && best.is_none_or(|(nearest, _)| t < nearest) {
            best = Some((t, a + (b - a) * u + (c - a) * v));
        }
    }
    best.map(|(_, at)| at)
}
