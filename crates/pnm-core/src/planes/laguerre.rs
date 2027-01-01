//! The plane of Laguerre: circles and lines that go in a direction, and what counts is which of them touch.
//!
//! A circle is its centre and its radius, above 0 where it goes round anticlockwise and below 0 where it goes the other way;
//! a point is a circle of radius 0. A circle and a line touch when they go the same way where they meet, and two circles do
//! when they are as far apart as their radii differ. So a circle is a place in space, as high as its radius: a line is then a
//! plane that rises to its left at 45°, and what touches a line lies in its plane.
//!
//! The figure is worked out with points of radius 0. `grow` is added to every radius, and the lines go as far to their
//! right: that keeps whatever touches, so nothing has to be worked out again.

use super::raised::{dressed, figure as laid, ground};
use super::shared::{angle, cross, dot, heading, left, packed, unit, Kept};
use super::{Built, Drawn, Plane};
use crate::space::{Item, Vec3};
use crate::{
    intersect_curves, Construction, Curve, GeometryError, GeometryObject, ObjectId, ObjectKind,
    Vec2, RELATIVE_TOLERANCE,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_4, PI, TAU};
use std::rc::Rc;

/// How far all radii can grow or shrink.
pub const GROWTH: std::ops::RangeInclusive<f64> = -3.0..=3.0;
/// How far a line is drawn.
const REACH: f64 = 1.0e5;
/// The arrowheads that show a direction, in pixels, and how much of a small circle one may take.
const ARROW: f64 = 9.0;
const ARROW_SHARE: f64 = 0.7;
/// The fewest and the most corners a circle is drawn with.
const CORNERS: std::ops::RangeInclusive<f64> = 24.0..=2000.0;
/// The square that the 3D view shows: how far it reaches, and that by how far the figure does.
const WINDOW: std::ops::RangeInclusive<f64> = 5.0..=40.0;
const ROOM: f64 = 1.25;
/// How strong the planes of the lines, the lines of a cone and the circles of points are, and how many lines a plane and a
/// cone are made of.
const RULED: f64 = 0.28;
const CONE: f64 = 0.35;
const RING: f64 = 0.6;
const LINES: usize = 24;
/// How far up and down the plane of a line is shown at least.
const LEAST_RISE: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Laguerre {
    /// What is added to every radius.
    pub grow: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Cycle {
    at: Vec2,
    radius: f64,
}

/// A whole line: the place of the parameter `t` is `from + t·way`. It goes along `way`, or against it when `turned`. `mark` is
/// the parameter of the place where its arrowhead stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spear {
    from: Vec2,
    way: Vec2,
    turned: bool,
    mark: f64,
}

impl Spear {
    /// The direction it goes in, of length 1.
    fn along(self) -> Vec2 {
        let along = self.way * (1.0 / self.way.length());
        if self.turned {
            along * -1.0
        } else {
            along
        }
    }

    /// The direction to its left, and how far the line is that way.
    fn normal(self) -> (Vec2, f64) {
        let normal = left(self.along());
        (normal, dot(normal, self.from))
    }

    /// The same line once all radii have grown.
    fn grown(self, by: f64) -> Self {
        Self {
            from: self.from - left(self.along()) * by,
            ..self
        }
    }
}

impl Cycle {
    fn grown(self, by: f64) -> Self {
        Self {
            radius: self.radius + by,
            ..self
        }
    }
}

/// The circle that touches three lines. There is always one unless two of them go in the same direction: the three directions
/// are then different places on a circle, which are never on one line.
fn touching(lines: [Spear; 3]) -> Option<Cycle> {
    let [(n, h), (m, g), (k, f)] = lines.map(Spear::normal);
    let (a, b) = (n - m, n - k);
    let whole = cross(a, b);
    if whole.abs() <= RELATIVE_TOLERANCE * a.length() * b.length() {
        return None;
    }
    let (p, q) = (h - g, h - f);
    let at = Vec2::new((p * b.y - q * a.y) / whole, (q * a.x - p * b.x) / whole);
    let radius = dot(n, at) - h;
    (at.is_valid() && radius.is_finite()).then_some(Cycle { at, radius })
}

