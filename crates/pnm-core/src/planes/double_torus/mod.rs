//! The torus with two holes: an octagon whose opposite sides are glued, so that what leaves over one side comes back over
//! the other.
//!
//! No such surface can be flat everywhere, as the torus is. Either it is curved the same way all over, or its curvature is
//! gathered in the single point that the eight corners are, and it is flat elsewhere. `flat` leads from the one to the
//! other. The mathematics is in [`octagon`], in the unit in which the area is 4π; here it is laid into the document.

mod octagon;
mod polygon;
mod space;

use super::laid::{under, Corner as Seen, Raised};
use super::shared::{angle, heading, left, packed, unit, Kept};
use super::{Drawn, Plane, PlaneConfig};
use crate::elliptic::RING;
use crate::export::{Scene, ScenePath};
use crate::measure::{lower_side, Dimension, Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::space::{Item, Vec3};
use crate::{Construction, GeometryObject, ObjectId, ObjectKind, Style, Vec2};
use octagon::{opposite, Arc, Curve, Octagon, Piece, Round, Star, Straight, MOST_RADIUS, SAME};
use polygon::Region;
use serde::{Deserialize, Serialize};
use space::Surface;
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
use std::rc::Rc;

/// How much larger the octagon is drawn than its chart has it: about as large as the rectangle of the torus.
const SCALE: f64 = 3.0;

/// How strongly the surface is coloured where it is curved: the lines on it are to be seen through it.
const TINT: f64 = 0.1;

/// The setting and the height, and the lines that show the surface there.
type Ground = ((f64, f64), Vec<Item>);

thread_local! {
    /// The lines that show the surface, for the setting and the height they were last asked for.
    static GROUND: RefCell<Option<Ground>> = const { RefCell::new(None) };
    /// The places that a ray is tried against, for the setting they were last asked for.
    static SEEN: RefCell<Option<(f64, Rc<Vec<Seen>>)>> = const { RefCell::new(None) };
}
/// The most pieces one arc is drawn with.
const MOST_STEPS: f64 = 512.0;
/// The most rings of the grid.
const MOST_RINGS: f64 = 200.0;
/// How many places of a dimension line are worked out.
const DIMENSION_STEPS: usize = 64;

/// How much of the curvature is gathered in the corner: none of it at 0, where the surface is curved the same everywhere,
/// and all of it at 1, where it is flat everywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoubleTorus {
    pub flat: f64,
}

/// An angle at a point of the surface: where its first arm leaves and how far it opens, round the point.
#[derive(Debug, Clone)]
struct Corner {
    star: Star,
    first: f64,
    sweep: f64,
}

struct Figure {
    octagon: Octagon,
    points: HashMap<ObjectId, Vec2>,
    straights: HashMap<ObjectId, Straight>,
    rounds: HashMap<ObjectId, Round>,
    angles: HashMap<ObjectId, Corner>,
    polygons: HashMap<ObjectId, (Vec<Straight>, Option<Region>)>,
}

thread_local! {
    static KEPT: Kept<DoubleTorus, Figure> = const { Kept::new() };
    static SURFACE: RefCell<Option<(f64, Rc<Surface>)>> = const { RefCell::new(None) };
}

