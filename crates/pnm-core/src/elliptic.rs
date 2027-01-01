//! Constructions in an elliptic document.
//!
//! The elliptic plane is the unit sphere with opposite points counted as one (curvature +1). A point is stored
//! as its place in the closed unit disk, the stereographic image of the northern hemisphere, so the rim is the
//! equator, where opposite points of the disk are one point. Nothing is special about the rim: a point dragged
//! over it comes in from the other side.
//!
//! All the work is done on unit vectors, with the sphere's formulae. What differs from the sphere is that `p`
//! and `-p` are the same point: two points lie on exactly one line, no two are farther apart than a right
//! angle, a segment is the shorter of the two ways between its ends, and there is no ray. Where two ways are
//! equally short (ends a right angle apart) the segment, the midpoint and what follows from them are
//! undefined, and a polygon whose outline comes back to its start on the other side bounds no region.

use crate::geometry::GeometryFamily;
use crate::measure::{Measurement, Quantity, DIMENSION_OFFSET_PX};
use crate::scone::{meet_conics, meet_path, sconic, SConic};
use crate::sconstruct::{
    angle_between, basis_of, fill_pieces, from_plane, measure_number, meet, perpendicular_part,
    plane_heading, plane_tangent, polygon_metrics, rotated, spherical_dimension, sweep_holds,
    sweep_nearest, tessellate, through, to_plane, triangle_centre, unit, SCircle, SCurve, Shape,
};
use crate::space::{Item, ItemKind, Vec3};
use crate::{
    Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
    RELATIVE_TOLERANCE,
};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// What is this close to the equator is on it, and points this close to a right angle apart are a right angle
/// apart.
const EDGE: f64 = 1.0e3 * RELATIVE_TOLERANCE;

/// Markers in an outline, as the `y` of a point whose `x` is NaN (a NaN `y` is a plain gap): between them the
/// outline runs along the rim, where a filled region is closed but no side is drawn.
pub const PEN_UP: f64 = 1.0;
pub const PEN_DOWN: f64 = 2.0;
/// Between the two rings of a region. A plain gap is closed across when filling; this one is not.
pub const RING: f64 = 3.0;

// ---------------------------------------------------------------------------------------------
// Points
// ---------------------------------------------------------------------------------------------

/// The place kept for a point asked for at `p`: inside the disk as it is, and outside it at the antipode,
/// which is inside.
pub(crate) fn wrap(p: Vec2) -> Vec2 {
    let r2 = p.x * p.x + p.y * p.y;
    if r2 <= 1.0 + EDGE {
        p
    } else {
        p * (-1.0 / r2)
    }
}

fn vec(positions: &Positions, id: &ObjectId) -> Option<Vec3> {
    Some(from_plane(*positions.get(id)?)?.vector())
}

/// Of the two sphere points that are one point of the plane, the one that stands for it: the northern one, and
/// on the equator the one with `x > 0` (or `y > 0` when `x` is zero).
fn canon(v: Vec3) -> Vec3 {
    let first = if v.z.abs() > EDGE {
        v.z > 0.0
    } else if v.x.abs() > EDGE {
        v.x > 0.0
    } else {
        v.y > 0.0
    };
    if first {
        v
    } else {
        v.scale(-1.0)
    }
}

/// The disk picture of a sphere point of the northern hemisphere (or its equator).
fn flat(v: Vec3) -> Vec2 {
    let d = 1.0 + v.z;
    Vec2::new(v.x / d, v.y / d)
}

/// `b` or its antipode, whichever is nearer to `a`; `None` when both are a right angle away.
fn toward(a: Vec3, b: Vec3) -> Option<Vec3> {
    let d = a.dot(b);
    (d.abs() > EDGE).then(|| if d < 0.0 { b.scale(-1.0) } else { b })
}

/// The distance between the points `a` and `b` stand for, never more than a right angle.
fn distance(a: Vec3, b: Vec3) -> f64 {
    angle_between(a, if a.dot(b) < 0.0 { b.scale(-1.0) } else { b })
}

/// The disk picture of a path given on the whole plane of the sphere: what lies outside the disk is drawn at
/// its antipodes, with a NaN point where the path goes over the rim.
fn wrapped(path: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(path.len());
    let mut last: Option<Vec2> = None;
    for p in path {
        let p = wrap(*p);
        if last.is_some_and(|last| last.distance(p) > 1.0) {
            out.push(Vec2::new(f64::NAN, f64::NAN));
        }
        out.push(p);
        last = Some(p);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Lines and circles
// ---------------------------------------------------------------------------------------------

fn scurve(index: &Index, id: ObjectId, positions: &Positions) -> Option<SCurve> {
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => through(vec(positions, start)?, vec(positions, end)?),
        ObjectKind::Segment { start, end } => {
            let a = vec(positions, start)?;
            let b = toward(a, vec(positions, end)?)?;
            let mut curve = through(a, b)?;
            curve.arc = Some((0.0, angle_between(a, b)));
            Some(curve)
        }
        ObjectKind::Perpendicular {
            through: p,
            reference,
        } => {
            let reference = scurve(index, *reference, positions)?;
            let p = vec(positions, p)?;
            let normal = p.cross(reference.n);
            if normal.length() <= RELATIVE_TOLERANCE {
                return None;
            }
            Some(SCurve::whole(unit(normal)?, p))
        }
        ObjectKind::PerpendicularBisector { a, b } => {
            let a = vec(positions, a)?;
            let b = toward(a, vec(positions, b)?)?;
            Some(SCurve::whole(unit(a.sub(b))?, unit(a.add(b))?))
        }
        ObjectKind::AngleBisector { a, vertex, b } => {
            let v = vec(positions, vertex)?;
            let ta = perpendicular_part(toward(v, vec(positions, a)?)?, v)?;
            let tb = perpendicular_part(toward(v, vec(positions, b)?)?, v)?;
            let along = unit(ta.add(tb))?;
            Some(SCurve::whole(unit(v.cross(along))?, v))
        }
        ObjectKind::Polar { of } => {
            let pole = vec(positions, of)?;
            Some(SCurve::whole(pole, basis_of(pole).0))
        }
        ObjectKind::Tangent {
            point,
            circle,
            index: which,
        } => {
            let ring = scircle(index, *circle, positions)?;
            // The sphere point nearer the centre, so that the two tangents keep their order whichever of
            // the pair the point is stored as. A tangent to the circle is one to its antipodes too.
            let p = vec(positions, point)?;
            let p = toward(ring.center, p).unwrap_or(p);
            let e1 = perpendicular_part(ring.center, p)?;
            let e2 = p.cross(e1);
            let ratio = ring.rho.sin() / ring.center.dot(e1);
            if ratio.is_nan() || ratio > 1.0 + RELATIVE_TOLERANCE {
                return None;
            }
            let phi = ratio.min(1.0).acos();
            let sign = if *which == 0 { 1.0 } else { -1.0 };
            let n = e1.scale(phi.cos()).add(e2.scale(sign * phi.sin()));
            Some(SCurve::whole(unit(n)?, p))
        }
        ObjectKind::TangentAt { point } => {
            let ObjectKind::PointOn { curve, .. } = &index.get(point)?.kind else {
                return None;
            };
            let p = vec(positions, point)?;
            if let Some(conic) = sconic(index, *curve, positions, true) {
                let ObjectKind::PointOn { parameter, .. } = &index.get(point)?.kind else {
                    return None;
                };
                return Some(SCurve::whole(conic.tangent(*parameter)?, p));
            }
            match scircle(index, *curve, positions) {
                Some(ring) => {
                    let p = toward(ring.center, p).unwrap_or(p);
                    Some(SCurve::whole(perpendicular_part(ring.center, p)?, p))
                }
                None => {
                    if let Some(arc) = earc(index, *curve, positions) {
                        let p = toward(arc.circle.center, p).unwrap_or(p);
                        return Some(SCurve::whole(perpendicular_part(arc.circle.center, p)?, p));
                    }
                    let mut whole = scurve(index, *curve, positions)?;
                    whole.arc = None;
                    Some(whole)
                }
            }
        }
        _ => None,
    }
}

/// An arc of the elliptic plane: the circle, and how far it runs anticlockwise about the centre from its
/// parameter 0 (the start point) towards the end point. Both points are taken on the side of the centre.
#[derive(Clone, Copy)]
struct EArc {
    circle: SCircle,
    sweep: f64,
}

impl EArc {
    fn length(&self) -> f64 {
        self.circle.rho.sin() * self.sweep
    }

    fn area(&self) -> f64 {
        (1.0 - self.circle.rho.cos()) * self.sweep
    }

    /// The pieces of the arc on either side of the equator.
    fn pieces(&self) -> Vec<(f64, f64, f64)> {
        let c = self.circle;
        let (sin, cos) = c.rho.sin_cos();
        let v = c.center.cross(c.u);
        let cuts = crossings(c.center.z * cos, sin * c.u.z, sin * v.z, 0.0, self.sweep);
        pieces(&|t| c.point_at(t), 0.0, self.sweep, &cuts)
    }

    /// The corners of the sector: the centre, then the arc in small steps, for its outline and its fill.
    fn sector_corners(&self) -> Vec<Vec3> {
        let n = ((self.sweep / TAU) * 96.0).ceil().max(4.0) as usize;
        std::iter::once(self.circle.center)
            .chain((0..=n).map(|i| self.circle.point_at(self.sweep * i as f64 / n as f64)))
            .collect()
    }
}

fn earc(index: &Index, id: ObjectId, positions: &Positions) -> Option<EArc> {
    let (ObjectKind::Arc { center, start, end } | ObjectKind::Sector { center, start, end }) =
        &index.get(&id)?.kind
    else {
        return None;
    };
    let c = vec(positions, center)?;
    let s = toward(c, vec(positions, start)?)?;
    let e = toward(c, vec(positions, end)?)?;
    let circle = ring(c, angle_between(c, s), Some(s))?;
    let toward_end = perpendicular_part(e, c)?;
    let sweep = toward_end
        .dot(c.cross(circle.u))
        .atan2(toward_end.dot(circle.u))
        .rem_euclid(TAU);
    Some(EArc {
        circle,
        sweep: if sweep <= PARAMETER_TOLERANCE {
            TAU
        } else {
            sweep
        },
    })
}

/// A circle of the elliptic plane has a radius under a right angle: at a right angle it is a line.
fn ring(center: Vec3, rho: f64, towards: Option<Vec3>) -> Option<SCircle> {
    if rho >= FRAC_PI_2 - EDGE {
        return None;
    }
    SCircle::new(center, rho, towards)
}

fn scircle(index: &Index, id: ObjectId, positions: &Positions) -> Option<SCircle> {
    match &index.get(&id)?.kind {
        ObjectKind::Circle { center, through } => {
            let c = vec(positions, center)?;
            let p = toward(c, vec(positions, through)?)?;
            ring(c, angle_between(c, p), Some(p))
        }
        ObjectKind::CircleRadius { center, radius } => ring(vec(positions, center)?, *radius, None),
        ObjectKind::CircleCompass { center, a, b } => ring(
            vec(positions, center)?,
            distance(vec(positions, a)?, vec(positions, b)?),
            None,
        ),
        ObjectKind::CircleThroughThree { a, b, c } => {
            let (a, b, c) = (vec(positions, a)?, vec(positions, b)?, vec(positions, c)?);
            // Each of the other two points may be taken as either of its sphere points, which gives four
            // circles through the three: the smallest one is meant.
            let mut best: Option<(f64, Vec3)> = None;
            for (sb, sc) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let (b, c) = (b.scale(sb), c.scale(sc));
                let Some(normal) = unit(b.sub(a).cross(c.sub(a))) else {
                    continue;
                };
                let normal = if normal.dot(a) < 0.0 {
                    normal.scale(-1.0)
                } else {
                    normal
                };
                let rho = normal.dot(a).clamp(-1.0, 1.0).acos();
                if !best.is_some_and(|(least, _)| rho >= least - EDGE) {
                    best = Some((rho, normal));
                }
            }
            let (rho, normal) = best?;
            ring(normal, rho, Some(a))
        }
        _ => None,
    }
}