/// A line that touches two circles: the one that goes from the first to the second (`index` 0) or back (1). There is none where
/// one circle is inside the other, seen with their directions, and only the first where the two touch.
fn tangent(a: Cycle, b: Cycle, index: usize) -> Option<Spear> {
    let apart = b.at - a.at;
    let far = apart.length();
    let ahead = unit(apart)?;
    // The direction to the left of the line has this much of the one from centre to centre.
    let part = (b.radius - a.radius) / far;
    let rest = 1.0 - part * part;
    let touch = rest.abs() <= RELATIVE_TOLERANCE;
    if rest < 0.0 && !touch || touch && index > 0 {
        return None;
    }
    let side = if touch { 0.0 } else { rest.sqrt() };
    let side = if index == 0 { side } else { -side };
    let normal = ahead * part + left(ahead) * side;
    let way = Vec2::new(normal.y, -normal.x);
    let [from, to] = [a, b].map(|c| c.at - normal * c.radius);
    from.is_valid().then_some(Spear {
        from,
        way,
        turned: false,
        mark: dot(to - from, way) / 2.0,
    })
}

#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Vec2>,
    cycles: HashMap<ObjectId, Cycle>,
    spears: HashMap<ObjectId, Spear>,
}

impl Figure {
    /// A circle, or a point as the circle it is.
    fn cycle(&self, id: ObjectId) -> Option<Cycle> {
        let point = self.points.get(&id).map(|at| Cycle {
            at: *at,
            radius: 0.0,
        });
        point.or_else(|| self.cycles.get(&id).copied())
    }

    fn curve(&self, id: ObjectId) -> Option<Curve> {
        let line = self.spears.get(&id).map(|s| Curve::Straight {
            origin: s.from,
            direction: s.way,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        });
        line.or_else(|| {
            let c = self.cycles.get(&id)?;
            Some(Curve::Circle {
                center: c.at,
                radius: c.radius.abs(),
            })
        })
    }

