//! Where the name of a curve stands on a drawing. The marks at the middle of a line are in `marks`.
//!
//! The name of a segment stands beside its middle, on the outer side of the polygon it is a side of; that of an arc beside its
//! middle too; that of a circle at its upper right; and that of a line, a ray or a graph where it is about to leave the
//! picture. Everything is worked out from the curves as they are drawn, so the canvas and every export agree in every
//! geometry and model. Distances from a curve are pixels, and do not change with the zoom.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::export::{arc_run, clip_parameters, function_runs, runs_within};
use crate::geometry::{GeometryFamily, GeometryModel};
use crate::solid::SpaceName;
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, StraightGeometry, Style,
    Vec2, ViewMap, PARAMETER_TOLERANCE,
};

/// How far the letters of a name stay from their curve, in pixels: farther than its marks reach.
const GAP: f64 = 9.0;
/// How far before the end of a curve its name stands, when the end is in the picture.
const BACK: f64 = 24.0;
/// The least distance of a name from the edge of the picture.
const EDGE: f64 = 4.0;
/// The curve of an equation is followed on this many cells each way: only one place on it is looked for.
const CELLS: (usize, usize) = (48, 48);

/// Where something stands on a curve: the place, and the direction of the curve there in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: Vec2,
    pub along: f64,
}

/// The place of a name: its middle, the direction of the curve beside it, and the side of the curve it is on, 1 for the
/// left and -1 for the right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NamePlace {
    pub at: Vec2,
    pub along: f64,
    pub side: f64,
}

pub(crate) type Run = Vec<Vec2>;

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// A curve that reached the page as `[x0, y0, x1, y1, ...]`, broken where a point is not a number.
fn split(flat: &[f64]) -> Vec<Run> {
    let points: Vec<Vec2> = flat
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Vec2::new(p[0], p[1]))
        .collect();
    points
        .split(|p| !p.is_finite())
        .filter(|run| run.len() > 1)
        .map(<[Vec2]>::to_vec)
        .collect()
}

/// The parts of a run within a rectangle, each with whether it ends because it leaves the rectangle.
fn within(run: &Run, (lo, hi): (Vec2, Vec2)) -> Vec<(Run, bool)> {
    let mut parts: Vec<(Run, bool)> = Vec::new();
    let mut open = false;
    for pair in run.windows(2) {
        let way = pair[1] - pair[0];
        let Some((from, to)) = clip_parameters(pair[0], way, 0.0, 1.0, lo, hi) else {
            open = false;
            continue;
        };
        if !open || from > 0.0 {
            parts.push((vec![pair[0] + way * from], false));
        }
        let part = parts.last_mut().expect("a part was opened");
        part.0.push(pair[0] + way * to);
        open = to >= 1.0;
        part.1 = !open;
    }
    parts.retain(|(run, _)| length(run) > 0.0);
    parts
}

fn length(run: &Run) -> f64 {
    run.windows(2).map(|p| p[0].distance(p[1])).sum()
}

/// The place that far along a run.
pub(crate) fn along(run: &Run, mut way: f64) -> Option<Place> {
    let mut last = None;
    for pair in run.windows(2) {
        let (step, size) = (pair[1] - pair[0], pair[0].distance(pair[1]));
        if size <= 0.0 {
            continue;
        }
        let place = |t: f64| Place {
            at: pair[0] + step * t,
            along: step.y.atan2(step.x),
        };
        if way <= size {
            return Some(place(way / size));
        }
        way -= size;
        last = Some(place(1.0));
    }
    last
}