fn shape(index: &Index, id: ObjectId, positions: &Positions) -> Option<Shape> {
    scurve(index, id, positions)
        .map(Shape::Curve)
        .or_else(|| scircle(index, id, positions).map(Shape::Circle))
}

/// A shape that can be met: a line, segment, circle, … or the arc of an `Arc` or `Sector`, which is its circle
/// with the sweep it keeps from parameter 0.
type Reach = (Shape, Option<f64>);

fn reach(index: &Index, id: ObjectId, positions: &Positions) -> Option<Reach> {
    shape(index, id, positions)
        .map(|s| (s, None))
        .or_else(|| earc(index, id, positions).map(|a| (Shape::Circle(a.circle), Some(a.sweep))))
}

impl EArc {
    /// The parameter of the point `p` stands for (taken on the side of the centre), from 0 up to a turn.
    fn turn_of(&self, p: Vec3) -> f64 {
        let c = self.circle;
        let q = if p.dot(c.center) < 0.0 {
            p.scale(-1.0)
        } else {
            p
        };
        c.parameter(q).rem_euclid(TAU)
    }

    fn holds(&self, p: Vec3) -> bool {
        sweep_holds(self.sweep, self.turn_of(p))
    }

    /// The parameter on the arc nearest to the point `p` stands for: its own, or the nearer end.
    fn nearest(&self, p: Vec3) -> f64 {
        sweep_nearest(self.sweep, self.turn_of(p))
    }
}

/// Whether the point `p` stands for lies on the shape, which is known to pass through its great circle.
fn reaches((shape, sweep): Reach, p: Vec3) -> bool {
    match shape {
        Shape::Curve(c) => {
            c.contains_parameter(c.parameter(p)) || c.contains_parameter(c.parameter(p.scale(-1.0)))
        }
        Shape::Circle(circle) => sweep.is_none_or(|sweep| EArc { circle, sweep }.holds(p)),
    }
}

/// The `which`-th common point of two shapes. Two lines meet once, a line and a circle in up to two points,
/// and two circles in up to four: a circle of the plane is a circle of the sphere together with its antipodes.
fn meeting(first: Reach, second: Reach, which: u8) -> Option<Vec3> {
    let whole = |s: Shape| match s {
        Shape::Curve(mut c) => {
            c.arc = None;
            Shape::Curve(c)
        }
        circle => circle,
    };
    let p = match (first.0, second.0) {
        (Shape::Curve(a), Shape::Curve(b)) => {
            (which == 0).then_some(())?;
            unit(a.n.cross(b.n))?
        }
        (Shape::Circle(a), Shape::Circle(mut b)) => {
            (which < 4).then_some(())?;
            if which >= 2 {
                b.center = b.center.scale(-1.0);
            }
            meet(Shape::Circle(a), Shape::Circle(b), which % 2)?
        }
        _ => {
            (which < 2).then_some(())?;
            meet(whole(first.0), whole(second.0), which)?
        }
    };
    (reaches(first, p) && reaches(second, p)).then(|| canon(p))
}

/// The `which`-th point where a conic meets a line, a circle or another conic: in order along the line or
/// circle, or along the first conic when both are conics. A circle here is a circle of the sphere with its antipodes.
fn conic_meeting(
    index: &Index,
    first: ObjectId,
    second: ObjectId,
    positions: &Positions,
    which: u8,
) -> Option<Vec3> {
    let (conic, other) = match sconic(index, first, positions, true) {
        Some(conic) => (conic, second),
        None => (sconic(index, second, positions, true)?, first),
    };
    let found = if let Some(second) = sconic(index, other, positions, true) {
        meet_conics(&conic, &second)
    } else {
        match reach(index, other, positions)? {
            // Half of a great circle is the whole line here; a segment is its own arc.
            (Shape::Curve(c), _) => {
                let (from, to) = if c.arc.is_some() {
                    c.range()
                } else {
                    (0.0, PI)
                };
                meet_path(&|t| c.point_at(t), from, to, &conic)
            }
            // The circle of the sphere stands for its antipodes too.
            // An arc keeps its own sweep.
            (Shape::Circle(c), sweep) => {
                meet_path(&|t| c.point_at(t), 0.0, sweep.unwrap_or(TAU), &conic)
            }
        }
    };
    found.get(usize::from(which)).map(|p| canon(*p))
}

fn on_curve(index: &Index, curve: ObjectId, positions: &Positions, parameter: f64) -> Option<Vec3> {
    if let Some(conic) = sconic(index, curve, positions, true) {
        return conic.point(parameter);
    }
    if let Some(c) = scurve(index, curve, positions) {
        return Some(c.point_at(c.clamp(parameter)));
    }
    if let Some(arc) = earc(index, curve, positions) {
        return Some(arc.circle.point_at(parameter.clamp(0.0, arc.sweep)));
    }
    Some(scircle(index, curve, positions)?.point_at(parameter))
}