impl Figure {
    fn curve(&self, id: ObjectId) -> Option<Curve<'_>> {
        let straight = self.straights.get(&id).map(Curve::Straight);
        straight.or_else(|| self.rounds.get(&id).map(Curve::Round))
    }

    fn path(&self, a: ObjectId, b: ObjectId) -> Option<Straight> {
        self.octagon
            .path(*self.points.get(&a)?, *self.points.get(&b)?)
    }

    fn meetings(&self, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        match (self.curve(first), self.curve(second)) {
            (Some(a), Some(b)) => self.octagon.meetings(a, b),
            _ => Vec::new(),
        }
    }

    fn add(&mut self, object: &GeometryObject) {
        if let Some(at) = self.point(&object.kind) {
            self.points.insert(object.id, at);
        } else if let Some(line) = self.straight(&object.kind) {
            self.straights.insert(object.id, line);
        } else if let Some(round) = self.round(&object.kind) {
            self.rounds.insert(object.id, round);
        } else if let Some(corner) = self.corner(&object.kind) {
            self.angles.insert(object.id, corner);
        } else if let ObjectKind::Polygon { vertices } = &object.kind {
            let next = vertices.iter().cycle().skip(1);
            let sides = vertices.iter().zip(next).map(|(a, b)| self.path(*a, *b));
            if let Some(sides) = sides.collect::<Option<Vec<_>>>() {
                let region = self.octagon.region(&sides);
                self.polygons.insert(object.id, (sides, region));
            }
        }
    }

    fn point(&self, kind: &ObjectKind) -> Option<Vec2> {
        let plane = self.octagon.plane;
        match kind {
            ObjectKind::Point { position } => Some(*position * (1.0 / SCALE)),
            ObjectKind::Midpoint { a, b } => {
                let path = self.path(*a, *b);
                let from = *self.points.get(a).filter(|_| self.points.contains_key(b))?;
                Some(path.map_or(from, |p| p.at(plane, p.unit / 2.0).0))
            }
            ObjectKind::Center { of } => Some(self.rounds.get(of)?.center),
            ObjectKind::Intersection {
                first,
                second,
                index,
                ..
            } => (self.meetings(*first, *second).get(usize::from(*index))).copied(),
            ObjectKind::PointOn {
                curve, parameter, ..
            } => match self.curve(*curve)? {
                Curve::Straight(line) => Some(line.at(plane, parameter * line.unit).0),
                Curve::Round(round) => round.at(plane, *parameter),
            },
            _ => None,
        }
    }

    fn straight(&self, kind: &ObjectKind) -> Option<Straight> {
        match kind {
            ObjectKind::Segment { start, end } => self.path(*start, *end),
            ObjectKind::Line { start, end } => {
                self.octagon.carried_on(&self.path(*start, *end)?, true)
            }
            ObjectKind::Ray { start, through } => self
                .octagon
                .carried_on(&self.path(*start, *through)?, false),
            ObjectKind::Perpendicular { through, reference } => {
                let (p, line) = (self.points.get(through)?, self.straights.get(reference)?);
                self.octagon.perpendicular(*p, line)
            }
            ObjectKind::PerpendicularBisector { a, b } => {
                let path = self.path(*a, *b)?;
                let (middle, way) = path.at(self.octagon.plane, path.unit / 2.0);
                self.octagon.line(middle, left(way))
            }
            ObjectKind::AngleBisector { a, vertex, b } => {
                let corner = self.opening(*a, *vertex, *b, true)?;
                let (at, way) = corner.star.way(corner.first + corner.sweep / 2.0);
                self.octagon.line(at, heading(way))
            }
            _ => None,
        }
    }

    fn round(&self, kind: &ObjectKind) -> Option<Round> {
        let (center, radius) = match kind {
            ObjectKind::Circle { center, through } => (center, self.path(*center, *through)?.unit),
            ObjectKind::CircleCompass { center, a, b } => (center, self.path(*a, *b)?.unit),
            ObjectKind::CircleRadius { center, radius } => (center, *radius),
            _ => return None,
        };
        self.octagon.circle(*self.points.get(center)?, radius)
    }

    fn corner(&self, kind: &ObjectKind) -> Option<Corner> {
        match kind {
            ObjectKind::Angle {
                a,
                vertex,
                b,
                inner,
            } => self.opening(*a, *vertex, *b, *inner),
            _ => None,
        }
    }

    fn opening(&self, a: ObjectId, vertex: ObjectId, b: ObjectId, inner: bool) -> Option<Corner> {
        let star = self.octagon.star(*self.points.get(&vertex)?);
        let arm = |end: ObjectId| -> Option<f64> {
            let first = self.path(vertex, end)?.pieces[0];
            let copy = star
                .fans
                .iter()
                .position(|f| f.at.distance(first.at) <= SAME)?;
            Some(star.turn(copy, first.way))
        };
        let (mut first, second) = (arm(a)?, arm(b)?);
        let mut sweep = (second - first).rem_euclid(star.total);
        if inner && sweep > star.total / 2.0 {
            (first, sweep) = (second, star.total - sweep);
        }
        Some(Corner { star, first, sweep })
    }

    /// The line that keeps `offset` away from a way, with its feet; on the lower side of it, or on the other where the
    /// corner is in between.
    fn beside(&self, path: &Straight, offset: f64) -> Option<Dimension> {
        let (octagon, plane) = (&self.octagon, self.octagon.plane);
        if path.bent {
            return None;
        }
        let lower = lower_side(Vec2::ZERO, left(path.at(plane, path.unit / 2.0).1));
        let clear = |side: &f64| {
            !octagon.pointed()
                || path.pieces.iter().all(|piece| {
                    let Some(line) = piece.line(plane) else {
                        return false;
                    };
                    octagon.corners.iter().all(|c| {
                        let t = line.parameter(plane, *c);
                        let (foot, way) = piece.place(plane, t);
                        let over = plane.to(foot, *c);
                        let up = over.x * -way.y + over.y * way.x;
                        t < -SAME
                            || t > piece.length + SAME
                            || up * side <= 0.0
                            || plane.distance(foot, *c) > offset * 1.2
                    })
                })
        };
        let side = if lower { [1.0, -1.0] } else { [-1.0, 1.0] };
        let side: f64 = side.into_iter().find(clear)?;
        let off = |s: f64, share: f64| {
            let (at, way) = path.at(plane, s);
            plane.along(at, left(way) * side, offset * share)
        };
        // A place is taken over the sides until it is inside; a run ends where that changes.
        let run = |places: Vec<Vec2>| -> Vec<Vec2> {
            let mut runs: Vec<Vec<Vec2>> = vec![Vec::new()];
            let mut last: Option<Vec2> = None;
            for p in places {
                let Some(home) = octagon.home(p) else {
                    return Vec::new();
                };
                let joined = last.is_none_or(|last| plane.distance(last, home) < 0.5);
                if !joined {
                    runs.push(Vec::new());
                }
                if let Some(run) = runs.last_mut() {
                    run.push(home * SCALE);
                }
                last = Some(home);
            }
            let flat = packed(&runs);
            flat.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect()
        };
        let part = |i: usize| i as f64 / DIMENSION_STEPS as f64;
        let steps = 0..=DIMENSION_STEPS;
        let foot = |s: f64| run((0..=8).map(|i| off(s, 1.15 * i as f64 / 8.0)).collect());
        Some(Dimension {
            line: run(steps.map(|i| off(path.unit * part(i), 1.0)).collect()),
            feet: [foot(0.0), foot(path.unit)],
            middle: octagon.home(off(path.unit / 2.0, 1.0))? * SCALE,
        })
    }

    /// How long a step of a drawn curve may be that is bent as `a` says.
    fn steps(length: f64, a: f64, tolerance: f64) -> usize {
        let step = (4.0 * tolerance / a.abs()).sqrt();
        (length / step).ceil().clamp(1.0, MOST_STEPS) as usize
    }

    fn piece_run(&self, piece: &Piece, tolerance: f64) -> Vec<Vec2> {
        let plane = self.octagon.plane;
        let bend = piece.line(plane).map_or(0.0, |line| line.form.a);
        let steps = Self::steps(piece.length, bend, tolerance);
        let mut run: Vec<Vec2> = (0..steps)
            .map(|i| {
                let t = piece.length * i as f64 / steps as f64;
                plane.along(piece.at, piece.way, t) * SCALE
            })
            .collect();
        run.push(piece.to * SCALE);
        run
    }

    fn arc_run(&self, arc: &Arc, tolerance: f64) -> Vec<Vec2> {
        let plane = self.octagon.plane;
        let bend = arc.form(plane).map_or(0.0, |form| form.a);
        let steps = Self::steps(arc.sweep * plane.sn(arc.radius), bend, tolerance).max(4);
        (0..=steps)
            .map(|i| arc.at(plane, arc.sweep * i as f64 / steps as f64) * SCALE)
            .collect()
    }

    /// The runs of a line or a circle, `tolerance` near to what they are.
    fn runs(&self, curve: Curve, tolerance: f64) -> Vec<Vec<Vec2>> {
        match curve {
            Curve::Straight(line) => (line.pieces.iter())
                .map(|piece| self.piece_run(piece, tolerance))
                .collect(),
            Curve::Round(round) => (round.arcs.iter())
                .map(|arc| self.arc_run(arc, tolerance))
                .collect(),
        }
    }

    /// The runs one after another, with the mark between them that no region is closed across.
    fn marked(runs: &[Vec<Vec2>]) -> Vec<f64> {
        let mut out = Vec::new();
        for run in runs {
            if !out.is_empty() {
                out.extend([f64::NAN, RING]);
            }
            out.extend(run.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }

    fn drawn(&self, id: ObjectId, tolerance: f64) -> Option<Vec<f64>> {
        if let Some((sides, region)) = self.polygons.get(&id) {
            return Some(match region {
                Some(region) => {
                    region.drawn(&self.octagon, &|piece| self.piece_run(piece, tolerance))
                }
                // Without an inside only its sides are drawn, in steps that nothing can be filled between.
                None => {
                    let sides = sides.iter().flat_map(|side| &side.pieces);
                    let runs: Vec<Vec<Vec2>> = sides
                        .flat_map(|piece| {
                            let run = self.piece_run(piece, tolerance);
                            run.windows(2).map(<[Vec2]>::to_vec).collect::<Vec<_>>()
                        })
                        .collect();
                    Self::marked(&runs)
                }
            });
        }
        Some(Self::marked(&self.runs(self.curve(id)?, tolerance)))
    }

    /// A curve that is not one of the document yet: a segment, line, ray or circle from `a` to `b`.
    fn preview(&self, kind: f64, a: Vec2, b: Vec2) -> Option<Vec<f64>> {
        let path = self.octagon.path(a, b)?;
        let tolerance = 0.25 / (50.0 * SCALE);
        let runs = match kind as u8 {
            0 => self.runs(Curve::Straight(&path), tolerance),
            1 | 2 => {
                let whole = self.octagon.carried_on(&path, kind == 1.0)?;
                self.runs(Curve::Straight(&whole), tolerance)
            }
            3 => {
                let round = self.octagon.circle(a, path.unit)?;
                self.runs(Curve::Round(&round), tolerance)
            }
            _ => return None,
        };
        Some(packed(&runs))
    }

    /// The side `k` of the octagon, from one corner to the next; side `k + 4` is run the way it is glued to it.
    fn side(&self, k: usize) -> Option<Vec<Vec2>> {
        let corners = &self.octagon.corners;
        let (mut a, mut b) = (corners[(k + 7) % 8], corners[k]);
        if k >= 4 {
            (a, b) = (b, a);
        }
        let (way, length) = self.octagon.plane.way(a, b)?;
        let piece = Piece {
            to: b,
            length,
            ..self.octagon.seed(a, way)
        };
        Some(self.piece_run(&piece, 0.1 / (50.0 * SCALE)))
    }
}

/// The grid: the ways from the middle to the corners and to the middles of the sides, and rings about the middle that are
/// `step` apart there. Each run has before it whether it fades where there are too many: every other ring does.
fn grid(octagon: &Octagon, step: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut add = |fades: f64, run: &mut dyn Iterator<Item = Vec2>| {
        out.extend([f64::NAN, fades]);
        out.extend(run.flat_map(|p| [p.x * SCALE, p.y * SCALE]));
    };
    for k in 0..8 {
        let way = k as f64 * FRAC_PI_4 / 2.0;
        let end = heading(way) * octagon.edge(way);
        add(0.0, &mut [end * -1.0, end].into_iter());
    }
    let plane = octagon.plane;
    let most = plane.distance(Vec2::ZERO, octagon.corners[0]);
    let count = (most * SCALE / step).floor().min(MOST_RINGS) as usize;
    for i in 1..=count {
        let radius = i as f64 * step / SCALE;
        let out = 2.0 * plane.tn(radius / 2.0);
        // Where a ring leaves over the sides, only its parts towards the corners are in the octagon.
        let near = 2.0 * plane.atn(octagon.edge(0.0) / 2.0);
        let cut = (plane.tn(near) / plane.tn(radius)).min(1.0).acos();
        for k in 0..8 {
            let from = k as f64 * FRAC_PI_4 + cut;
            let sweep = FRAC_PI_4 - 2.0 * cut;
            if sweep > 0.0 {
                let at = |j: u32| heading(from + sweep * f64::from(j) / 16.0) * out;
                add((i % 2) as f64, &mut (0..=16).map(at));
            }
        }
    }
    out
}

impl DoubleTorus {
    fn figure(self, c: &Construction) -> Rc<Figure> {
        KEPT.with(|kept| {
            kept.figure(self, c, || {
                let mut figure = self.empty();
                let mut ordered: Vec<&GeometryObject> = c.objects.iter().collect();
                ordered.sort_by_key(|object| object.id);
                for object in ordered {
                    figure.add(object);
                }
                figure
            })
        })
    }

    /// The surface in space, worked out again only for another `flat`.
    fn surface(self) -> Rc<Surface> {
        SURFACE.with_borrow_mut(|kept| match kept {
            Some((flat, surface)) if *flat == self.flat => surface.clone(),
            _ => {
                let surface = Rc::new(Surface::new(self.flat));
                *kept = Some((self.flat, surface.clone()));
                surface
            }
        })
    }

    /// Where a place lies in space, and whether it is in the octagon as it is or was taken over a side.
    fn raised(self, rise: f64) -> impl Fn(Vec2) -> Option<(Vec3, bool)> {
        let (surface, octagon) = (self.surface(), Octagon::new(self.flat));
        move |p| {
            let p = p * (1.0 / SCALE);
            let home = octagon.home(p)?;
            Some((surface.place(home, rise), home == p))
        }
    }

    fn empty(self) -> Figure {
        Figure {
            octagon: Octagon::new(self.flat),
            points: HashMap::new(),
            straights: HashMap::new(),
            rounds: HashMap::new(),
            angles: HashMap::new(),
            polygons: HashMap::new(),
        }
    }
}

impl Plane for DoubleTorus {
    fn is_valid(&self) -> bool {
        (0.0..=1.0).contains(&self.flat)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        match kind {
            ObjectKind::CircleRadius { radius, .. } => *radius <= MOST_RADIUS,
            _ => matches!(
                kind,
                ObjectKind::Point { .. }
                    | ObjectKind::PointOn { .. }
                    | ObjectKind::Intersection { .. }
                    | ObjectKind::Midpoint { .. }
                    | ObjectKind::Center { .. }
                    | ObjectKind::Line { .. }
                    | ObjectKind::Segment { .. }
                    | ObjectKind::Ray { .. }
                    | ObjectKind::Perpendicular { .. }
                    | ObjectKind::PerpendicularBisector { .. }
                    | ObjectKind::AngleBisector { .. }
                    | ObjectKind::Circle { .. }
                    | ObjectKind::CircleCompass { .. }
                    | ObjectKind::Polygon { .. }
                    | ObjectKind::Angle { .. }
                    | ObjectKind::Measure { .. }
                    | ObjectKind::Text { .. }
            ),
        }
    }

    fn measures(&self, quantity: Quantity) -> bool {
        matches!(
            quantity,
            Quantity::Distance
                | Quantity::Length
                | Quantity::Perimeter
                | Quantity::Area
                | Quantity::Radius
        )
    }

    fn admit(&self, at: Vec2) -> Option<Vec2> {
        let octagon = Octagon::new(self.flat);
        let p = at * (1.0 / SCALE);
        if octagon.holds(p) {
            return Some(at);
        }
        octagon.home(p).map(|home| home * SCALE)
    }

    fn takes(&self, at: Vec2) -> bool {
        Octagon::new(self.flat).holds(at * (1.0 / SCALE))
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        let figure = self.figure(c);
        let placed = figure.points.iter();
        let mut out: HashMap<ObjectId, Vec2> = placed.map(|(id, at)| (*id, *at * SCALE)).collect();
        // A free point is exactly where it is kept.
        for object in &c.objects {
            if let ObjectKind::Point { position } = object.kind {
                out.insert(object.id, position);
            }
        }
        out
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.figure(c).curve(id).is_some()
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = self.figure(c);
        match c.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Text { .. } | ObjectKind::Measure { .. }) => true,
            _ => {
                figure.points.contains_key(&id)
                    || figure.angles.contains_key(&id)
                    || figure.polygons.contains_key(&id)
                    || figure.curve(id).is_some()
            }
        }
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let met = self.figure(c).meetings(first, second);
        met.into_iter().map(|at| at * SCALE).collect()
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        Some(match self.figure(c).curve(curve)? {
            Curve::Straight(line) => {
                let (lo, hi) = line.range();
                (lo / line.unit, hi / line.unit)
            }
            Curve::Round(round) => (round.start(), round.start() + round.total),
        })
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let figure = self.figure(c);
        let (octagon, plane) = (&figure.octagon, figure.octagon.plane);
        let mut near = near * (1.0 / SCALE);
        if !octagon.holds(near) {
            near = unit(near)? * octagon.edge(angle(near));
        }
        let mut best: Option<(f64, f64)> = None;
        let mut offer = |away: f64, parameter: f64| {
            if best.is_none_or(|(least, _)| away < least) {
                best = Some((away, parameter));
            }
        };
        for fan in octagon.star(near).fans {
            match figure.curve(curve)? {
                Curve::Straight(line) => {
                    for piece in &line.pieces {
                        let t = piece.line(plane)?.parameter(plane, fan.at);
                        let t = t.clamp(0.0, piece.length);
                        let at = plane.along(piece.at, piece.way, t);
                        offer(at.distance(fan.at), (piece.start + t) / line.unit);
                    }
                }
                Curve::Round(round) => {
                    for arc in &round.arcs {
                        let turns = [Some(0.0), Some(arc.sweep), arc.past(fan.at)];
                        for past in turns.into_iter().flatten() {
                            let turn = round.start() + arc.start + past;
                            offer(arc.at(plane, past).distance(fan.at), turn);
                        }
                    }
                }
            }
        }
        best.map(|(_, parameter)| parameter)
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let figure = self.figure(c);
        let tolerance = tolerance_px / (pixels_per_unit.max(f64::MIN_POSITIVE) * SCALE);
        let drawn =
            |object: &GeometryObject| Some((object.id, figure.drawn(object.id, tolerance)?));
        c.objects.iter().filter_map(drawn).collect()
    }

    /// An angle at the corner can be larger than a full turn. It is drawn in the copy where its first arm leaves, as if the
    /// paper went on there.
    fn angles(&self, c: &Construction) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
        let figure = self.figure(c);
        let drawn = |object: &GeometryObject| {
            let corner = figure.angles.get(&object.id)?;
            let (at, first) = corner.star.way(corner.first);
            let size = corner.sweep;
            Some((object.id, at * SCALE, first, size.min(TAU), size))
        };
        c.objects.iter().filter_map(drawn).collect()
    }

    fn measurements(&self, c: &Construction, pixels_per_unit: f64) -> Vec<Measurement> {
        let figure = self.figure(c);
        let plane = figure.octagon.plane;
        let mut out = Vec::new();
        for object in &c.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let round = figure.rounds.get(&target);
            let polygon = figure.polygons.get(&target);
            let path = match (quantity, c.get(target).map(|o| &o.kind)) {
                (Quantity::Distance, _) => targets.get(1).map(|b| (target, *b)),
                (Quantity::Length, Some(ObjectKind::Segment { start, end })) => {
                    Some((*start, *end))
                }
                _ => None,
            };
            let mut dimension = None;
            let within = |turn: f64, share: f64| {
                round.and_then(|r| {
                    let (at, way) = r.star.way(turn);
                    figure
                        .octagon
                        .home(plane.along(at, heading(way), r.radius * share))
                })
            };
            let (value, anchor) = if let Some((a, b)) = path {
                let line = figure.path(a, b);
                let at = figure
                    .points
                    .get(&a)
                    .filter(|_| figure.points.contains_key(&b));
                dimension = line.as_ref().and_then(|path| {
                    let drawn = pixels_per_unit.max(f64::MIN_POSITIVE) * SCALE;
                    let (middle, _) = path.at(plane, path.unit / 2.0);
                    // As many pixels as the chart has there.
                    let size = 1.0 + plane.0 * middle.x.hypot(middle.y).powi(2) / 4.0;
                    figure.beside(path, DIMENSION_OFFSET_PX / drawn / size)
                });
                (
                    at.map(|_| line.as_ref().map_or(0.0, |path| path.unit)),
                    line.map_or(at.copied(), |path| Some(path.at(plane, path.unit / 2.0).0)),
                )
            } else {
                match quantity {
                    Quantity::Length => (
                        round.map(|r| r.length(plane)),
                        round.and_then(|r| r.at(plane, FRAC_PI_2)),
                    ),
                    Quantity::Radius => (round.map(|r| r.radius), within(0.0, 0.5)),
                    Quantity::Area if round.is_some() => {
                        (round.map(|r| r.area(plane)), within(-FRAC_PI_2, 0.5))
                    }
                    Quantity::Area => {
                        let region = polygon.and_then(|(_, region)| region.as_ref());
                        (region.map(|r| r.area), region.map(|r| r.middle))
                    }
                    Quantity::Perimeter => (
                        polygon.map(|(sides, _)| sides.iter().map(|s| s.unit).sum()),
                        polygon.map(|(sides, _)| sides[0].at(plane, sides[0].unit / 2.0).0),
                    ),
                    _ => (None, None),
                }
            };
            let middle = dimension.as_ref().map(|d: &Dimension| d.middle);
            out.push(Measurement {
                id: object.id,
                value,
                anchor: middle.unwrap_or(anchor.unwrap_or(Vec2::ZERO) * SCALE),
                dimension,
            });
        }
        out
    }

    /// The octagon goes with the figure, with arrows on its sides that say how they are glued.
    fn scene(&self, c: &Construction) -> Option<Scene> {
        let figure = self.figure(c);
        let mut scene = crate::export_curved::scene(c);
        let mut border: Vec<Vec<Vec2>> = Vec::new();
        for k in 0..8 {
            let side = figure.side(k)?;
            let out = k as f64 * FRAC_PI_4;
            let middle = heading(out) * (figure.octagon.edge(out) * SCALE);
            let way = heading(k.min(opposite(k)) as f64 * FRAC_PI_4 + FRAC_PI_2);
            border.push(side);
            for head in 0..=(k % 4) {
                let tip = middle + way * (0.15 + 0.2 * head as f64 - 0.1 * (k % 4) as f64);
                let wing = |side: f64| tip - way * 0.3 + left(way) * (0.16 * side);
                border.push(vec![wing(1.0), tip, wing(-1.0)]);
            }
        }
        let out = figure.octagon.corners[0].x * SCALE + 0.6;
        let frame = Vec2::new(out, out);
        scene.min = frame * -1.0;
        scene.max = frame;
        scene.paths.insert(
            0,
            ScenePath {
                runs: border,
                filled: false,
                style: Style {
                    width: Some(1.2),
                    opacity: Some(0.55),
                    ..Style::default()
                },
            },
        );
        Some(scene)
    }

    /// The surface with two holes, risen from the octagon that lies on the ground.
    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        let (figure, place) = (self.figure(c), self.raised(rise));
        let raised = Raised {
            unit: SCALE,
            step: 0.125,
            place: &place,
        };
        let runs = |curve: &[f64]| -> Vec<Vec<Vec2>> {
            let points: Vec<Vec2> = curve.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            let runs = points.split(|p| p.x.is_nan());
            runs.map(<[Vec2]>::to_vec).collect()
        };
        // The lines of the surface itself are the same while a point is dragged.
        let mut out = GROUND.with_borrow_mut(|kept| match kept {
            Some((of, ground)) if *of == (self.flat, rise) => ground.clone(),
            _ => {
                let sides: Vec<Vec<Vec2>> = (0..8).filter_map(|k| figure.side(k)).collect();
                let mut border = raised.ground(&sides);
                border.label = Some("boundary".into());
                border.opacity = 0.5;
                let ground = vec![raised.ground(&runs(&grid(&figure.octagon, 1.0))), border];
                *kept = Some(((self.flat, rise), ground.clone()));
                ground
            }
        });
        out.extend(raised.items(self, c));
        out
    }

    fn skin(&self, rise: f64) -> Vec<f64> {
        const ROUND: usize = 96;
        const OUT: usize = 32;
        let (surface, octagon) = (self.surface(), Octagon::new(self.flat));
        let mut out = vec![(ROUND + 1) as f64, ((ROUND + 1) * (OUT + 1)) as f64];
        for i in 0..=OUT {
            // The first ring is not quite the middle, for a place alone faces no way.
            let part = (i as f64).max(0.1) / OUT as f64;
            for j in 0..=ROUND {
                let way = (j % ROUND) as f64 * TAU / ROUND as f64;
                let at = surface.place(heading(way) * (octagon.edge(way) * part), rise);
                out.extend([at.x, at.y, at.z, TINT * (self.flat - 1.0)]);
            }
        }
        out
    }

    fn under(&self, _c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        const ROUND: usize = 96;
        const OUT: usize = 24;
        // The surface is met again at every move of the pointer.
        let places = SEEN.with_borrow_mut(|kept| match kept {
            Some((flat, places)) if *flat == self.flat => places.clone(),
            _ => {
                let (surface, octagon) = (self.surface(), Octagon::new(self.flat));
                let seen = |i: usize, j: usize| -> Seen {
                    let way = (j % ROUND) as f64 * TAU / ROUND as f64;
                    let p = heading(way) * (octagon.edge(way) * i as f64 / OUT as f64);
                    (p * SCALE, surface.place(p, 1.0))
                };
                let places: Rc<Vec<Seen>> = Rc::new(
                    (0..=OUT)
                        .flat_map(|i| (0..=ROUND).map(move |j| (i, j)))
                        .map(|(i, j)| seen(i, j))
                        .collect(),
                );
                *kept = Some((self.flat, places.clone()));
                places
            }
        });
        let at = |i: usize, j: usize| places[i * (ROUND + 1) + j];
        let squares = (0..OUT).flat_map(|i| (0..ROUND).map(move |j| (i, j)));
        let faces = squares.flat_map(|(i, j)| {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            [[a, b, c], [a, c, d]]
        });
        under(faces, origin, direction).and_then(|p| self.admit(p))
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((SCALE, 0, Vec2::ZERO))
    }

    /// Every point keeps its direction from the middle and its share of the way to the side: then the sides stay glued.
    fn changed(&self, c: &mut Construction) {
        let Some(PlaneConfig::DoubleTorus(was)) = c.geometry.plane else {
            return;
        };
        let (old, new) = (Octagon::new(was.flat), Octagon::new(self.flat));
        for object in &mut c.objects {
            if let ObjectKind::Point { position } = &mut object.kind {
                let way = angle(*position);
                let moved = *position * (new.edge(way) / old.edge(way));
                *position = self.admit(moved).unwrap_or(moved);
            }
        }
    }

    fn ask(&self, c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let place = |x: f64, y: f64| {
            let p = Vec2::new(x, y) * (1.0 / SCALE);
            Octagon::new(self.flat).home(p).filter(|p| p.is_finite())
        };
        match (what, with) {
            ("flat", []) => vec![self.flat],
            ("sides", []) => {
                let figure = self.figure(c);
                let sides: Option<Vec<_>> = (0..8).map(|k| figure.side(k)).collect();
                packed(&sides.unwrap_or_default())
            }
            ("grid", [_, _, _, _, step]) if *step > 0.0 => grid(&Octagon::new(self.flat), *step),
            ("copies", [x, y]) => place(*x, *y).map_or_else(Vec::new, |p| {
                let fans = Octagon::new(self.flat).star(p).fans;
                fans.iter()
                    .flat_map(|f| [f.at.x * SCALE, f.at.y * SCALE])
                    .collect()
            }),
            ("preview", [kind, ax, ay, bx, by]) => {
                let ends = place(*ax, *ay).zip(place(*bx, *by));
                ends.and_then(|(a, b)| self.empty().preview(*kind, a, b))
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