/// The longest part, and its length.
pub(crate) fn longest(parts: &[(Run, bool)]) -> Option<(Run, f64)> {
    parts
        .iter()
        .map(|(run, _)| (run, length(run)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(run, whole)| (run.clone(), whole))
}

/// The place of a run farthest to the upper right.
fn upper_right(parts: &[(Run, bool)]) -> Option<Place> {
    let height = |p: Vec2| p.x + p.y;
    let (run, i) = parts
        .iter()
        .flat_map(|(run, _)| (0..run.len()).map(move |i| (run, i)))
        .max_by(|(a, i), (b, j)| height(a[*i]).total_cmp(&height(b[*j])))?;
    let (before, after) = (run[i.saturating_sub(1)], run[(i + 1).min(run.len() - 1)]);
    let way = after - before;
    Some(Place {
        at: run[i],
        along: way.y.atan2(way.x),
    })
}

/// The circles and conics of a finite plane are drawn as points: the name of one stands beside that at the upper right, as
/// beside a small square round it.
fn dot_at_upper_right(c: &Construction, id: ObjectId) -> Option<Run> {
    let (_, dots) = c.finite_dots().into_iter().find(|(of, _)| *of == id)?;
    let dots = dots
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Vec2::new(p[0], p[1]));
    let dot = dots.max_by(|a, b| (a.x + a.y).total_cmp(&(b.x + b.y)))?;
    let corners = [
        (1.0, 1.0),
        (-1.0, 1.0),
        (-1.0, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
    ];
    Some(corners.map(|(x, y)| dot + Vec2::new(x, y) * 0.1).to_vec())
}

impl ObjectKind {
    /// Whether the name of the object can be shown on the figure beside its curve.
    pub fn is_named_curve(&self) -> bool {
        self.is_curve()
            || self.is_arc()
            || matches!(
                self,
                Self::Function { .. }
                    | Self::Implicit { .. }
                    | Self::Parametric { .. }
                    | Self::Locus { .. }
                    | Self::Envelope { .. }
            )
    }
}

/// The curves of a drawing, by which places are found.
pub struct Drawn<'a> {
    construction: &'a Construction,
    /// The part of the plane in the picture, and how many pixels of the picture a unit is.
    frame: (Vec2, Vec2),
    pixels_per_unit: f64,
    /// The curves of a geometry whose lines are not straight, as they were made for the picture.
    curves: HashMap<ObjectId, &'a [f64]>,
    positions: HashMap<ObjectId, Vec2>,
    straights: OnceCell<BTreeMap<ObjectId, StraightGeometry>>,
    circles: OnceCell<BTreeMap<ObjectId, (Vec2, f64)>>,
    arcs: OnceCell<BTreeMap<ObjectId, (Vec2, f64, f64, f64)>>,
    conics: OnceCell<BTreeMap<ObjectId, Run>>,
}

impl<'a> Drawn<'a> {
    pub fn new(
        construction: &'a Construction,
        map: ViewMap,
        frame: (Vec2, Vec2),
        pixels_per_unit: f64,
        curves: &'a [(ObjectId, Vec<f64>)],
    ) -> Self {
        Self {
            construction,
            frame,
            pixels_per_unit,
            curves: curves.iter().map(|(id, run)| (*id, &run[..])).collect(),
            positions: construction.view_positions(map),
            straights: OnceCell::new(),
            circles: OnceCell::new(),
            arcs: OnceCell::new(),
            conics: OnceCell::new(),
        }
    }