    fn meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let Some((a, b)) = self.curve(first).zip(self.curve(second)) else {
            return Vec::new();
        };
        let met = (0..2).map_while(|i| intersect_curves(a, b, i));
        met.filter(|p| p.is_valid()).collect()
    }

    fn solve(c: &Construction) -> Self {
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        let mut out = Self::default();
        for object in ordered {
            if let Some(at) = out.point(&object.kind) {
                out.points.insert(object.id, at);
            } else if let Some(cycle) = out.round(&object.kind) {
                out.cycles.insert(object.id, cycle);
            } else if let Some(spear) = out.straight(&object.kind) {
                out.spears.insert(object.id, spear);
            }
        }
        out
    }

    fn point(&self, kind: &ObjectKind) -> Option<Vec2> {
        match kind {
            ObjectKind::Point { position } => Some(*position),
            ObjectKind::Center { of } => Some(self.cycles.get(of)?.at),
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => (self.meetings(*first, *second).get(usize::from(*index))).copied(),
            ObjectKind::PointOn {
                curve, parameter, ..
            } => {
                let at = if let Some(spear) = self.spears.get(curve) {
                    spear.from + spear.way * *parameter
                } else {
                    let c = self.cycles.get(curve)?;
                    c.at + heading(*parameter) * c.radius.abs()
                };
                Some(at).filter(|p| p.is_valid())
            }
            _ => None,
        }
    }

    fn round(&self, kind: &ObjectKind) -> Option<Cycle> {
        let about = |center: &ObjectId, through: &ObjectId, way: f64| {
            let at = *self.points.get(center)?;
            let radius = at.distance(*self.points.get(through)?);
            (radius > 0.0).then_some(Cycle {
                at,
                radius: way * radius,
            })
        };
        match kind {
            ObjectKind::Circle { center, through } => about(center, through, 1.0),
            ObjectKind::Built { what, of, .. } => match (what, of.as_slice()) {
                (Built::TurnedCircle, [center, through]) => about(center, through, -1.0),
                (Built::TouchingCircle, [a, b, c]) => {
                    let line = |id| self.spears.get(id).copied();
                    touching([line(a)?, line(b)?, line(c)?])
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn straight(&self, kind: &ObjectKind) -> Option<Spear> {
        let between = |start: &ObjectId, end: &ObjectId, turned: bool| {
            let from = *self.points.get(start)?;
            let way = *self.points.get(end)? - from;
            unit(way).map(|_| Spear {
                from,
                way,
                turned,
                mark: 0.5,
            })
        };
        match kind {
            ObjectKind::Line { start, end } => between(start, end, false),
            ObjectKind::Parallel { through, reference } => Some(Spear {
                from: *self.points.get(through)?,
                mark: 0.5,
                ..*self.spears.get(reference)?
            }),
            ObjectKind::Built { what, of, numbers } => match (what, of.as_slice()) {
                (Built::TurnedLine, [start, end]) => between(start, end, true),
                (Built::CommonTangent, [a, b]) => {
                    let index = numbers.first().map_or(0, |n| *n as usize);
                    tangent(self.cycle(*a)?, self.cycle(*b)?, index)
                }
                _ => None,
            },
            _ => None,
        }
    }
}

thread_local! {
    static KEPT: Kept<(), Figure> = const { Kept::new() };
}

fn figure_of(c: &Construction) -> Rc<Figure> {
    KEPT.with(|kept| kept.figure((), c, || Figure::solve(c)))
}

/// An arrowhead at `tip`, this long.
fn arrow(tip: Vec2, along: Vec2, long: f64) -> Vec<Vec2> {
    let back = |side: f64| tip - along * long + left(along) * (side * long / 2.0);
    vec![back(1.0), tip, back(-1.0)]
}

/// A circle as it is drawn, in the direction it goes: its line, and two arrowheads.
fn ring(c: Cycle, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Vec<Vec2>> {
    let size = c.radius.abs();
    if size == 0.0 {
        return Vec::new();
    }
    let way = c.radius.signum();
    let on = |a: f64| c.at + heading(a) * size;
    let step = 2.0 * (1.0 - tolerance_px / (size * pixels_per_unit).max(tolerance_px)).acos();
    let corners = (TAU / step).ceil().max(*CORNERS.start());
    let corners = corners.min(*CORNERS.end()) as usize;
    let whole = (0..=corners).map(|i| on(way * TAU * i as f64 / corners as f64));
    let long = (ARROW / pixels_per_unit).min(ARROW_SHARE * size);
    let arrows = [FRAC_PI_4, FRAC_PI_4 + PI].map(|a| {
        // Its middle is on the circle.
        let along = left(heading(a)) * way;
        arrow(on(a) + along * (long / 2.0), along, long)
    });
    std::iter::once(whole.collect()).chain(arrows).collect()
}

/// A line as it is drawn, and its arrowhead.
fn stroke(s: Spear, pixels_per_unit: f64) -> Vec<Vec<Vec2>> {
    let along = s.along();
    let middle = s.from + s.way * s.mark;
    let long = ARROW / pixels_per_unit;
    vec![
        vec![middle - along * REACH, middle + along * REACH],
        arrow(middle + along * (long / 2.0), along, long),
    ]
}

/// The square of the ground that the 3D view shows, and how high the plane of a line goes.
struct Room {
    half: f64,
    high: f64,
}

impl Room {
    fn cut(&self, a: Vec2, b: Vec2) -> Option<[Vec2; 2]> {
        let corner = Vec2::new(self.half, self.half);
        let way = b - a;
        let (from, to) = crate::export::clip_parameters(a, way, 0.0, 1.0, corner * -1.0, corner)?;
        Some([a + way * from, a + way * to])
    }
}

impl Laguerre {
    fn room(&self, figure: &Figure) -> Room {
        let (mut far, mut high) = (0.0_f64, LEAST_RISE);
        let points = figure.points.values().map(|at| Cycle {
            at: *at,
            radius: 0.0,
        });
        for c in figure.cycles.values().copied().chain(points) {
            let c = c.grown(self.grow);
            let size = c.radius.abs();
            far = far.max(c.at.x.abs() + size).max(c.at.y.abs() + size);
            high = high.max(size);
        }
        let half = (ROOM * far).clamp(*WINDOW.start(), *WINDOW.end());
        Room {
            half,
            high: high.min(half),
        }
    }

    /// Every circle and line as it is drawn, and the circles that the points have grown to.
    fn drawn(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> [Vec<Drawn>; 2] {
        let figure = figure_of(c);
        let mut out = [Vec::new(), Vec::new()];
        for object in &c.objects {
            let point = figure.points.get(&object.id);
            let runs = if let Some(s) = figure.spears.get(&object.id) {
                stroke(s.grown(self.grow), pixels_per_unit)
            } else if let Some(cycle) = figure.cycle(object.id) {
                ring(cycle.grown(self.grow), pixels_per_unit, tolerance_px)
            } else {
                continue;
            };
            if !runs.is_empty() {
                out[usize::from(point.is_some())].push((object.id, packed(&runs)));
            }
        }
        out
    }
}

impl Plane for Laguerre {
    fn is_valid(&self) -> bool {
        GROWTH.contains(&self.grow)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::Text { .. }
                | ObjectKind::Built {
                    what: Built::TurnedLine
                        | Built::TurnedCircle
                        | Built::TouchingCircle
                        | Built::CommonTangent,
                    ..
                }
        )
    }

    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        let is = |id: &ObjectId, test: fn(&ObjectKind) -> bool| {
            c.get(*id).is_some_and(|object| test(&object.kind))
        };
        let round = |kind: &ObjectKind| kind.is_point() || kind.is_circle();
        let fits = |object: &GeometryObject| {
            let ObjectKind::Built { what, of, numbers } = &object.kind else {
                return true;
            };
            let plain = numbers.is_empty();
            match (what, of.as_slice()) {
                (Built::TurnedLine | Built::TurnedCircle, [a, b]) => {
                    plain && a != b && [a, b].iter().all(|id| is(id, ObjectKind::is_point))
                }
                (Built::TouchingCircle, [a, b, d]) => {
                    plain
                        && a != b
                        && b != d
                        && a != d
                        && of.iter().all(|id| is(id, ObjectKind::is_straight))
                }
                (Built::CommonTangent, [a, b]) => {
                    a != b
                        && of.iter().all(|id| is(id, round))
                        && matches!(numbers[..], [0.0 | 1.0])
                }
                _ => false,
            }
        };
        if c.objects.iter().all(fits) {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "a circle with a direction touches three lines, and a line with one touches two circles"
                    .into(),
            ))
        }
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        figure_of(c).points.clone()
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = figure_of(c);
        figure.cycles.contains_key(&id) || figure.spears.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.curve_defined(c, id)
            || figure_of(c).points.contains_key(&id)
            || matches!(c.get(id).map(|o| &o.kind), Some(ObjectKind::Text { .. }))
    }

    fn most_meetings(&self) -> usize {
        2
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        figure_of(c).meetings(first, second)
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        let figure = figure_of(c);
        let line = figure.spears.get(&curve).map(|_| (-10.0, 10.0));
        line.or_else(|| figure.cycles.get(&curve).map(|_| (0.0, TAU)))
    }

    /// Grown or not, a line and its points keep their places along it, and a circle its directions.
    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let figure = figure_of(c);
        if let Some(s) = figure.spears.get(&curve) {
            return Some(dot(near - s.from, s.way) / dot(s.way, s.way)).filter(|t| t.is_finite());
        }
        let c = figure.cycles.get(&curve)?;
        (near != c.at).then(|| angle(near - c.at))
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let mut out = self.drawn(c, pixels_per_unit, tolerance_px).concat();
        out.sort_by_key(|(id, _)| *id);
        out
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((1.0, 0, Vec2::ZERO))
    }

    /// The flat picture on the ground. Over the middle of each circle stands its place in space, as high as its radius, at the
    /// top of a cone; the plane of a line goes through the line. It is ruled and not a face, so that it hides nothing.
    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let figure = figure_of(c);
        let room = self.room(&figure);
        let flat = |p: Vec2| Vec3::new(p.x, p.y, 0.0);
        let lay = |a: Vec2, b: Vec2| {
            room.cut(a, b)
                .map_or_else(Vec::new, |ends| ends.map(flat).to_vec())
        };
        // As fine as on a screen where the square is a thousand pixels wide.
        let [curves, rings] = self.drawn(c, 500.0 / room.half, 0.25);
        let corners = [
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ]
        .map(|(x, y)| flat(Vec2::new(x, y) * room.half));
        let mut out = vec![ground(Item::polyline(None, vec![corners.to_vec()]), 0.4)];
        let seen = |id: &ObjectId| c.get(*id).filter(|o| !o.hidden);
        for (id, run) in rings {
            let Some(object) = seen(&id) else { continue };
            let places: Vec<Vec2> = (run.as_chunks::<2>().0.iter())
                .map(|p| Vec2::new(p[0], p[1]))
                .collect();
            let runs = places.split(|p| !p.is_finite()).map(|run| {
                let laid = run.iter().copied().map(flat);
                laid.collect()
            });
            let ring = Item {
                opacity: RING,
                ..Item::polyline(None, runs.collect())
            };
            out.push(dressed(object, ring));
        }
        let mut cones = Vec::new();
        for object in c.objects.iter().filter(|o| !o.hidden) {
            if let Some(cycle) = figure.cycles.get(&object.id) {
                let cycle = cycle.grown(self.grow);
                let top = Vec3::new(cycle.at.x, cycle.at.y, rise * cycle.radius);
                let sides = (0..LINES).map(|i| {
                    let way = heading(TAU * i as f64 / LINES as f64);
                    vec![top, flat(cycle.at + way * cycle.radius.abs())]
                });
                let cone = Item {
                    opacity: CONE * rise,
                    ..Item::polyline(None, sides.collect())
                };
                let mut cone = dressed(object, cone);
                cone.opacity *= rise;
                cones.push(cone);
                let color = object.style.as_ref().and_then(|s| s.color.clone());
                cones.push(Item {
                    color,
                    ..Item::point(None, top)
                });
            } else if let Some(s) = figure.spears.get(&object.id) {
                let s = s.grown(self.grow);
                let (along, side) = (s.along(), left(s.along()) * room.high);
                let Some([a, b]) = room.cut(s.from - along * REACH, s.from + along * REACH) else {
                    continue;
                };
                let high = rise * room.high;
                let at = |p: Vec2, z: f64| Vec3::new(p.x, p.y, z);
                let rules = (0..=LINES).map(|i| {
                    let foot = a + (b - a) * (i as f64 / LINES as f64);
                    vec![at(foot - side, -high), at(foot + side, high)]
                });
                let rims = [(side * -1.0, -high), (side, high)]
                    .map(|(aside, z)| vec![at(a + aside, z), at(b + aside, z)]);
                let plane = Item::polyline(None, rules.chain(rims).collect());
                let color = object.style.as_ref().and_then(|s| s.color.clone());
                let mut plane = ground(plane, RULED * rise);
                plane.color = color.or(plane.color);
                out.push(plane);
            }
        }
        out.extend(cones);
        out.extend(laid(c, curves, &lay, &|p| {
            (p.x.abs().max(p.y.abs()) <= room.half).then(|| Vec3::new(p.x, p.y, rise * self.grow))
        }));
        out
    }

    /// Points are as high as all radii have grown.
    fn under(&self, c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let t = (self.grow - origin.z) / direction.z;
        let at = Vec2::new(origin.x + t * direction.x, origin.y + t * direction.y);
        let half = self.room(&figure_of(c)).half;
        (t > 0.0 && at.is_valid() && at.x.abs().max(at.y.abs()) <= half).then_some(at)
    }

    /// `preview`: a line (1) or a circle (3) through two places that are not in the figure yet.
    fn ask(&self, _c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let ("preview", [kind, ax, ay, bx, by]) = (what, with) else {
            return Vec::new();
        };
        let (a, b) = (Vec2::new(*ax, *ay), Vec2::new(*bx, *by));
        if a == b {
            return Vec::new();
        }
        let runs = if *kind == 1.0 {
            let s = Spear {
                from: a,
                way: b - a,
                turned: false,
                mark: 0.5,
            };
            stroke(s.grown(self.grow), 1.0)
        } else {
            let radius = a.distance(b);
            ring(Cycle { at: a, radius }.grown(self.grow), 1.0e3, 0.25)
        };
        // Its direction is seen once it is there.
        packed(&runs[..runs.len().min(1)])
    }
}