// ---------------------------------------------------------------------------------------------
// Polygons and angles
// ---------------------------------------------------------------------------------------------

/// The corners of a polygon on the sphere, each side the shorter way from the one before. `None` when a side
/// has no shorter way, and when the outline returns to the antipode of where it began: a loop like that does
/// not bound a region.
fn polygon(positions: &Positions, vertices: &[ObjectId]) -> Option<Vec<Vec3>> {
    let mut corners: Vec<Vec3> = Vec::with_capacity(vertices.len());
    for id in vertices {
        let v = vec(positions, id)?;
        let next = match corners.last() {
            Some(previous) => toward(*previous, v)?,
            None => v,
        };
        corners.push(next);
    }
    let (first, last) = (*corners.first()?, *corners.last()?);
    (corners.len() >= 3 && last.dot(first) > EDGE).then_some(corners)
}

/// Vertex of an angle object and the directions (in the plane) of its two arms there.
fn angle_at(index: &Index, positions: &Positions, kind: &ObjectKind) -> Option<(Vec2, f64, f64)> {
    let (v, ta, tb) = match kind {
        ObjectKind::Angle { a, vertex, b, .. } => {
            let v = vec(positions, vertex)?;
            (
                v,
                perpendicular_part(toward(v, vec(positions, a)?)?, v)?,
                perpendicular_part(toward(v, vec(positions, b)?)?, v)?,
            )
        }
        ObjectKind::LineAngle { first, second } => {
            let (f, s) = (
                scurve(index, *first, positions)?,
                scurve(index, *second, positions)?,
            );
            let v = canon(unit(f.n.cross(s.n))?);
            (v, unit(f.n.cross(v))?, unit(s.n.cross(v))?)
        }
        _ => return None,
    };
    Some((to_plane(v)?, plane_heading(v, ta)?, plane_heading(v, tb)?))
}

// ---------------------------------------------------------------------------------------------
// Outlines
// ---------------------------------------------------------------------------------------------

/// The parameters inside `(from, to)` where `k + a cos t + b sin t` is zero: where a curve of the sphere
/// crosses the equator.
fn crossings(k: f64, a: f64, b: f64, from: f64, to: f64) -> Vec<f64> {
    let reach = a.hypot(b);
    if reach <= k.abs() + EDGE {
        return Vec::new();
    }
    let middle = b.atan2(a);
    let half = (-k / reach).clamp(-1.0, 1.0).acos();
    let mut found: Vec<f64> = [middle - half, middle + half]
        .into_iter()
        .map(|t| from + (t - from).rem_euclid(TAU))
        .filter(|t| *t > from + PARAMETER_TOLERANCE && *t < to - PARAMETER_TOLERANCE)
        .collect();
    found.sort_by(f64::total_cmp);
    found
}

/// A curve of the sphere cut into the pieces `(from, to, sign)` on one side of the equator each: a piece is
/// drawn as it is (`sign` 1) or as its antipodes (-1), so that all of them lie in the northern hemisphere.
fn pieces(f: &dyn Fn(f64) -> Vec3, from: f64, to: f64, cuts: &[f64]) -> Vec<(f64, f64, f64)> {
    let mut marks = vec![from];
    marks.extend_from_slice(cuts);
    marks.push(to);
    marks
        .windows(2)
        .filter(|w| w[1] - w[0] > PARAMETER_TOLERANCE)
        .map(|w| {
            let south = f((w[0] + w[1]) / 2.0).z < -EDGE;
            (w[0], w[1], if south { -1.0 } else { 1.0 })
        })
        .collect()
}

/// The pieces of a line (the half of its great circle in the northern hemisphere), or of a segment.
fn curve_pieces(curve: &SCurve) -> Vec<(f64, f64, f64)> {
    let f = |t: f64| curve.point_at(t);
    let (u, v) = (curve.u.z, curve.n.cross(curve.u).z);
    match curve.arc {
        Some((start, sweep)) => {
            let cuts = crossings(0.0, u, v, start, start + sweep);
            pieces(&f, start, start + sweep, &cuts)
        }
        // The line along the rim is drawn all the way round.
        None if u.hypot(v) <= EDGE => vec![(0.0, TAU, 1.0)],
        // North of the equator from here for half a turn.
        None => {
            let start = (-u).atan2(v);
            vec![(start, start + PI, 1.0)]
        }
    }
}

fn circle_pieces(circle: &SCircle) -> Vec<(f64, f64, f64)> {
    let f = |t: f64| circle.point_at(t);
    let (sin, cos) = circle.rho.sin_cos();
    let v = circle.center.cross(circle.u);
    let cuts = crossings(circle.center.z * cos, sin * circle.u.z, sin * v.z, 0.0, TAU);
    match cuts.split_first() {
        // Start at a crossing, so that no piece is cut where the circle's own count begins.
        Some((first, rest)) => pieces(&f, *first, first + TAU, rest),
        None => pieces(&f, 0.0, TAU, &[]),
    }
}

fn is_conic(kind: &ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Ellipse { .. }
            | ObjectKind::Hyperbola { .. }
            | ObjectKind::Parabola { .. }
            | ObjectKind::ConicFive { .. }
    )
}

/// The conic `id` with each run of angles along a branch it is defined in, cut at the equator into the pieces
/// `(from, to, sign)` on one side of it each: `(conic, [(branch, pieces)])`.
#[allow(clippy::type_complexity)]
fn conic_pieces(
    index: &Index,
    id: ObjectId,
    positions: &Positions,
) -> Option<(SConic, Vec<(usize, Vec<(f64, f64, f64)>)>)> {
    let conic = sconic(index, id, positions, true)?;
    let runs = conic
        .runs()
        .into_iter()
        .map(|(k, from, to)| {
            let cuts = conic.crossings_on(k, from, to, &|p| p.z);
            (k, pieces(&|t| conic.at_or_end(k, t), from, to, &cuts))
        })
        .collect();
    Some((conic, runs))
}

/// `[x, y, ...]` of the pieces of the curve `f`, NaN between two of them.
fn draw(f: &dyn Fn(f64) -> Vec3, pieces: &[(f64, f64, f64)], ppu: f64, tol: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for &(from, to, sign) in pieces {
        if !out.is_empty() {
            out.extend([f64::NAN, f64::NAN]);
        }
        tessellate(&|t| flat(f(t).scale(sign)), from, to, ppu, tol, &mut out);
    }
    out
}