    /// A curve as it is drawn, in pieces.
    fn runs(&self, id: ObjectId) -> Vec<Run> {
        let (lo, hi) = self.frame;
        if let Some(flat) = self.curves.get(&id) {
            return split(flat);
        }
        let c = self.construction;
        let Some(object) = c.get(id) else {
            return Vec::new();
        };
        if c.is_finite_plane() {
            return dot_at_upper_right(c, id).into_iter().collect();
        }
        if let Some(g) = self
            .straights
            .get_or_init(|| c.straight_geometries())
            .get(&id)
        {
            // A segment keeps its whole length; what has no end goes to the edge of the picture.
            let ends = if g.min.is_finite() && g.max.is_finite() {
                Some((g.min, g.max))
            } else {
                clip_parameters(g.origin, g.direction, g.min, g.max, lo, hi)
            };
            return ends.map_or_else(Vec::new, |(from, to)| {
                vec![vec![
                    g.origin + g.direction * from,
                    g.origin + g.direction * to,
                ]]
            });
        }
        if let Some(run) = self.conics.get_or_init(|| c.conic_geometries()).get(&id) {
            return runs_within(run, lo, hi);
        }
        if let Some((center, radius)) = self.circles.get_or_init(|| c.circle_geometries()).get(&id)
        {
            return vec![arc_run(
                (*center, *radius, 0.0, std::f64::consts::TAU),
                false,
            )];
        }
        if let Some(arc) = self.arcs.get_or_init(|| c.arc_geometries()).get(&id) {
            return vec![arc_run(*arc, false)];
        }
        match object.kind {
            ObjectKind::Function { .. } => function_runs(c, id, lo, hi).unwrap_or_default(),
            ObjectKind::Implicit { .. } => {
                c.implicit_runs(id, self.frame, CELLS).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// What is seen of a curve, in pieces, each with whether it ends because it leaves the picture.
    pub(crate) fn seen_runs(&self, id: ObjectId) -> Vec<(Run, bool)> {
        seen(&self.runs(id), self.frame)
    }

    pub(crate) fn style(&self, id: ObjectId) -> Option<&Style> {
        self.construction.get(id)?.style.as_ref()
    }

    pub(crate) fn pixels_per_unit(&self) -> f64 {
        self.pixels_per_unit
    }

    /// Where the name of a curve stands; `None` where the curve is not seen. Half its width and height are `half` pixels, and
    /// `moved` is how far it was moved, along the curve and away from it.
    pub fn name(&self, id: ObjectId, half: Vec2, moved: [f64; 2]) -> Option<NamePlace> {
        let kind = &self.construction.get(id)?.kind;
        let runs = self.runs(id);
        let inside = if let ObjectKind::Segment { start, end } = *kind {
            self.inner_corner(start, end).map(|(_, at)| at)
        } else {
            // The outer side of an arc is the one its ends are not on.
            runs.first()
                .filter(|_| kind.is_arc())
                .map(|run| (run[0] + run[run.len() - 1]) * 0.5)
        };
        let thick = self.style(id).map_or(0.0, Style::thick);
        let name = Name {
            half,
            moved: [moved[0], moved[1] + thick],
            middle: kind.is_arc() || matches!(kind, ObjectKind::Segment { .. }),
            inside,
        };
        name.beside(&runs, self.frame, self.pixels_per_unit)
    }

    /// A corner on the inner side of the segment from `start` to `end`: of a polygon it is a side of, or of the triangle that
    /// two other segments make with it.
    fn inner_corner(&self, start: ObjectId, end: ObjectId) -> Option<(ObjectId, Vec2)> {
        let shown = || self.construction.objects.iter().filter(|o| !o.hidden);
        let seen = |ids: &[ObjectId]| -> Option<Vec<Vec2>> {
            let glue = self.construction.glue();
            let mut corners: Vec<Vec2> = Vec::with_capacity(ids.len());
            for id in ids {
                let p = *self.positions.get(id)?;
                corners.push(match (glue, corners.last()) {
                    (Some(glue), Some(before)) => glue.lift(p, *before),
                    _ => p,
                });
            }
            Some(corners)
        };
        let of_polygon = shown().find_map(|o| {
            let ObjectKind::Polygon { vertices } = &o.kind else {
                return None;
            };
            let ids = from_side(vertices, start, end)?;
            let corners = seen(&ids)?;
            let area: f64 = (0..corners.len())
                .map(|i| cross(corners[i], corners[(i + 1) % corners.len()]))
                .sum();
            let depth = |p: &Vec2| area.signum() * cross(corners[1] - corners[0], *p - corners[0]);
            ids.into_iter()
                .zip(corners.iter().copied())
                .max_by(|(_, p), (_, q)| depth(p).total_cmp(&depth(q)))
        });
        of_polygon.or_else(|| {
            let ends = shown().filter_map(|o| match o.kind {
                ObjectKind::Segment { start, end } => Some((start, end)),
                _ => None,
            });
            let third = third_corner(ends, start, end)?;
            Some((third, seen(&[start, end, third])?[2]))
        })
    }
}

/// The corners of a polygon from the first end of one of its sides, the other end next; `None` if that is no side of it.
pub(crate) fn from_side<Id: Copy + PartialEq>(vertices: &[Id], a: Id, b: Id) -> Option<Vec<Id>> {
    let n = vertices.len();
    let i = (0..n).find(|i| {
        let side = (vertices[*i], vertices[(i + 1) % n]);
        side == (a, b) || side == (b, a)
    })?;
    Some((0..n).map(|k| vertices[(i + k) % n]).collect())
}

/// The corner that other segments, given by their ends, make a triangle with the segment from `a` to `b`.
pub(crate) fn third_corner<Id: Copy + Ord>(
    segments: impl Iterator<Item = (Id, Id)> + Clone,
    a: Id,
    b: Id,
) -> Option<Id> {
    let reached = |from: Id| -> BTreeSet<Id> {
        segments
            .clone()
            .filter_map(|(p, q)| match from {
                _ if p == from => Some(q),
                _ if q == from => Some(p),
                _ => None,
            })
            .collect()
    };
    reached(a).intersection(&reached(b)).next().copied()
}

fn seen(runs: &[Run], frame: (Vec2, Vec2)) -> Vec<(Run, bool)> {
    runs.iter().flat_map(|run| within(run, frame)).collect()
}

/// A name to be placed beside a curve: half its width and height and how far it was moved, along the curve and away from it,
/// in pixels.
#[derive(Debug, Clone, Copy)]
pub struct Name {
    pub half: Vec2,
    pub moved: [f64; 2],
    /// Beside the middle of the curve, and not where the curve leaves the picture.
    pub middle: bool,
    /// The name stands on the other side of the curve than this point, or else on the left.
    pub inside: Option<Vec2>,
}

impl Name {
    /// The place of the name beside a curve, given as polylines, in a picture of the rectangle `frame`.
    pub fn beside(
        &self,
        runs: &[Run],
        frame: (Vec2, Vec2),
        pixels_per_unit: f64,
    ) -> Option<NamePlace> {
        let inset = |by: Vec2| {
            let border = (by + Vec2::new(EDGE, EDGE)) * (1.0 / pixels_per_unit);
            (frame.0 + border, frame.1 - border)
        };
        let half = self.half;
        let inner = inset(half * 2.0 + Vec2::new(GAP, GAP));
        // Shortly before a curve leaves the picture, or ends in it.
        let end = |parts: &[(Run, bool)]| {
            let (run, leaves) = parts.last()?;
            let whole = length(run);
            let back = (BACK / pixels_per_unit).min(whole * 0.3);
            along(run, if *leaves { whole } else { whole - back })
        };
        let closed =
            |run: &Run| run[0].distance(run[run.len() - 1]) <= length(run) * PARAMETER_TOLERANCE;
        let mut inside = self.inside;
        let place = if self.middle {
            let (run, whole) = longest(&seen(runs, frame))?;
            along(&run, whole / 2.0)?
        } else if runs.len() == 1 && closed(&runs[0]) {
            let sum = runs[0].iter().fold(Vec2::new(0.0, 0.0), |sum, p| sum + *p);
            inside = Some(sum * (1.0 / runs[0].len() as f64));
            upper_right(&seen(runs, inner)).or_else(|| upper_right(&seen(runs, frame)))?
        } else {
            end(&seen(runs, inner)).or_else(|| {
                // Only near the edge: on the side that the middle of the picture is on.
                let place = end(&seen(runs, frame))?;
                inside = Some(place.at * 2.0 - (frame.0 + frame.1) * 0.5);
                Some(place)
            })?
        };
        let way = Vec2::new(place.along.cos(), place.along.sin());
        let side = match inside {
            Some(p) if cross(way, p - place.at) > 0.0 => -1.0,
            _ => 1.0,
        };
        let out = Vec2::new(-way.y, way.x) * side;
        let [forth, away] = self.moved;
        let off = GAP + out.x.abs() * half.x + out.y.abs() * half.y + away;
        let at = place.at + (out * off + way * forth) * (1.0 / pixels_per_unit);
        let (lo, hi) = inset(half);
        Some(NamePlace {
            at: Vec2::new(at.x.min(hi.x).max(lo.x), at.y.min(hi.y).max(lo.y)),
            along: place.along,
            side,
        })
    }
}

impl Construction {
    /// Whether straight lines are drawn straight and the page works from their ends, and not from polylines.
    pub fn is_drawn_straight(&self) -> bool {
        match self.geometry.family {
            GeometryFamily::Euclidean | GeometryFamily::Minkowski => true,
            GeometryFamily::Projective => self.geometry.model != GeometryModel::ProjectiveDisk,
            _ => false,
        }
    }

    /// The names of the curves of the plane that are shown, for the 3D view.
    pub(crate) fn shown_names(&self) -> Vec<SpaceName> {
        let shown = |o: &&GeometryObject| {
            !o.hidden && o.kind.is_named_curve() && o.style.as_ref().is_some_and(|s| s.name_shown)
        };
        if !self.objects.iter().any(|o| shown(&o)) {
            return Vec::new();
        }
        let frame = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 0.0));
        let drawn = Drawn::new(self, self.view_map(), frame, 1.0, &[]);
        let named = |o: &GeometryObject| {
            let ends = match o.kind {
                ObjectKind::Segment { start, end } => Some((start, end)),
                _ => None,
            };
            Some(SpaceName {
                id: o.id.0,
                plane: true,
                name: o.label.clone()?,
                moved: o.style.as_ref()?.name_offset.unwrap_or_default(),
                middle: ends.is_some() || o.kind.is_arc(),
                inside: ends
                    .and_then(|(a, b)| drawn.inner_corner(a, b))
                    .map(|(corner, _)| corner.0),
            })
        };
        self.objects
            .iter()
            .filter(shown)
            .filter_map(named)
            .collect()
    }

    /// Shows or hides the name of a curve on the figure; one without a name gets the next free letter.
    pub fn show_name(&mut self, id: ObjectId, shown: bool) -> Result<(), GeometryError> {
        let letter = self.free_letter();
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == id && o.kind.is_named_curve())
            .ok_or(GeometryError::UnknownObject(id))?;
        let mut style = object.style.take().unwrap_or_default();
        style.name_shown = shown;
        object.style = (!style.is_default()).then_some(style);
        if shown && object.label.is_none() {
            object.label = Some(letter);
        }
        Ok(())
    }