/// The kind that is the same circle or line in the other direction.
fn turned(kind: &ObjectKind) -> Option<ObjectKind> {
    let built = |what: Built, a: &ObjectId, b: &ObjectId| ObjectKind::Built {
        what,
        of: vec![*a, *b],
        numbers: Vec::new(),
    };
    Some(match kind {
        ObjectKind::Line { start, end } => built(Built::TurnedLine, start, end),
        ObjectKind::Circle { center, through } => built(Built::TurnedCircle, center, through),
        ObjectKind::Built { what, of, .. } => match (what, of.as_slice()) {
            (Built::TurnedLine, [start, end]) => ObjectKind::Line {
                start: *start,
                end: *end,
            },
            (Built::TurnedCircle, [center, through]) => ObjectKind::Circle {
                center: *center,
                through: *through,
            },
            _ => return None,
        },
        _ => return None,
    })
}

impl Construction {
    /// Turns the direction of a circle or line round.
    pub fn turn_round(&mut self, id: ObjectId) -> Result<(), GeometryError> {
        let known = matches!(self.geometry.plane, Some(super::PlaneConfig::Laguerre(_)));
        let object = self.objects.iter_mut().find(|o| o.id == id && known);
        let object = object.ok_or(GeometryError::UnknownObject(id))?;
        object.kind = turned(&object.kind).ok_or_else(|| {
            GeometryError::Refused(
                "its direction is that of what it touches: turn one of those round".into(),
            )
        })?;
        Ok(())
    }

    /// The figure of a plane of Laguerre without what goes in the other direction; `None` when there is nothing of it.
    pub(crate) fn undirected(&self) -> Option<Self> {
        let mut out = self.clone();
        let mut found = false;
        for object in &mut out.objects {
            let other = matches!(
                object.kind,
                ObjectKind::Built {
                    what: Built::TurnedLine | Built::TurnedCircle,
                    ..
                }
            );
            if let (true, Some(kind)) = (other, turned(&object.kind)) {
                object.kind = kind;
                found = true;
            }
        }
        found.then_some(out)
    }
}

#[cfg(test)]
mod tests;