/// The disk picture of the region the spherical polygon `corners` bounds, as closed rings: its part in the
/// northern hemisphere and the antipodes of its part in the southern one. Where a ring runs along the rim it is
/// marked ([`PEN_UP`], [`PEN_DOWN`]).
fn region(corners: &[Vec3], ppu: f64, tol: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for sign in [1.0, -1.0] {
        let side: Vec<Vec3> = corners.iter().map(|c| c.scale(sign)).collect();
        if !side.iter().any(|v| v.z > EDGE) {
            continue;
        }
        // The corners that are north, and where the sides cross the equator: each with whether the outline goes
        // on from it along the rim.
        let mut ring: Vec<(Vec3, bool)> = Vec::new();
        for (i, a) in side.iter().enumerate() {
            let b = side[(i + 1) % side.len()];
            let (here, there) = (a.z >= -EDGE, b.z >= -EDGE);
            if here {
                ring.push((*a, false));
            }
            if here != there {
                let cross = a.scale(b.z.abs()).add(b.scale(a.z.abs()));
                if let Some(x) = unit(Vec3::new(cross.x, cross.y, 0.0)) {
                    ring.push((x, here));
                }
            }
        }
        if ring.len() < 3 {
            continue;
        }
        if !out.is_empty() {
            out.extend([f64::NAN, RING]);
        }
        let start = flat(ring[0].0);
        out.extend([start.x, start.y]);
        for (i, &(a, rim)) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()].0;
            if rim {
                out.extend([f64::NAN, PEN_UP]);
                let from = a.y.atan2(a.x);
                let turn = (b.y.atan2(b.x) - from + PI).rem_euclid(TAU) - PI;
                let steps = (turn.abs() / 0.03).ceil().max(1.0) as u32;
                for k in 1..=steps {
                    let angle = from + turn * f64::from(k) / f64::from(steps);
                    out.extend([angle.cos(), angle.sin()]);
                }
                out.extend([f64::NAN, PEN_DOWN]);
            } else if let Some(mut curve) = through(a, b) {
                let sweep = angle_between(a, b);
                curve.arc = Some((0.0, sweep));
                let mut run = Vec::new();
                tessellate(&|t| flat(curve.point_at(t)), 0.0, sweep, ppu, tol, &mut run);
                out.extend(run.iter().skip(2));
            } else {
                let end = flat(b);
                out.extend([end.x, end.y]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The Construction
// ---------------------------------------------------------------------------------------------

impl Construction {
    pub(crate) fn is_elliptic(&self) -> bool {
        self.geometry.family == GeometryFamily::Elliptic
    }

    /// An empty elliptic document: the sphere with opposite points counted as one.
    pub fn new_elliptic() -> Self {
        let mut c = Self::new();
        c.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Elliptic);
        c
    }

    pub(crate) fn elliptic_kind_supported(kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Midpoint { .. }
                | ObjectKind::Center { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Reflect { .. }
                | ObjectKind::Rotate { .. }
                | ObjectKind::Offset { .. }
                | ObjectKind::TriangleCentre { .. }
                | ObjectKind::Text { .. }
                | ObjectKind::Ellipse { .. }
                | ObjectKind::Hyperbola { .. }
                | ObjectKind::Parabola { .. }
                | ObjectKind::ConicFive { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Measure { .. }
                | ObjectKind::Pole { .. }
                | ObjectKind::Polar { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Arc { .. }
                | ObjectKind::Sector { .. }
                | ObjectKind::Locus { .. }
        )
    }

    pub(crate) fn validate_elliptic(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in elliptic geometry"
            )))
        };
        if !self
            .constraints
            .iter()
            .all(|c| c.applies_in(GeometryFamily::Elliptic))
        {
            return unsupported("some of these constraints");
        }
        if !self.space.is_empty() || !self.solids.is_empty() {
            return unsupported("3D objects");
        }
        if !self
            .objects
            .iter()
            .all(|o| Self::elliptic_kind_supported(&o.kind))
        {
            return unsupported("some of these objects");
        }
        Ok(())
    }

    /// The disk position of every defined point, in ID order.
    pub(crate) fn elliptic_positions(&self) -> Positions {
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: Positions = HashMap::new();
        for object in ordered {
            if let ObjectKind::Point { position } = &object.kind {
                if position.is_finite() {
                    positions.insert(object.id, wrap(*position));
                }
                continue;
            }
            let at = |id: &ObjectId| vec(&positions, id);
            let found: Option<Vec3> = match &object.kind {
                ObjectKind::Midpoint { a, b } => match (at(a), at(b)) {
                    (Some(a), Some(b)) => toward(a, b).and_then(|b| unit(a.add(b))),
                    _ => None,
                },
                ObjectKind::Center { of } => scircle(&index, *of, &positions).map(|c| c.center),
                ObjectKind::Pole { of } => scurve(&index, *of, &positions).map(|c| c.n),
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    ..
                } => match (
                    reach(&index, *first, &positions),
                    reach(&index, *second, &positions),
                ) {
                    (Some(a), Some(b)) => meeting(a, b, *which),
                    _ => conic_meeting(&index, *first, *second, &positions, *which),
                },
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => on_curve(&index, *curve, &positions, *parameter),
                ObjectKind::Reflect { point, mirror } => {
                    match (at(point), scurve(&index, *mirror, &positions)) {
                        (Some(p), Some(m)) => Some(p.sub(m.n.scale(2.0 * p.dot(m.n)))),
                        _ => None,
                    }
                }
                ObjectKind::Rotate {
                    point,
                    center,
                    degrees,
                } => match (at(point), at(center)) {
                    (Some(p), Some(c)) => Some(rotated(p, c, degrees.to_radians())),
                    _ => None,
                },
                ObjectKind::TriangleCentre { a, b, c, centre } => match (at(a), at(b), at(c)) {
                    // The sides are the shorter arcs: take each corner on the same side of the first.
                    (Some(a), Some(b), Some(c)) => toward(a, b)
                        .zip(toward(a, c))
                        .and_then(|(b, c)| triangle_centre(*centre, a, b, c)),
                    _ => None,
                },
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => at(from).and_then(|v| {
                    let t = plane_tangent(v, degrees.to_radians())?;
                    Some(v.scale(length.cos()).add(t.scale(length.sin())))
                }),
                _ => None,
            };
            if let Some(image) = found.map(|v| flat(canon(v))).filter(|p| p.is_finite()) {
                positions.insert(object.id, image);
            }
        }
        positions
    }

    fn elliptic_parts(&self) -> (Positions, Index<'_>) {
        (
            self.elliptic_positions(),
            self.objects.iter().map(|o| (o.id, o)).collect(),
        )
    }

    pub(crate) fn elliptic_curve_defined(&self, id: ObjectId) -> bool {
        let (positions, index) = self.elliptic_parts();
        scurve(&index, id, &positions).is_some()
    }

    /// Whether the geometry of the object `id` exists with the current points. Other kinds always do.
    pub(crate) fn elliptic_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        // What has no meaning here is never made.
        if !Self::elliptic_kind_supported(&object.kind) {
            return false;
        }
        let (positions, index) = self.elliptic_parts();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::PerpendicularBisector { .. }
            | ObjectKind::AngleBisector { .. }
            | ObjectKind::Polar { .. }
            | ObjectKind::Tangent { .. }
            | ObjectKind::TangentAt { .. } => scurve(&index, id, &positions).is_some(),
            ObjectKind::Arc { .. } | ObjectKind::Sector { .. } => {
                earc(&index, id, &positions).is_some()
            }
            ObjectKind::Circle { .. }
            | ObjectKind::CircleRadius { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::CircleThroughThree { .. } => scircle(&index, id, &positions).is_some(),
            ObjectKind::Polygon { vertices } => polygon(&positions, vertices)
                .and_then(|p| polygon_metrics(&p))
                .is_some(),
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                angle_at(&index, &positions, &object.kind).is_some()
            }
            ObjectKind::Ellipse { .. }
            | ObjectKind::Hyperbola { .. }
            | ObjectKind::Parabola { .. }
            | ObjectKind::ConicFive { .. } => {
                sconic(&index, id, &positions, true).is_some_and(|c| c.exists())
            }
            _ => true,
        }
    }

    pub(crate) fn elliptic_curves_meet(
        &self,
        first: ObjectId,
        second: ObjectId,
        which: u8,
    ) -> bool {
        let (positions, index) = self.elliptic_parts();
        match (
            reach(&index, first, &positions),
            reach(&index, second, &positions),
        ) {
            (Some(a), Some(b)) => meeting(a, b, which).is_some(),
            _ => conic_meeting(&index, first, second, &positions, which).is_some(),
        }
    }

    /// The parameter of the point of `curve` nearest to `near`: where a point placed or dragged there goes.
    pub(crate) fn elliptic_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let (positions, index) = self.elliptic_parts();
        let p = from_plane(wrap(near))?.vector();
        if let Some(conic) = sconic(&index, curve, &positions, true) {
            return conic.project(p, true);
        }
        if let Some(c) = scurve(&index, curve, &positions) {
            let (s, t) = (c.clamp(c.parameter(p)), c.clamp(c.parameter(p.scale(-1.0))));
            let first = c.point_at(s).dot(p);
            let second = c.point_at(t).dot(p.scale(-1.0));
            return Some(if first >= second { s } else { t });
        }
        if let Some(arc) = earc(&index, curve, &positions) {
            return Some(arc.nearest(p));
        }
        let c = scircle(&index, curve, &positions)?;
        Some(c.parameter(if p.dot(c.center) < 0.0 {
            p.scale(-1.0)
        } else {
            p
        }))
    }

    pub(crate) fn elliptic_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let (positions, index) = self.elliptic_parts();
        if let Some(curve) = scurve(&index, id, &positions) {
            return Some(curve.range());
        }
        if let Some(conic) = sconic(&index, id, &positions, true) {
            return Some((0.0, conic.branches() as f64 * TAU));
        }
        if let Some(arc) = earc(&index, id, &positions) {
            return Some((0.0, arc.sweep));
        }
        scircle(&index, id, &positions).map(|_| (0.0, TAU))
    }

    /// The place in the disk of the point of the sphere in direction `(x, y, z)`: a click on either hemisphere.
    pub fn elliptic_click_to_plane(x: f64, y: f64, z: f64) -> Option<(f64, f64)> {
        let length = (x * x + y * y + z * z).sqrt();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        let p = flat(canon(Vec3::new(x / length, y / length, z / length)));
        Some((p.x, p.y))
    }

    /// Every angle as `(id, vertex, first, sweep)`: the arm towards the first point leaves at `first` radians
    /// and the angle opens anticlockwise by `sweep`, as in the plane (the map is conformal).
    pub fn elliptic_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64)> {
        let (positions, index) = self.elliptic_parts();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, first, second) = angle_at(&index, &positions, &o.kind)?;
                let (first, sweep) = o.kind.arc(first, second);
                Some((o.id, vertex, first, sweep))
            })
            .collect()
    }

    /// Every line, segment, circle and polygon as a polyline `(id, [x0, y0, ...])` of the disk, NaN between
    /// two pieces.
    pub fn elliptic_curves(&self, ppu: f64, tol: f64) -> Vec<(ObjectId, Vec<f64>)> {
        let (positions, index) = self.elliptic_parts();
        self.objects
            .iter()
            .filter_map(|object| {
                let points = if let ObjectKind::Polygon { vertices } = &object.kind {
                    region(&polygon(&positions, vertices)?, ppu, tol)
                } else if let ObjectKind::Sector { .. } = &object.kind {
                    region(
                        &earc(&index, object.id, &positions)?.sector_corners(),
                        ppu,
                        tol,
                    )
                } else if let ObjectKind::Arc { .. } = &object.kind {
                    let arc = earc(&index, object.id, &positions)?;
                    draw(&|t| arc.circle.point_at(t), &arc.pieces(), ppu, tol)
                } else if is_conic(&object.kind) {
                    let (conic, runs) = conic_pieces(&index, object.id, &positions)?;
                    let mut out = Vec::new();
                    for (k, pieces) in runs {
                        let drawn = draw(&|t| conic.at_or_end(k, t), &pieces, ppu, tol);
                        if !out.is_empty() && !drawn.is_empty() {
                            out.extend([f64::NAN, f64::NAN]);
                        }
                        out.extend(drawn);
                    }
                    out
                } else {
                    match shape(&index, object.id, &positions)? {
                        Shape::Curve(c) => draw(&|t| c.point_at(t), &curve_pieces(&c), ppu, tol),
                        Shape::Circle(c) => draw(&|t| c.point_at(t), &circle_pieces(&c), ppu, tol),
                    }
                };
                (points.len() >= 4).then_some((object.id, points))
            })
            .collect()
    }

    /// Polyline of the line or segment through two loose disk points, for the rubber band of a line tool.
    pub fn elliptic_preview(a: Vec2, b: Vec2, segment: bool, ppu: f64, tol: f64) -> Vec<f64> {
        let (Some(a), Some(b)) = (from_plane(wrap(a)), from_plane(wrap(b))) else {
            return Vec::new();
        };
        let (a, mut b) = (a.vector(), b.vector());
        if segment {
            let Some(near) = toward(a, b) else {
                return Vec::new();
            };
            b = near;
        }
        let Some(mut curve) = through(a, b) else {
            return Vec::new();
        };
        if segment {
            curve.arc = Some((0.0, angle_between(a, b)));
        }
        draw(&|t| curve.point_at(t), &curve_pieces(&curve), ppu, tol)
    }

    /// Polyline of the circle about `center` through `through`, for the rubber band of a circle tool.
    pub fn elliptic_circle_preview(center: Vec2, through: Vec2, ppu: f64, tol: f64) -> Vec<f64> {
        let (Some(c), Some(p)) = (from_plane(wrap(center)), from_plane(wrap(through))) else {
            return Vec::new();
        };
        let c = c.vector();
        let Some(circle) =
            toward(c, p.vector()).and_then(|p| ring(c, angle_between(c, p), Some(p)))
        else {
            return Vec::new();
        };
        draw(&|t| circle.point_at(t), &circle_pieces(&circle), ppu, tol)
    }

    /// Current value and label position of every measurement. Lengths and radii are angles in radians on the
    /// unit sphere and areas are in steradians. A dimension line goes over the rim with its segment.
    pub(crate) fn elliptic_measurements(&self, pixels_per_unit: f64) -> Vec<Measurement> {
        let offset = DIMENSION_OFFSET_PX / pixels_per_unit.max(f64::MIN_POSITIVE);
        let (positions, index) = self.elliptic_parts();
        let place = |v: Vec3| flat(canon(v));
        let middle = |a: Vec3, b: Vec3| {
            let b = if a.dot(b) < 0.0 { b.scale(-1.0) } else { b };
            unit(a.add(b)).unwrap_or(a)
        };
        let mut out = Vec::new();
        for object in &self.objects {
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let target = targets[0];
            let kind = index.get(&target).map(|o| &o.kind);
            let circle = scircle(&index, target, &positions);
            let arc = earc(&index, target, &positions);
            let corners = match kind {
                Some(ObjectKind::Polygon { vertices }) => polygon(&positions, vertices),
                _ => None,
            };
            let centre_of = |corners: &[Vec3]| {
                let sum = corners
                    .iter()
                    .fold(Vec3::new(0.0, 0.0, 0.0), |sum, c| sum.add(*c));
                unit(sum).map(place)
            };
            let mut dimension = None;
            let mut between = |a: Option<Vec3>, b: Option<Vec3>| match (a, b) {
                (Some(a), Some(b)) => {
                    dimension = toward(a, b)
                        .and_then(|b| spherical_dimension(a, b, offset, true))
                        .map(|mut d| {
                            d.line = wrapped(&d.line);
                            d.feet = d.feet.map(|foot| wrapped(&foot));
                            d.middle = wrap(d.middle);
                            d
                        });
                    (Some(distance(a, b)), Some(place(middle(a, b))))
                }
                _ => (None, None),
            };
            let (value, anchor): (Option<f64>, Option<Vec2>) = match quantity {
                Quantity::Distance => {
                    between(vec(&positions, &targets[0]), vec(&positions, &targets[1]))
                }
                Quantity::Length => match (kind, &circle) {
                    (Some(ObjectKind::Segment { start, end }), _)
                        if scurve(&index, target, &positions).is_some() =>
                    {
                        between(vec(&positions, start), vec(&positions, end))
                    }
                    (_, Some(c)) => (Some(TAU * c.rho.sin()), Some(place(c.point_at(FRAC_PI_2)))),
                    _ => match &arc {
                        Some(a) => (
                            Some(a.length()),
                            Some(place(a.circle.point_at(a.sweep / 2.0))),
                        ),
                        None => (None, None),
                    },
                },
                Quantity::Perimeter => match &corners {
                    Some(corners) => (
                        polygon_metrics(corners).map(|(perimeter, _)| perimeter),
                        centre_of(corners),
                    ),
                    None => (None, None),
                },
                Quantity::Area => match (&corners, &circle) {
                    (Some(corners), _) => (
                        polygon_metrics(corners).map(|(_, area)| area),
                        centre_of(corners),
                    ),
                    (_, Some(c)) => (Some(TAU * (1.0 - c.rho.cos())), Some(place(c.center))),
                    _ => match (&arc, kind) {
                        (Some(a), Some(ObjectKind::Sector { .. })) => (
                            Some(a.area()),
                            unit(a.circle.center.add(a.circle.point_at(a.sweep / 2.0))).map(place),
                        ),
                        _ => (None, None),
                    },
                },
                Quantity::Radius => match &circle {
                    Some(c) => (Some(c.rho), Some(place(middle(c.center, c.point_at(0.0))))),
                    None => (None, None),
                },
                Quantity::Slope
                | Quantity::CrossRatio
                | Quantity::ParallelAngle
                | Quantity::Corner
                | Quantity::Turn
                | Quantity::Redshift
                | Quantity::Dot
                | Quantity::Quadrance
                | Quantity::Ratio => (None, None),
            };
            let anchor = dimension
                .as_ref()
                .map(|d: &crate::measure::Dimension| d.middle)
                .or(anchor);
            out.push(Measurement {
                id: object.id,
                value: value.filter(|v| !v.is_nan()),
                anchor: anchor.unwrap_or(Vec2::ZERO),
                dimension,
            });
        }
        out
    }

    /// The elliptic document as 3D items on the closed northern hemisphere, whose rim is glued to itself: a point
    /// of the rim is shown at both ends of its diameter. It is a view; objects are built with the point under the
    /// pointer, on either hemisphere.
    pub fn elliptic_items(&self) -> Vec<Item> {
        let (positions, index) = self.elliptic_parts();
        let steps = |from: f64, to: f64, f: &dyn Fn(f64) -> Vec3| -> Vec<Vec3> {
            let n = (((to - from).abs() / TAU) * 180.0).ceil().max(2.0) as usize;
            (0..=n)
                .map(|i| f(from + (to - from) * i as f64 / n as f64))
                .collect()
        };
        let on = |f: &dyn Fn(f64) -> Vec3, pieces: Vec<(f64, f64, f64)>| -> Vec<Vec<Vec3>> {
            pieces
                .into_iter()
                .map(|(from, to, sign)| steps(from, to, &|t| f(t).scale(sign)))
                .collect()
        };
        let mut out = Vec::new();
        let mut graticule = Vec::new();
        for k in 0..12 {
            let lon = TAU * k as f64 / 12.0;
            graticule.push(steps(0.0, FRAC_PI_2, &|t| {
                Vec3::new(lon.cos() * t.cos(), lon.sin() * t.cos(), t.sin())
            }));
        }
        for k in [1.0, 2.0] {
            let lat: f64 = FRAC_PI_2 * k / 3.0;
            graticule.push(steps(0.0, TAU, &|t| {
                Vec3::new(lat.cos() * t.cos(), lat.cos() * t.sin(), lat.sin())
            }));
        }
        let mut grid = Item::polyline(None, graticule);
        grid.opacity = 0.22;
        grid.color = Some("#8aa0b8".into());
        out.push(grid);
        let mut rim = Item::polyline(
            Some("glued rim".into()),
            vec![steps(0.0, TAU, &|t| Vec3::new(t.cos(), t.sin(), 0.0))],
        );
        rim.opacity = 0.45;
        rim.color = Some("#d8e1ee".into());
        out.push(rim);
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            let opacity = object.style.as_ref().and_then(|s| s.opacity);
            let dress = |mut item: Item| {
                item.id = Some(object.id.0);
                item.color = color.clone();
                if let Some(opacity) = opacity {
                    item.opacity = opacity;
                }
                item
            };
            let mut fills = Vec::new();
            let corners = match &object.kind {
                ObjectKind::Polygon { vertices } => polygon(&positions, vertices),
                ObjectKind::Sector { .. } => {
                    earc(&index, object.id, &positions).map(|arc| arc.sector_corners())
                }
                _ => None,
            };
            let runs = if matches!(
                object.kind,
                ObjectKind::Polygon { .. } | ObjectKind::Sector { .. }
            ) {
                corners.map(|corners| {
                    fills = fill_pieces(&corners);
                    let mut runs = Vec::new();
                    for (i, a) in corners.iter().enumerate() {
                        let b = corners[(i + 1) % corners.len()];
                        if let Some(mut side) = through(*a, b) {
                            side.arc = Some((0.0, angle_between(*a, b)));
                            runs.extend(on(&|t| side.point_at(t), curve_pieces(&side)));
                        }
                    }
                    runs
                })
            } else {
                if let ObjectKind::Arc { .. } = &object.kind {
                    earc(&index, object.id, &positions)
                        .map(|arc| on(&|t| arc.circle.point_at(t), arc.pieces()))
                } else if is_conic(&object.kind) {
                    conic_pieces(&index, object.id, &positions).map(|(conic, runs)| {
                        runs.into_iter()
                            .flat_map(|(k, pieces)| on(&|t| conic.at_or_end(k, t), pieces))
                            .collect()
                    })
                } else {
                    shape(&index, object.id, &positions).map(|s| match s {
                        Shape::Curve(c) => on(&|t| c.point_at(t), curve_pieces(&c)),
                        Shape::Circle(c) => on(&|t| c.point_at(t), circle_pieces(&c)),
                    })
                }
            };
            if let Some(runs) = runs {
                out.push(dress(Item::polyline(None, runs)));
            } else if let Some(v) = vec(&positions, &object.id) {
                let mut places = vec![v];
                if v.z.abs() <= EDGE {
                    places.push(v.scale(-1.0));
                }
                for place in places {
                    let mut point = Item::point(Some(format!("P{}", object.id.0)), place);
                    point.label = object.label.clone().or(point.label);
                    out.push(dress(point));
                }
            }
            for piece in fills {
                // A tile south of the equator is shown as its antipodes.
                let south = piece.iter().map(|v| v.z).sum::<f64>() < 0.0;
                let ring = piece
                    .into_iter()
                    .map(|v| if south { v.scale(-1.0) } else { v })
                    .collect();
                let mut tile = Item {
                    id: Some(object.id.0),
                    label: None,
                    hidden: false,
                    color: color.clone(),
                    opacity: 0.16,
                    detail: 0,
                    kind: ItemKind::Polygon { ring },
                };
                if let Some(opacity) = opacity {
                    tile.opacity = opacity * 0.5;
                }
                out.push(tile);
            }
        }
        self.elliptic_measure_items(&index, &mut out);
        out
    }

    fn elliptic_measure_items(&self, index: &Index, out: &mut Vec<Item>) {
        let up = |p: Vec2| from_plane(p).map(|s| s.vector());
        for m in self.elliptic_measurements(100.0) {
            let Some(object) = index.get(&m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, .. } = &object.kind else {
                continue;
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            if let Some(dimension) = &m.dimension {
                let runs: Vec<Vec<Vec3>> = std::iter::once(&dimension.line)
                    .chain(dimension.feet.iter())
                    .flat_map(|path| path.split(|p| !p.is_finite()))
                    .map(|run| run.iter().filter_map(|p| up(*p)).collect::<Vec<_>>())
                    .filter(|run| run.len() > 1)
                    .collect();
                let mut line = Item::polyline(None, runs);
                line.id = Some(m.id.0);
                line.color = color.clone();
                line.opacity = 0.7;
                out.push(line);
            }
            let Some(at) = up(m.anchor) else { continue };
            let text = format!(
                "{} = {}",
                quantity.symbol(),
                m.value.map_or("undefined".into(), measure_number)
            );
            out.push(Item {
                id: Some(m.id.0),
                label: Some(text),
                hidden: false,
                color,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Label {
                    position: at.scale(1.05),
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
    use crate::geometry::GeometryModel;
    use crate::measure::Quantity::{Area, Distance, Length, Radius};

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn tangents_touch_the_circle_and_arcs_measure_their_share_of_it() {
        let mut c = Construction::new_elliptic();
        let (o, r, p) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 0.2, 0.0),
            point(&mut c, 0.0, 0.6),
        );
        let circle = c.add_circle(o, r).unwrap();
        // Two tangents from a point outside, each meeting the circle once.
        for which in 0..2 {
            let t = c.add_tangent(p, circle, which).unwrap();
            let (positions, index) = c.elliptic_parts();
            let line = scurve(&index, t, &positions).unwrap();
            let ring = scircle(&index, circle, &positions).unwrap();
            // A great circle touches the circle where its distance from the centre is the radius.
            let reach = line.n.dot(ring.center).abs().asin();
            assert!((reach - ring.rho).abs() < 1e-9, "{reach} {}", ring.rho);
        }
        // From inside there is none.
        assert!(c.add_tangent(o, circle, 0).is_err());
        // A quarter arc and sector: the length and area are a quarter of the circle's.
        let q = point(&mut c, 0.0, 0.2);
        let arc = c.add_arc(o, r, q).unwrap();
        let sector = c.add_sector(o, r, q).unwrap();
        let (whole_length, whole_area) = (
            c.add_measure(Length, vec![circle]).unwrap(),
            c.add_measure(Area, vec![circle]).unwrap(),
        );
        let (length, area) = (
            c.add_measure(Length, vec![arc]).unwrap(),
            c.add_measure(Area, vec![sector]).unwrap(),
        );
        let ratio = |a, b| value(&c, a).unwrap() / value(&c, b).unwrap();
        assert!((ratio(length, whole_length) - 0.25).abs() < 1e-9);
        assert!((ratio(area, whole_area) - 0.25).abs() < 1e-9);
        let curves = c.elliptic_curves(100.0, 0.25);
        assert!(curves.iter().any(|(id, run)| *id == arc && run.len() > 8));
        assert!(curves
            .iter()
            .any(|(id, run)| *id == sector && run.len() > 8));
        assert!(c.elliptic_items().iter().any(|i| i.id == Some(sector.0)));
        // A tangent at a point on the circle.
        let on = c.add_point_on(circle, Vec2::new(-0.2, 0.0)).unwrap();
        assert!(c.add_tangent_at(on).is_ok());
    }

    #[test]
    fn points_lie_on_arcs_and_arcs_meet_only_where_they_run() {
        let mut c = Construction::new_elliptic();
        let (o, r, q) = (
            point(&mut c, 0.0, 0.0),
            point(&mut c, 0.2, 0.0),
            point(&mut c, 0.0, 0.2),
        );
        // A quarter of the circle, anticlockwise from r to q.
        let arc = c.add_arc(o, r, q).unwrap();
        let at = |c: &Construction, id: ObjectId| c.elliptic_positions()[&id];
        let radius = |p: Vec2| p.x.hypot(p.y);
        // A point placed off the arc's quarter goes to its nearer end; one beside it onto the arc.
        let on = c.add_point_on(arc, Vec2::new(0.3, 0.3)).unwrap();
        let p = at(&c, on);
        assert!(
            (radius(p) - 0.2).abs() < 1e-9 && (p.x - p.y).abs() < 1e-9 && p.x > 0.0,
            "{p:?}"
        );
        let end = c.add_point_on(arc, Vec2::new(0.05, -0.3)).unwrap();
        assert!(at(&c, end).distance(Vec2::new(0.2, 0.0)) < 1e-9);
        // The line through the centre at 45° meets the circle twice but the arc once; the line at -45° not at all.
        let (a, b) = (point(&mut c, 0.1, 0.1), point(&mut c, 0.3, 0.3));
        let line = c.add_line(a, b).unwrap();
        let met: Vec<_> = (0..2)
            .filter_map(|i| c.add_intersection(line, arc, i).ok())
            .collect();
        assert_eq!(met.len(), 1);
        let p = at(&c, met[0]);
        assert!(
            (radius(p) - 0.2).abs() < 1e-9 && p.x > 0.0 && p.y > 0.0,
            "{p:?}"
        );
        let (d, e) = (point(&mut c, 0.1, -0.1), point(&mut c, -0.3, 0.3));
        let across = c.add_line(d, e).unwrap();
        assert!((0..2).all(|i| c.add_intersection(across, arc, i).is_err()));
        // An arc meets a circle where both run: the circle about r through o crosses the quarter once.
        let ring = c.add_circle(r, o).unwrap();
        let met: Vec<_> = (0..4)
            .filter_map(|i| c.add_intersection(ring, arc, i).ok())
            .collect();
        assert_eq!(met.len(), 1);
        assert!((radius(at(&c, met[0])) - 0.2).abs() < 1e-9);
        // The file opens again with the points where they were.
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert!(at(&again, on).distance(at(&c, on)) < 1e-9);
        assert!(at(&again, met[0]).distance(at(&c, met[0])) < 1e-9);
    }

    #[test]
    fn every_meeting_point_of_two_circles_survives_the_file() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, -0.45, 0.0), point(&mut c, 0.45, 0.0));
        let (p, q) = (point(&mut c, 0.0, 0.62), point(&mut c, 0.0, -0.62));
        let first = c.add_circle(a, p).unwrap();
        let second = c.add_circle(b, q).unwrap();
        let met: Vec<ObjectId> = (0..4)
            .filter_map(|i| c.add_intersection(first, second, i).ok())
            .collect();
        assert!(met.len() > 2, "{} points", met.len());
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        for id in met {
            assert!(again.positions()[&id].distance(c.positions()[&id]) < 1e-9);
        }
    }

    #[test]
    fn a_locus_over_the_rim_is_cut_where_it_comes_back_on_the_other_side() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, -0.5, 0.0), point(&mut c, 0.5, 0.0));
        let line = c.add_line(a, b).unwrap();
        let mover = c.add_point_on(line, Vec2::new(0.0, 0.0)).unwrap();
        let tracer = c.add_rotation(mover, a, 30.0).unwrap();
        let locus = c.add_locus(tracer, mover).unwrap();
        let traced = &c.conic_geometries()[&locus];
        assert!(traced.len() > 100);
        // No step of the drawn curve jumps across the disk.
        for pair in traced.windows(2) {
            if pair[0].is_finite() && pair[1].is_finite() {
                assert!(pair[0].distance(pair[1]) <= 1.0);
            }
        }
    }

    fn value(c: &Construction, id: ObjectId) -> Option<f64> {
        let all = c.measurements(100.0);
        all.iter().find(|m| m.id == id).unwrap().value
    }

    fn spot(c: &Construction, id: ObjectId) -> Vec3 {
        vec(&c.positions(), &id).unwrap()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// A few points spread over the disk, the far half of it included.
    const SPOTS: [(f64, f64); 6] = [
        (0.1, 0.2),
        (-0.7, 0.3),
        (0.85, -0.2),
        (-0.4, -0.8),
        (0.0, 0.95),
        (0.3, -0.35),
    ];

    #[test]
    fn a_point_asked_for_beyond_the_rim_comes_in_from_the_other_side() {
        let mut c = Construction::new_elliptic();
        let a = point(&mut c, 2.0, 0.0);
        assert_eq!(c.positions()[&a], Vec2::new(-0.5, 0.0));
        c.move_point(a, Vec2::new(0.0, -4.0)).unwrap();
        assert_eq!(c.positions()[&a], Vec2::new(0.0, 0.25));
    }

    #[test]
    fn exactly_one_line_runs_through_two_points_and_none_are_far_apart() {
        for (i, p) in SPOTS.iter().enumerate() {
            for q in &SPOTS[i + 1..] {
                let mut c = Construction::new_elliptic();
                let a = point(&mut c, p.0, p.1);
                let b = point(&mut c, q.0, q.1);
                let line = c.add_line(a, b).unwrap();
                let back = c.add_line(b, a).unwrap();
                let distance = c.add_measure(Distance, vec![a, b]).unwrap();
                assert!(value(&c, distance).unwrap() <= FRAC_PI_2 + 1e-12);
                // The two lines are one: they have the same pole.
                let (m, n) = (c.add_pole(line).unwrap(), c.add_pole(back).unwrap());
                assert!(c.positions()[&m].distance(c.positions()[&n]) < 1e-9);
            }
        }
    }

    #[test]
    fn two_lines_meet_once_and_two_circles_up_to_four_times() {
        let mut c = Construction::new_elliptic();
        let [a, b, d, e] =
            [(0.1, 0.2), (0.6, -0.1), (-0.2, 0.6), (0.2, -0.5)].map(|(x, y)| point(&mut c, x, y));
        let (first, second) = (c.add_line(a, b).unwrap(), c.add_line(d, e).unwrap());
        let x = c.add_intersection(first, second, 0).unwrap();
        assert!(c.add_intersection(first, second, 1).is_err());
        assert!(c.positions()[&x].length() <= 1.0 + 1e-9);
        // Two wide circles about points near opposite sides of the disk meet all four ways.
        let (l, r) = (point(&mut c, -0.6, 0.0), point(&mut c, 0.6, 0.0));
        let one = c.add_circle_radius(l, 1.4).unwrap();
        let two = c.add_circle_radius(r, 1.4).unwrap();
        for index in 0..4 {
            let x = c.add_intersection(one, two, index).unwrap();
            let p = spot(&c, x);
            for centre in [l, r] {
                assert!(close(distance(spot(&c, centre), p), 1.4), "meeting {index}");
            }
        }
    }

    #[test]
    fn a_right_angle_apart_there_is_no_shorter_way() {
        let mut c = Construction::new_elliptic();
        let (o, rim) = (point(&mut c, 0.0, 0.0), point(&mut c, 1.0, 0.0));
        assert!(c.add_segment(o, rim).is_err());
        assert!(c.add_midpoint(o, rim).is_err());
        assert!(c.add_perpendicular_bisector(o, rim).is_err());
        assert!(c.add_line(o, rim).is_ok());
        assert!(c.add_circle(o, rim).is_err(), "it would be a line");
        assert!(c.add_circle_radius(o, FRAC_PI_2).is_err());
    }

    #[test]
    fn opposite_points_of_the_rim_are_one_point() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, 0.0, 1.0), point(&mut c, 0.0, -1.0));
        assert!(c.add_line(a, b).is_err());
        let d = c.add_measure(Distance, vec![a, b]).unwrap();
        assert!(close(value(&c, d).unwrap(), 0.0));
    }

    #[test]
    fn a_segment_takes_the_shorter_way_over_the_rim() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, -0.8, 0.0), point(&mut c, 0.8, 0.0));
        let s = c.add_segment(a, b).unwrap();
        let length = c.add_measure(Length, vec![s]).unwrap();
        assert!(value(&c, length).unwrap() < FRAC_PI_2);
        let run = c
            .elliptic_curves(200.0, 0.25)
            .into_iter()
            .find(|(id, _)| *id == s)
            .unwrap()
            .1;
        let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        assert_eq!(points.iter().filter(|p| p.x.is_nan()).count(), 1);
        assert!(points
            .iter()
            .all(|p| p.x.is_nan() || p.length() <= 1.0 + 1e-9));
        assert!(points.iter().all(|p| p.x.is_nan() || p.x.abs() >= 0.79));
        // Its dimension line goes over the rim with it.
        let measured = c.measurements(100.0);
        let line = &measured[0].dimension.as_ref().unwrap().line;
        assert!(line.iter().any(|p| p.x.is_nan()));
        assert!(line
            .iter()
            .all(|p| p.x.is_nan() || p.length() <= 1.0 + 1e-9));
    }

    #[test]
    fn rotating_everything_changes_no_distance_or_area() {
        let mut c = Construction::new_elliptic();
        let corners = [(0.1, 0.2), (0.6, -0.1), (-0.2, -0.5)].map(|(x, y)| point(&mut c, x, y));
        let centre = point(&mut c, 0.7, 0.55);
        let turned = corners.map(|p| c.add_rotation(p, centre, 130.0).unwrap());
        let (one, two) = (
            c.add_polygon(&corners).unwrap(),
            c.add_polygon(&turned).unwrap(),
        );
        let first = c.add_measure(Area, vec![one]).unwrap();
        let second = c.add_measure(Area, vec![two]).unwrap();
        assert!(close(value(&c, first).unwrap(), value(&c, second).unwrap()));
        for i in 0..3 {
            let j = (i + 1) % 3;
            let d = c
                .add_measure(Distance, vec![corners[i], corners[j]])
                .unwrap();
            let e = c.add_measure(Distance, vec![turned[i], turned[j]]).unwrap();
            assert!(close(value(&c, d).unwrap(), value(&c, e).unwrap()));
        }
    }

    #[test]
    fn a_triangle_covers_what_its_angles_exceed_a_half_turn_by() {
        let mut c = Construction::new_elliptic();
        let [a, b, d] = [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5)].map(|(x, y)| point(&mut c, x, y));
        let triangle = c.add_polygon(&[a, b, d]).unwrap();
        let area = c.add_measure(Area, vec![triangle]).unwrap();
        for (p, v, q) in [(b, a, d), (d, b, a), (a, d, b)] {
            c.add_angle(p, v, q).unwrap();
        }
        let sum: f64 = c
            .elliptic_angles()
            .iter()
            .map(|(.., sweep)| sweep.min(TAU - sweep))
            .sum();
        assert!(close(value(&c, area).unwrap(), sum - PI));
    }

    #[test]
    fn an_outline_that_returns_on_the_other_side_bounds_nothing() {
        let mut c = Construction::new_elliptic();
        // Three points near the rim a third of a half turn apart: each side is short, and going round once
        // ends at the antipode of the start.
        let corners = [0.0_f64, 60.0, 120.0].map(|degrees| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            point(&mut c, 0.95 * cos, 0.95 * sin)
        });
        assert!(c.add_polygon(&corners).is_err());
    }

    #[test]
    fn the_circle_through_three_points_is_the_smallest_and_a_line_has_none() {
        let mut c = Construction::new_elliptic();
        let centre = point(&mut c, 0.6, 0.5);
        let ring = c.add_circle_radius(centre, 0.4).unwrap();
        let on = [(0.9, 0.5), (0.5, 0.9), (0.3, 0.2)]
            .map(|(x, y)| c.add_point_on(ring, Vec2::new(x, y)).unwrap());
        let through = c.add_circle_three(on[0], on[1], on[2]).unwrap();
        let radius = c.add_measure(Radius, vec![through]).unwrap();
        assert!(close(value(&c, radius).unwrap(), 0.4));
        let row = [-0.5, 0.1, 0.4].map(|x| point(&mut c, x, 0.0));
        assert!(c.add_circle_three(row[0], row[1], row[2]).is_err());
    }

    #[test]
    fn a_point_on_a_segment_stays_on_it_over_the_rim() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, -0.8, 0.0), point(&mut c, 0.8, 0.0));
        let s = c.add_segment(a, b).unwrap();
        let on = c.add_point_on(s, Vec2::new(0.9, 0.0)).unwrap();
        c.move_point(on, Vec2::new(0.95, 0.1)).unwrap();
        assert!(c.positions()[&on].distance(Vec2::new(0.95, 0.0)) < 0.05);
        // Dragged past the end of the segment it stops at the end.
        c.move_point(on, Vec2::new(0.0, 0.0)).unwrap();
        assert!(c.positions()[&on].x.abs() > 0.79);
    }

    #[test]
    fn a_filled_region_over_the_rim_is_two_rings_closed_along_it() {
        let mut c = Construction::new_elliptic();
        let corners = [(0.75, -0.2), (0.75, 0.25), (-0.75, 0.0)].map(|(x, y)| point(&mut c, x, y));
        let triangle = c.add_polygon(&corners).unwrap();
        let run = c
            .elliptic_curves(200.0, 0.25)
            .into_iter()
            .find(|(id, _)| *id == triangle)
            .unwrap()
            .1;
        let marks = |y: f64| run.chunks(2).filter(|p| p[0].is_nan() && p[1] == y).count();
        assert_eq!((marks(PEN_UP), marks(PEN_DOWN), marks(RING)), (2, 2, 1));
        assert!(run
            .chunks(2)
            .filter(|p| p[0].is_finite())
            .all(|p| p[0].hypot(p[1]) <= 1.0 + 1e-9));
    }

    #[test]
    fn the_gnomonic_view_keeps_lines_straight_and_exports_carry_no_nan() {
        let mut c = Construction::new_elliptic();
        let corners = [(0.75, -0.2), (0.75, 0.25), (-0.75, 0.0)].map(|(x, y)| point(&mut c, x, y));
        let triangle = c.add_polygon(&corners).unwrap();
        let line = c.add_line(corners[0], corners[1]).unwrap();
        c.add_segment(corners[1], corners[2]).unwrap();
        c.add_measure(Distance, vec![corners[1], corners[2]])
            .unwrap();
        let check = |c: &Construction| {
            let options = ExportOptions::default();
            let svg = to_svg(c, &options).unwrap();
            assert!(!svg.contains("NaN") && !to_tikz(c, &options).unwrap().contains("NaN"));
            assert!(to_pdf(c, &options).unwrap().starts_with(b"%PDF"));
        };
        check(&c);
        c.set_model(GeometryModel::Gnomonic).unwrap();
        check(&c);
        let curves = c.view_curves(c.view_map(), 100.0, 0.25);
        let run = &curves.iter().find(|(id, _)| *id == line).unwrap().1;
        let shown = c.view_positions(c.view_map());
        let (a, b) = (shown[&corners[0]], shown[&corners[1]]);
        let along = (b - a) * (1.0 / b.distance(a));
        // The outline is made of chords of the disk, so it is straight to within a pixel near the middle.
        let near = run
            .chunks(2)
            .filter(|p| p[0].is_finite())
            .map(|p| Vec2::new(p[0], p[1]))
            .filter(|p| p.length() < 10.0);
        let mut count = 0;
        for p in near {
            let d = p - a;
            assert!((d.x * along.y - d.y * along.x).abs() < 1e-2, "{p:?}");
            count += 1;
        }
        assert!(count > 10);
        assert!(curves.iter().any(|(id, _)| *id == triangle));
    }

    #[test]
    fn a_project_keeps_its_family_and_refuses_what_has_no_meaning() {
        let mut c = Construction::new_elliptic();
        let (a, b) = (point(&mut c, 0.1, 0.2), point(&mut c, 0.5, -0.3));
        c.add_line(a, b).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("elliptic"));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        assert!(c.add_ray(a, b).is_err());
        assert!(c.add_antipode(a).is_err());
        assert!(c.add_translation(a, a, b).is_err());
    }
}