    /// The first small letter that names nothing yet.
    pub(crate) fn free_letter(&self) -> String {
        let taken: BTreeSet<&str> = self
            .objects
            .iter()
            .filter_map(|o| o.label.as_deref())
            .chain(self.solids.iter().filter_map(|s| s.label.as_deref()))
            .chain(self.parameters.iter().map(|p| p.name.as_str()))
            .collect();
        (0..)
            .flat_map(|round| {
                // `e` is a number and `x` and `y` are coordinates in a formula, and `f`, `g` and `h` are functions.
                "abcdlmnpqrstuvw".chars().map(move |letter| match round {
                    0 => letter.to_string(),
                    _ => format!("{letter}{round}"),
                })
            })
            .find(|name| !taken.contains(name.as_str()))
            .expect("there is always another number")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::GeometryConfig;
    use crate::Style;

    const HALF: Vec2 = Vec2 { x: 6.0, y: 8.0 };
    const SCALE: f64 = 50.0;
    const FRAME: (Vec2, Vec2) = (Vec2 { x: -8.0, y: -5.0 }, Vec2 { x: 8.0, y: 5.0 });

    fn place(c: &Construction, id: ObjectId) -> Option<NamePlace> {
        let curves = c.view_curves(c.view_map(), SCALE, 0.25);
        let style = c.get(id)?.style.clone().unwrap_or_default();
        let moved = style.name_offset.unwrap_or_default();
        Drawn::new(c, c.view_map(), FRAME, SCALE, &curves).name(id, HALF, moved)
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    /// How many pixels the letters of a name keep from the straight line from `a` to `b`.
    fn clear(name: &NamePlace, a: Vec2, b: Vec2) -> f64 {
        let way = (b - a) * (1.0 / a.distance(b));
        let off = cross(way, name.at - a).abs() * SCALE;
        off - way.y.abs() * HALF.x - way.x.abs() * HALF.y
    }

    #[test]
    fn the_names_of_sides_stay_outside_a_triangle_that_is_turned_over() {
        for of_segments in [false, true] {
            let mut c = Construction::new();
            let corners = [(-2.0, -1.0), (2.0, -1.0), (0.5, 2.0)].map(|(x, y)| point(&mut c, x, y));
            if !of_segments {
                c.add_polygon(&corners).unwrap();
            }
            // Drawn in no particular direction.
            let sides = [(1, 2), (0, 2), (0, 1)]
                .map(|(i, j)| (c.add_segment(corners[i], corners[j]).unwrap(), i, j));
            for step in 0..48 {
                let turn = f64::from(step) * std::f64::consts::TAU / 48.0;
                // The corner goes round and through the opposite side.
                let at = Vec2::new(0.4 + 3.0 * turn.cos(), -0.7 + 3.0 * turn.sin());
                c.move_point(corners[step as usize / 16], at).unwrap();
                let p = corners.map(|id| c.point_position(id).unwrap());
                for (side, i, j) in sides {
                    let name = place(&c, side).unwrap();
                    let third = p[3 - i - j];
                    let across = |q: Vec2| cross(p[j] - p[i], q - p[i]);
                    assert!(
                        across(name.at) * across(third) < 0.0,
                        "{of_segments} {step} {name:?}"
                    );
                    assert!((clear(&name, p[i], p[j]) - GAP).abs() < 1e-6);
                    assert!(((name.at - (p[i] + p[j]) * 0.5).length() * SCALE) < 30.0);
                }
            }
        }
    }

    #[test]
    fn a_moved_name_keeps_its_side_and_distance_as_the_segment_turns() {
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 3.0, 0.0));
        let s = c.add_segment(a, b).unwrap();
        let style = Style {
            name_shown: true,
            name_offset: Some([20.0, 10.0]),
            ..Style::default()
        };
        c.set_style(s, Some(style)).unwrap();
        for step in 0..=36 {
            let turn = f64::from(step) * std::f64::consts::TAU / 36.0;
            let way = Vec2::new(turn.cos(), turn.sin());
            c.move_point(b, way * 3.0).unwrap();
            let name = place(&c, s).unwrap();
            let from = (name.at - way * 1.5) * SCALE;
            assert!((from.x * way.x + from.y * way.y - 20.0).abs() < 1e-6);
            assert!(cross(way, from) > 0.0 && name.side == 1.0);
            assert!((clear(&name, Vec2::new(0.0, 0.0), way) - GAP - 10.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_name_of_a_line_is_in_the_picture_beside_the_line_and_never_jumps() {
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, 1.0, 0.5), point(&mut c, 2.0, 0.5));
        let line = c.add_line(a, b).unwrap();
        let ray = c.add_ray(a, b).unwrap();
        let mut before: Option<Vec2> = None;
        for step in 0..=720 {
            let turn = f64::from(step) * std::f64::consts::TAU / 720.0;
            let way = Vec2::new(turn.cos(), turn.sin());
            c.move_point(b, Vec2::new(1.0, 0.5) + way).unwrap();
            let name = place(&c, line).unwrap();
            assert!(name.at.distance(place(&c, ray).unwrap().at) < 1e-9);
            assert!(
                name.at.x.abs() + HALF.x / SCALE <= 8.0 && name.at.y.abs() + HALF.y / SCALE <= 5.0
            );
            assert!(
                (clear(&name, Vec2::new(1.0, 0.5), Vec2::new(1.0, 0.5) + way) - GAP).abs() < 1e-6
            );
            if let Some(before) = before {
                assert!(
                    before.distance(name.at) < 0.4,
                    "{turn}: {before:?} {:?}",
                    name.at
                );
            }
            before = Some(name.at);
        }
        // A line that is not in the picture has no name there.
        c.move_point(a, Vec2::new(100.0, 0.0)).unwrap();
        c.move_point(b, Vec2::new(100.0, 1.0)).unwrap();
        assert_eq!(place(&c, line), None);
    }

    #[test]
    fn graphs_circles_and_arcs_have_their_names_beside_them() {
        let mut c = Construction::new();
        let f = c.add_function("x^2 - 3").unwrap();
        let name = place(&c, f).unwrap();
        let near = (0..4000)
            .map(|i| f64::from(i) * 0.002 - 4.0)
            .map(|x| Vec2::new(x, x * x - 3.0).distance(name.at) * SCALE)
            .fold(f64::INFINITY, f64::min);
        assert!(
            (HALF.x..40.0).contains(&near) && name.at.x > 2.0 && name.at.y < 5.0,
            "{near} {name:?}"
        );
        let (o, p) = (point(&mut c, 0.0, 0.0), point(&mut c, 2.0, 0.0));
        let circle = c.add_circle(o, p).unwrap();
        let name = place(&c, circle).unwrap();
        assert!(
            name.at.x > 1.4 && name.at.y > 1.4 && name.at.length() < 2.6,
            "{name:?}"
        );
        let q = point(&mut c, 0.0, 2.0);
        let arc = c.add_arc(o, p, q).unwrap();
        let name = place(&c, arc).unwrap();
        assert!(
            name.at.length() > 2.1 && (name.at.x - name.at.y).abs() < 0.05,
            "{name:?}"
        );
        let e = c.add_formula("x^2 + 4y^2 = 4").unwrap();
        assert!(place(&c, e).is_some());
        // Only the lowest part of a graph is in the picture, close to its edge.
        let g = c.add_function("x^2 + 4.8").unwrap();
        let name = place(&c, g).unwrap();
        assert!(name.at.y < 4.8 && name.at.x.abs() < 1.0, "{name:?}");
    }

    #[test]
    fn names_are_beside_the_curves_of_every_geometry() {
        use GeometryFamily as F;
        for family in [
            F::Hyperbolic,
            F::Spherical,
            F::Elliptic,
            F::Torus,
            F::KleinBottle,
            F::Riemannian,
            F::Inversive,
            F::Minkowski,
            F::CayleyKlein,
        ] {
            let mut c = Construction::new();
            c.geometry = GeometryConfig::new(family);
            let p = [(-0.3, -0.1), (0.35, -0.12), (0.1, 0.4)].map(|(x, y)| point(&mut c, x, y));
            let line = c.add_line(p[0], p[1]).unwrap();
            assert!(place(&c, line).is_some(), "{family:?}");
            if family == F::Inversive {
                continue;
            }
            let triangle = c.add_polygon(&p).unwrap();
            for (i, j) in [(0, 1), (2, 1), (0, 2)] {
                let side = c.add_segment(p[i], p[j]).unwrap();
                let name = place(&c, side).unwrap();
                let run = c.view_curves(c.view_map(), SCALE, 0.25);
                let outline: Vec<Vec2> = match run.iter().find(|(id, _)| *id == triangle) {
                    Some((_, flat)) => split(flat).concat(),
                    None => p.iter().map(|id| c.point_position(*id).unwrap()).collect(),
                };
                let n = outline.len();
                let inside = (0..n).filter(|k| {
                    let (a, b) = (outline[*k], outline[(k + 1) % n]);
                    (a.y > name.at.y) != (b.y > name.at.y)
                        && name.at.x < a.x + (b.x - a.x) * (name.at.y - a.y) / (b.y - a.y)
                });
                assert_eq!(inside.count() % 2, 0, "{family:?} {i}{j}: {name:?}");
            }
        }
    }

    #[test]
    fn a_curve_shown_without_a_name_gets_a_free_letter_and_exports_write_it() {
        use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, 0.0, 0.0), point(&mut c, 3.0, 0.0));
        let [s, t] = [c.add_segment(a, b).unwrap(), c.add_line(a, b).unwrap()];
        c.set_label(a, Some("b".into())).unwrap();
        c.set_label(b, Some("Q".into())).unwrap();
        assert!(!c.to_json().unwrap().contains("name_shown"));
        c.show_name(s, true).unwrap();
        c.show_name(t, true).unwrap();
        assert_eq!(c.get(s).unwrap().label.as_deref(), Some("a"));
        assert_eq!(c.get(t).unwrap().label.as_deref(), Some("c"));
        let mut options = ExportOptions::default();
        assert!(to_svg(&c, &options).unwrap().contains(">a</text>"));
        assert!(to_tikz(&c, &options).unwrap().contains("{a};"));
        assert!(String::from_utf8_lossy(&to_pdf(&c, &options).unwrap()).contains("(a)"));
        options.labels = false;
        assert!(!to_svg(&c, &options).unwrap().contains(">a</text>"));
        c.show_name(s, false).unwrap();
        // The letter stays its name, and nothing else is kept of it.
        assert_eq!(c.get(s).unwrap().style, None);
        assert_eq!(c.show_name(a, true), Err(GeometryError::UnknownObject(a)));
    }
}
