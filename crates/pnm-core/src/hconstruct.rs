//! Constructions in a hyperbolic (Poincaré disk) document.
//!
//! A hyperbolic document reuses the object kinds `Point`, `Line`, `Segment`, `Midpoint`,
//! `Intersection`, `Perpendicular`, the three circles, `Polygon`, `Angle` and `LineAngle`, but gives
//! them hyperbolic meaning: a line is a geodesic, a midpoint is the hyperbolic midpoint,
//! "perpendicular" is orthogonal in the conformal disk, a circle is the set of points at one
//! hyperbolic distance from its centre, and a polygon is bounded by geodesic segments. Every other
//! kind is refused (see [`Construction::kind_supported`]), because its Euclidean meaning would
//! silently be wrong here.

use crate::euclid::CentreKind;
use crate::geometry::GeometryFamily;
use crate::hconic;
use crate::hyperbolic::{polygon_metrics, DiskPoint, Geodesic, HCircle, HPoint};
use crate::measure::Quantity;
use crate::{
    dot, intersect_curves, Construction, Curve, GeometryError, GeometryObject, ObjectId,
    ObjectKind, Vec2, PARAMETER_TOLERANCE,
};
use std::collections::{BTreeMap, HashMap};

/// A geodesic, optionally limited to the segment between two points.
#[derive(Clone, Copy)]
struct HCurve {
    geodesic: Geodesic,
    /// The end points of a segment; either may be ideal, which makes it a ray or a whole line.
    ends: Option<(HPoint, HPoint)>,
}

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;

/// A point of the closed disk (inside or ideal).
fn point(positions: &HashMap<ObjectId, Vec2>, id: &ObjectId) -> Option<HPoint> {
    HPoint::new(*positions.get(id)?).ok()
}

/// The closed outline of a polygon: every side tessellated, each vertex listed once, the last side
/// returning to (but not repeating) the first vertex.
fn polygon_outline(
    positions: &HashMap<ObjectId, Vec2>,
    vertices: &[ObjectId],
    pixels_per_unit: f64,
    tolerance_px: f64,
) -> Option<Vec<f64>> {
    let points = polygon_points(positions, vertices)?;
    let mut outline = Vec::new();
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let mut side = Vec::new();
        a.geodesic_to(b).ok()?.tessellate(
            a.position(),
            b.position(),
            pixels_per_unit,
            tolerance_px,
            &mut side,
        );
        side.truncate(side.len().saturating_sub(2));
        outline.extend(side);
    }
    Some(outline)
}

/// A point strictly inside the disk.
fn disk(positions: &HashMap<ObjectId, Vec2>, id: &ObjectId) -> Option<DiskPoint> {
    point(positions, id)?.inside()
}

/// A centre of the hyperbolic triangle `abc`, where two of the lines that define it meet. The circumcentre
/// and the orthocentre are undefined where those lines do not meet inside the disk.
fn triangle_centre(
    centre: CentreKind,
    a: DiskPoint,
    b: DiskPoint,
    c: DiskPoint,
) -> Option<DiskPoint> {
    let line = |p: DiskPoint, q: DiskPoint| p.geodesic_to(q).ok();
    let (first, second) = match centre {
        CentreKind::Centroid => (line(a, b.midpoint(c))?, line(b, a.midpoint(c))?),
        CentreKind::Circumcentre => (a.bisector_with(b).ok()?, a.bisector_with(c).ok()?),
        CentreKind::Incentre => (
            a.bisector(b.into(), c.into()).ok()?,
            b.bisector(a.into(), c.into()).ok()?,
        ),
        CentreKind::Orthocentre => (
            a.perpendicular_to(line(b, c)?).ok()?,
            b.perpendicular_to(line(a, c)?).ok()?,
        ),
    };
    first.intersect(second).ok()
}

fn hcurve(index: &Index, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<HCurve> {
    match &index.get(&id)?.kind {
        ObjectKind::Line { start, end } => Some(HCurve {
            geodesic: point(positions, start)?
                .geodesic_to(point(positions, end)?)
                .ok()?,
            ends: None,
        }),
        ObjectKind::Segment { start, end } => {
            let (a, b) = (point(positions, start)?, point(positions, end)?);
            Some(HCurve {
                geodesic: a.geodesic_to(b).ok()?,
                ends: Some((a, b)),
            })
        }
        ObjectKind::Ray { start, through } => {
            let (a, b) = (point(positions, start)?, point(positions, through)?);
            Some(HCurve {
                geodesic: a.geodesic_to(b).ok()?,
                // A ray runs from its start through the second point to the boundary circle.
                ends: Some((a, a.ray_end(b).ok()?)),
            })
        }
        ObjectKind::Tangent {
            point: p,
            circle,
            index: which,
        } => Some(HCurve {
            geodesic: hcircle(index, *circle, positions)?
                .tangent_from(disk(positions, p)?, *which)
                .ok()?,
            ends: None,
        }),
        ObjectKind::LimitingParallel {
            through,
            reference,
            index: which,
        } => {
            let from = disk(positions, through)?;
            let ends = parallel_ends(index, *reference, positions, from)?;
            let end = HPoint::new(ends[usize::from(*which).min(1)]).ok()?;
            Some(HCurve {
                geodesic: HPoint::from(from).geodesic_to(end).ok()?,
                ends: None,
            })
        }
        ObjectKind::CommonPerpendicular { first, second } => Some(HCurve {
            geodesic: hcurve(index, *first, positions)?
                .geodesic
                .common_perpendicular(hcurve(index, *second, positions)?.geodesic)
                .ok()?,
            ends: None,
        }),
        ObjectKind::TangentAt { point: p } => {
            let ObjectKind::PointOn {
                curve, parameter, ..
            } = &index.get(p)?.kind
            else {
                return None;
            };
            if let Some(conic) = hconic_of(index, *curve, positions) {
                return Some(HCurve {
                    geodesic: conic.tangent(*parameter)?,
                    ends: None,
                });
            }
            let circle = hcircle(index, *curve, positions)?;
            let at = disk(positions, p)?;
            let radius = circle.center().geodesic_to(at).ok()?;
            Some(HCurve {
                geodesic: at.perpendicular_to(radius).ok()?,
                ends: None,
            })
        }
        ObjectKind::PerpendicularBisector { a, b } => Some(HCurve {
            geodesic: disk(positions, a)?
                .bisector_with(disk(positions, b)?)
                .ok()?,
            ends: None,
        }),
        ObjectKind::AngleBisector { a, vertex, b } => Some(HCurve {
            geodesic: disk(positions, vertex)?
                .bisector(point(positions, a)?, point(positions, b)?)
                .ok()?,
            ends: None,
        }),
        ObjectKind::Perpendicular { through, reference } => {
            let reference = hcurve(index, *reference, positions)?;
            Some(HCurve {
                geodesic: point(positions, through)?
                    .perpendicular_to(reference.geodesic)
                    .ok()?,
                ends: None,
            })
        }
        _ => None,
    }
}

/// The two ends at infinity of the straight `reference`, seen from `p` off it, in the order the limiting
/// parallels are numbered. A line defined by two points is numbered by its own heading (first the end
/// towards the second point); any other by the turn seen from `p`. Neither changes when the line crosses
/// the centre of the disk, where the way the geodesic is stored does.
fn parallel_ends(
    index: &Index,
    reference: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    p: DiskPoint,
) -> Option<[Vec2; 2]> {
    let geodesic = hcurve(index, reference, positions)?.geodesic;
    if geodesic.contains(p.position()) {
        return None;
    }
    let [e0, e1] = geodesic.ideal_endpoints();
    let defining = match &index.get(&reference)?.kind {
        ObjectKind::Line { start, end } | ObjectKind::Segment { start, end } => Some((start, end)),
        ObjectKind::Ray { start, through } => Some((start, through)),
        _ => None,
    };
    let keep = match defining {
        Some((a, b)) => {
            let heading =
                geodesic.parameter(*positions.get(b)?) - geodesic.parameter(*positions.get(a)?);
            (geodesic.parameter(e1) - geodesic.parameter(e0)) * heading < 0.0
        }
        None => {
            let (q0, q1) = (p.to_origin(e0), p.to_origin(e1));
            q0.x * q1.y - q0.y * q1.x > 0.0
        }
    };
    Some(if keep { [e0, e1] } else { [e1, e0] })
}

/// A horocycle or hypercycle as the Euclidean circle (or, for a hypercycle through the straight chord of
/// its line's ends, segment) it is drawn as. Only the part inside the disk belongs to it.
struct Cycle {
    curve: Curve,
    /// The drawn part: the angle it starts at and how far it turns (`TAU` for a horocycle).
    from: f64,
    sweep: f64,
}

fn cycle(index: &Index, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<Cycle> {
    let tau = std::f64::consts::TAU;
    match &index.get(&id)?.kind {
        ObjectKind::Horocycle { center, through } => {
            let omega = point(positions, center)?;
            if !omega.is_ideal() {
                return None;
            }
            let (omega, p) = (omega.position(), disk(positions, through)?.position());
            // Tangent to the boundary at omega: its centre is s·omega and its radius 1 − s.
            let gap = 1.0 - (p.x * omega.x + p.y * omega.y);
            let s = (1.0 - p.x * p.x - p.y * p.y) / (2.0 * gap);
            Some(Cycle {
                curve: Curve::Circle {
                    center: omega * s,
                    radius: 1.0 - s,
                },
                from: omega.y.atan2(omega.x),
                sweep: tau,
            })
        }
        ObjectKind::Hypercycle { line, through } => {
            let geodesic = hcurve(index, *line, positions)?.geodesic;
            let p = disk(positions, through)?.position();
            let [e0, e1] = geodesic.ideal_endpoints();
            let Some(center) =
                crate::euclid::centre(crate::euclid::CentreKind::Circumcentre, e0, e1, p)
            else {
                return Some(Cycle {
                    curve: Curve::Straight {
                        origin: e0,
                        direction: e1 - e0,
                        min: 0.0,
                        max: 1.0,
                    },
                    from: 0.0,
                    sweep: 0.0,
                });
            };
            let angle = |v: Vec2| (v.y - center.y).atan2(v.x - center.x);
            let (mut from, to) = (angle(e0), angle(e1));
            let mut sweep = (to - from).rem_euclid(tau);
            // The arc from one end to the other that passes through `p`.
            if (angle(p) - from).rem_euclid(tau) > sweep {
                from = to;
                sweep = tau - sweep;
            }
            Some(Cycle {
                curve: Curve::Circle {
                    center,
                    radius: center.distance(p),
                },
                from,
                sweep,
            })
        }
        _ => None,
    }
}

impl Cycle {
    /// The point at `parameter`: the angle round the circle, or the fraction along the chord.
    fn at(&self, parameter: f64) -> Option<Vec2> {
        match &self.curve {
            Curve::Circle { center, radius } => {
                Some(*center + Vec2::new(parameter.cos(), parameter.sin()) * *radius)
            }
            Curve::Straight {
                origin, direction, ..
            } => Some(*origin + *direction * parameter),
            Curve::Conic(_) => None,
        }
    }

    fn polyline(&self, pixels_per_unit: f64, tolerance_px: f64) -> Vec<f64> {
        match &self.curve {
            Curve::Circle { center, radius } => {
                let r_px = radius * pixels_per_unit;
                let step = if r_px > tolerance_px {
                    2.0 * (1.0 - tolerance_px / r_px).acos()
                } else {
                    std::f64::consts::FRAC_PI_4
                };
                let steps = ((self.sweep / step.max(1e-3)).ceil() as usize).clamp(8, 2000);
                (0..=steps)
                    .flat_map(|i| {
                        let a = self.from + self.sweep * i as f64 / steps as f64;
                        [center.x + radius * a.cos(), center.y + radius * a.sin()]
                    })
                    .collect()
            }
            Curve::Straight {
                origin, direction, ..
            } => vec![
                origin.x,
                origin.y,
                origin.x + direction.x,
                origin.y + direction.y,
            ],
            Curve::Conic(_) => Vec::new(),
        }
    }
}

/// Whether `p` (already on the geodesic) lies between the two end points, ideal ones included.
fn within(geodesic: Geodesic, ends: Option<(HPoint, HPoint)>, p: DiskPoint) -> bool {
    let Some((a, b)) = ends else { return true };
    let (ta, tb) = (
        geodesic.parameter(a.position()),
        geodesic.parameter(b.position()),
    );
    let t = geodesic.parameter(p.position());
    t >= ta.min(tb) - PARAMETER_TOLERANCE && t <= ta.max(tb) + PARAMETER_TOLERANCE
}

fn intersection(first: HCurve, second: HCurve) -> Option<DiskPoint> {
    let p = first.geodesic.intersect(second.geodesic).ok()?;
    (within(first.geodesic, first.ends, p) && within(second.geodesic, second.ends, p)).then_some(p)
}

fn hcircle(index: &Index, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<HCircle> {
    match &index.get(&id)?.kind {
        ObjectKind::Circle { center, through } => {
            HCircle::through(disk(positions, center)?, disk(positions, through)?).ok()
        }
        ObjectKind::CircleRadius { center, radius } => {
            HCircle::new(disk(positions, center)?, *radius).ok()
        }
        ObjectKind::CircleCompass { center, a, b } => HCircle::new(
            disk(positions, center)?,
            disk(positions, a)?.distance(disk(positions, b)?),
        )
        .ok(),
        ObjectKind::CircleThroughThree { a, b, c } => HCircle::through_three(
            disk(positions, a)?,
            disk(positions, b)?,
            disk(positions, c)?,
        )
        .ok(),
        _ => None,
    }
}

/// A line, segment or circle of a hyperbolic document.
#[derive(Clone, Copy)]
enum Shape {
    Curve(HCurve),
    Circle(HCircle),
    /// A horocycle or hypercycle, by what it is drawn as.
    Cycle(DrawnCycle),
}

/// The Euclidean curve of a [`Cycle`], copyable like the other shapes.
#[derive(Clone, Copy)]
enum DrawnCycle {
    Circle(Vec2, f64),
    Chord(Vec2, Vec2),
}

fn shape(index: &Index, id: ObjectId, positions: &HashMap<ObjectId, Vec2>) -> Option<Shape> {
    hcurve(index, id, positions)
        .map(Shape::Curve)
        .or_else(|| hcircle(index, id, positions).map(Shape::Circle))
        .or_else(|| {
            Some(Shape::Cycle(match cycle(index, id, positions)?.curve {
                Curve::Circle { center, radius } => DrawnCycle::Circle(center, radius),
                Curve::Straight {
                    origin, direction, ..
                } => DrawnCycle::Chord(origin, direction),
                Curve::Conic(_) => return None,
            }))
        })
}

/// The shape as the Euclidean curve it is drawn as in the disk: a geodesic is a diameter or a circle
/// orthogonal to the boundary, and a hyperbolic circle is a smaller Euclidean one.
fn drawn(shape: Shape) -> Curve {
    match shape {
        Shape::Circle(circle) => {
            let (center, radius) = circle.euclidean();
            Curve::Circle { center, radius }
        }
        Shape::Cycle(DrawnCycle::Circle(center, radius)) => Curve::Circle { center, radius },
        Shape::Cycle(DrawnCycle::Chord(origin, direction)) => Curve::Straight {
            origin,
            direction,
            min: 0.0,
            max: 1.0,
        },
        Shape::Curve(curve) => match curve.geodesic {
            Geodesic::Diameter { direction } => Curve::Straight {
                origin: Vec2::ZERO,
                direction,
                min: -1.0,
                max: 1.0,
            },
            Geodesic::Arc { center, radius } => Curve::Circle { center, radius },
        },
    }
}

/// The `index`-th point where two shapes meet. Two lines meet in at most one point (`index` 0); a circle
/// adds a second. The disk is conformal and every shape is a Euclidean circle or line there, so the
/// Euclidean meeting points are the hyperbolic ones: those of a hyperbolic circle always lie inside it.
fn meet(first: Shape, second: Shape, index: u8) -> Option<DiskPoint> {
    if let (Shape::Curve(a), Shape::Curve(b)) = (first, second) {
        return if index == 0 { intersection(a, b) } else { None };
    }
    let p = DiskPoint::new(intersect_curves(drawn(first), drawn(second), index)?).ok()?;
    let reaches = |shape: Shape| match shape {
        Shape::Curve(curve) => within(curve.geodesic, curve.ends, p),
        Shape::Circle(_) | Shape::Cycle(_) => true,
    };
    (reaches(first) && reaches(second)).then_some(p)
}

/// The ellipse, hyperbola or parabola `id`, or `None` when it is no conic or is degenerate.
fn hconic_of(
    index: &Index,
    id: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
) -> Option<hconic::HConic> {
    let at = |id: &ObjectId| disk(positions, id);
    match &index.get(&id)?.kind {
        ObjectKind::Ellipse { f1, f2, through } => {
            hconic::conic_by_foci(at(f1)?, at(f2)?, at(through)?, false)
        }
        ObjectKind::Hyperbola { f1, f2, through } => {
            hconic::conic_by_foci(at(f1)?, at(f2)?, at(through)?, true)
        }
        ObjectKind::Parabola { focus, directrix } => {
            hconic::parabola_of(at(focus)?, hcurve(index, *directrix, positions)?.geodesic)
        }
        ObjectKind::ConicFive { points } => {
            let on: Option<Vec<Vec2>> = points.iter().map(|p| positions.get(p).copied()).collect();
            hconic::conic_through(on?.try_into().ok()?)
        }
        _ => None,
    }
}

/// The parameters a geodesic covers: between the ends of a segment or ray, and just inside the ends at
/// infinity of a whole line.
fn geodesic_range(curve: HCurve) -> (f64, f64) {
    let (a, b) = match curve.ends {
        Some((a, b)) => (a.position(), b.position()),
        None => {
            let [a, b] = curve.geodesic.ideal_endpoints();
            (a, b)
        }
    };
    let (ta, tb) = (curve.geodesic.parameter(a), curve.geodesic.parameter(b));
    let (lo, hi) = (ta.min(tb), ta.max(tb));
    let margin = if curve.ends.is_some() {
        0.0
    } else {
        (hi - lo) * 1.0e-3
    };
    (lo + margin, hi - margin)
}

/// The parameters a horocycle or hypercycle covers, just inside its ends at infinity.
fn cycle_range(cycle: &Cycle) -> (f64, f64) {
    match cycle.curve {
        Curve::Straight { .. } => (1.0e-3, 1.0 - 1.0e-3),
        _ => {
            let margin = cycle.sweep * 1.0e-3;
            (cycle.from + margin, cycle.from + cycle.sweep - margin)
        }
    }
}

/// The `which`-th point where a conic meets a line, circle, cycle or another conic: in order along the other
/// curve, or along the first conic when both are conics.
fn conic_meeting(
    index: &Index,
    first: ObjectId,
    second: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    which: u8,
) -> Option<DiskPoint> {
    let (conic, other) = match hconic_of(index, first, positions) {
        Some(conic) => (conic, second),
        None => (hconic_of(index, second, positions)?, first),
    };
    let most = usize::from(which) + 1;
    let found = if let Some(second) = hconic_of(index, other, positions) {
        hconic::meet_conics(&conic, &second, most)
    } else {
        match shape(index, other, positions)? {
            Shape::Curve(h) => {
                let (from, to) = geodesic_range(h);
                hconic::meet_path(&|t| Some(h.geodesic.point_at(t)), from, to, &conic, most)
            }
            Shape::Circle(c) => {
                let (center, radius) = c.euclidean();
                let at = |t: f64| Some(center + Vec2::new(t.cos(), t.sin()) * radius);
                hconic::meet_path(&at, 0.0, std::f64::consts::TAU, &conic, most)
            }
            Shape::Cycle(_) => {
                let cycle = cycle(index, other, positions)?;
                let (from, to) = cycle_range(&cycle);
                hconic::meet_path(&|t| cycle.at(t), from, to, &conic, most)
            }
        }
    };
    DiskPoint::new(*found.get(usize::from(which))?).ok()
}

/// The points of a polygon, ideal ones included, or `None` when one of them is undefined.
fn polygon_points(
    positions: &HashMap<ObjectId, Vec2>,
    vertices: &[ObjectId],
) -> Option<Vec<HPoint>> {
    vertices.iter().map(|v| point(positions, v)).collect()
}

/// Perimeter and area of a polygon of a hyperbolic document; see [`polygon_metrics`].
pub(crate) fn polygon_values(
    positions: &HashMap<ObjectId, Vec2>,
    vertices: &[ObjectId],
) -> Option<(f64, f64)> {
    polygon_metrics(&polygon_points(positions, vertices)?)
}

/// Direction of a line, segment or perpendicular at `p` on it, following its orientation: from its first
/// point towards its second when it has them.
/// An arc of a hyperbolic circle. It is drawn as the arc of the Euclidean circle that is its image in the disk.
#[derive(Clone, Copy)]
pub(crate) struct HArc {
    pub circle: HCircle,
    pub center: DiskPoint,
    pub start: DiskPoint,
    pub end: DiskPoint,
    /// The hyperbolic angle at the centre, in `(0, 2π]`.
    pub sweep: f64,
    /// Euclidean centre, radius, start angle and sweep of the image.
    pub image: (Vec2, f64, f64, f64),
}

/// The arc of an `Arc`, `Sector` or `Semicircle`: anticlockwise about the centre from the start to the
/// direction of the end point (a semicircle runs from `b` round the midpoint to `a`).
fn harc(kind: &ObjectKind, positions: &HashMap<ObjectId, Vec2>) -> Option<HArc> {
    let tau = std::f64::consts::TAU;
    let (center, start, end, sweep) = match kind {
        ObjectKind::Arc { center, start, end } | ObjectKind::Sector { center, start, end } => {
            let (c, s, e) = (
                disk(positions, center)?,
                disk(positions, start)?,
                point(positions, end)?,
            );
            let here = HPoint::from(c);
            let (ds, de) = (
                here.direction_to(s.into()).ok()?,
                here.direction_to(e).ok()?,
            );
            let sweep = (de.y.atan2(de.x) - ds.y.atan2(ds.x)).rem_euclid(tau);
            let radius = c.distance(s);
            let end = c.beside(e, radius, 0.0).ok()?;
            (c, s, end, if sweep <= 1e-12 { tau } else { sweep })
        }
        ObjectKind::Semicircle { a, b } => {
            let (a, b) = (disk(positions, a)?, disk(positions, b)?);
            (a.midpoint(b), b, a, std::f64::consts::PI)
        }
        _ => return None,
    };
    let circle = HCircle::through(center, start).ok()?;
    let (c, r) = circle.euclidean();
    let from = (start.position() - c).y.atan2((start.position() - c).x);
    let to = (end.position() - c).y.atan2((end.position() - c).x);
    let swept = if sweep >= tau {
        tau
    } else {
        (to - from).rem_euclid(tau)
    };
    Some(HArc {
        circle,
        center,
        start,
        end,
        sweep,
        image: (c, r, from, swept),
    })
}

/// A sector's outline: the geodesic radius out, the arc, the radius back, each vertex listed once.
fn sector_outline(arc: HArc, pixels_per_unit: f64, tolerance_px: f64) -> Vec<f64> {
    let mut out = Vec::new();
    arc.center.geodesic_to(arc.start).ok().map(|g| {
        g.tessellate(
            arc.center.position(),
            arc.start.position(),
            pixels_per_unit,
            tolerance_px,
            &mut out,
        )
    });
    let (c, r, from, sweep) = arc.image;
    let r_px = r * pixels_per_unit;
    let step = if r_px > tolerance_px {
        2.0 * (1.0 - tolerance_px / r_px).acos()
    } else {
        std::f64::consts::FRAC_PI_4
    };
    let steps = ((sweep / step.max(1e-3)).ceil() as usize).clamp(2, 2000);
    for i in 1..=steps {
        let a = from + sweep * i as f64 / steps as f64;
        out.extend([c.x + r * a.cos(), c.y + r * a.sin()]);
    }
    let mut back = Vec::new();
    if let Ok(g) = arc.end.geodesic_to(arc.center) {
        g.tessellate(
            arc.end.position(),
            arc.center.position(),
            pixels_per_unit,
            tolerance_px,
            &mut back,
        );
    }
    // The last arc vertex is the end point already; the centre is the first vertex.
    out.extend(back.iter().skip(2).take(back.len().saturating_sub(4)));
    out
}

/// The point of a curve of a hyperbolic document at `parameter`: the coordinate along a geodesic (clamped to the
/// extent of a segment or ray), or the angle on the circle as drawn.
fn on_curve(
    index: &Index,
    curve: ObjectId,
    positions: &HashMap<ObjectId, Vec2>,
    parameter: f64,
) -> Option<Vec2> {
    if let Some(conic) = hconic_of(index, curve, positions) {
        return conic.point(parameter);
    }
    if let Some(h) = hcurve(index, curve, positions) {
        return Some(h.geodesic.point_at(clamp_to_ends(h, parameter)));
    }
    if let Some(circle) = hcircle(index, curve, positions) {
        let (c, r) = circle.euclidean();
        return Some(c + Vec2::new(parameter.cos(), parameter.sin()) * r);
    }
    cycle(index, curve, positions)?.at(parameter)
}

fn clamp_to_ends(curve: HCurve, t: f64) -> f64 {
    match curve.ends {
        Some((a, b)) => {
            let (ta, tb) = (
                curve.geodesic.parameter(a.position()),
                curve.geodesic.parameter(b.position()),
            );
            t.clamp(ta.min(tb), ta.max(tb))
        }
        None => t,
    }
}

fn heading(
    index: &Index,
    positions: &HashMap<ObjectId, Vec2>,
    id: ObjectId,
    geodesic: Geodesic,
    p: Vec2,
) -> Vec2 {
    let tangent = geodesic.tangent_at(p);
    let ends = match index.get(&id).map(|o| &o.kind) {
        Some(ObjectKind::Line { start, end } | ObjectKind::Segment { start, end }) => {
            positions.get(start).zip(positions.get(end))
        }
        _ => None,
    };
    match ends {
        Some((s, e)) if dot(geodesic.tangent_at(*s), *e - *s) < 0.0 => tangent * -1.0,
        _ => tangent,
    }
}

/// The angle of parallelism of `p` and a line: at `p`, between the perpendicular dropped onto the line and
/// the first limiting parallel. Returns the two directions, the second anticlockwise from the first, and the
/// angle itself, `2·atan(e^−d)` for the distance `d` to the line.
fn parallelism(
    index: &Index,
    positions: &HashMap<ObjectId, Vec2>,
    p: ObjectId,
    line: ObjectId,
) -> Option<(Vec2, Vec2, Vec2, f64)> {
    let from = disk(positions, &p)?;
    let ends = parallel_ends(index, line, positions, from)?;
    let foot = hcurve(index, line, positions)?
        .geodesic
        .foot_of(from.position())
        .ok()?;
    let here = HPoint::from(from);
    let down = here.direction_to(foot.into()).ok()?;
    let along = here.direction_to(HPoint::new(ends[0]).ok()?).ok()?;
    let angle = 2.0 * (-from.distance(foot)).exp().atan();
    Some(if down.x * along.y - down.y * along.x >= 0.0 {
        (from.position(), down, along, angle)
    } else {
        (from.position(), along, down, angle)
    })
}

/// Vertex of an angle object and the unit directions of its two arms there (conformal, so they are
/// the true hyperbolic directions too).
fn angle_at(
    index: &Index,
    positions: &HashMap<ObjectId, Vec2>,
    kind: &ObjectKind,
) -> Option<(Vec2, Vec2, Vec2)> {
    match kind {
        ObjectKind::Angle { a, vertex, b, .. } => {
            let v = HPoint::from(disk(positions, vertex)?);
            Some((
                v.position(),
                v.direction_to(point(positions, a)?).ok()?,
                v.direction_to(point(positions, b)?).ok()?,
            ))
        }
        ObjectKind::Measure {
            quantity: Quantity::ParallelAngle,
            targets,
        } => {
            let (vertex, from, to, _) =
                parallelism(index, positions, *targets.first()?, *targets.get(1)?)?;
            Some((vertex, from, to))
        }
        ObjectKind::LineAngle { first, second } => {
            let (f, s) = (
                hcurve(index, *first, positions)?.geodesic,
                hcurve(index, *second, positions)?.geodesic,
            );
            let p = f.intersect(s).ok()?.position();
            Some((
                p,
                heading(index, positions, *first, f, p),
                heading(index, positions, *second, s, p),
            ))
        }
        _ => None,
    }
}

impl Construction {
    pub(crate) fn is_hyperbolic(&self) -> bool {
        self.geometry.family == GeometryFamily::Hyperbolic
    }

    /// An empty hyperbolic document in the Poincaré disk.
    pub fn new_hyperbolic() -> Self {
        let mut c = Self::new();
        c.geometry = crate::geometry::GeometryConfig::new(GeometryFamily::Hyperbolic);
        c
    }

    /// Whether an object of this kind means something in this document's geometry.
    pub fn kind_supported(&self, kind: &ObjectKind) -> bool {
        match self.geometry.family {
            GeometryFamily::Euclidean | GeometryFamily::Origami if Self::only_inversive(kind) => {
                false
            }
            GeometryFamily::Euclidean if kind.is_paper() => false,
            GeometryFamily::Euclidean | GeometryFamily::Origami => !matches!(
                kind,
                ObjectKind::Antipode { .. }
                    | ObjectKind::Pole { .. }
                    | ObjectKind::Polar { .. }
                    | ObjectKind::CommonPerpendicular { .. }
                    | ObjectKind::LimitingParallel { .. }
                    | ObjectKind::Horocycle { .. }
                    | ObjectKind::Hypercycle { .. }
                    | ObjectKind::Perspectivity { .. }
                    | ObjectKind::Involution { .. }
                    | ObjectKind::PointAtInfinity { .. }
                    | ObjectKind::ConicTangents { .. }
                    | ObjectKind::HarmonicConjugate { .. }
                    | ObjectKind::ProjectiveImage { .. }
                    | ObjectKind::NullLine { .. }
                    | ObjectKind::Boost { .. }
                    | ObjectKind::Hole { .. }
                    | ObjectKind::Beam { .. }
                    | ObjectKind::Built { .. }
            ),
            GeometryFamily::Hyperbolic => matches!(
                kind,
                ObjectKind::Point { .. }
                    | ObjectKind::Line { .. }
                    | ObjectKind::Segment { .. }
                    | ObjectKind::Midpoint { .. }
                    | ObjectKind::Center { .. }
                    | ObjectKind::Intersection { .. }
                    | ObjectKind::Ray { .. }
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
                    | ObjectKind::Translate { .. }
                    | ObjectKind::Offset { .. }
                    | ObjectKind::TriangleCentre { .. }
                    | ObjectKind::Text { .. }
                    | ObjectKind::PointOn { .. }
                    | ObjectKind::Tangent { .. }
                    | ObjectKind::LimitingParallel { .. }
                    | ObjectKind::CommonPerpendicular { .. }
                    | ObjectKind::Horocycle { .. }
                    | ObjectKind::Hypercycle { .. }
                    | ObjectKind::TangentAt { .. }
                    | ObjectKind::Arc { .. }
                    | ObjectKind::Sector { .. }
                    | ObjectKind::Semicircle { .. }
                    | ObjectKind::Measure { .. }
                    | ObjectKind::Nearest { .. }
                    | ObjectKind::Locus { .. }
                    | ObjectKind::Ellipse { .. }
                    | ObjectKind::Hyperbola { .. }
                    | ObjectKind::Parabola { .. }
                    | ObjectKind::ConicFive { .. }
            ),
            GeometryFamily::Spherical => Self::spherical_kind_supported(kind),
            GeometryFamily::Projective => Self::projective_kind_supported(kind),
            GeometryFamily::Elliptic => Self::elliptic_kind_supported(kind),
            GeometryFamily::Curvature => Self::kappa_kind_supported(kind),
            GeometryFamily::Minkowski => Self::minkowski_kind_supported(kind),
            GeometryFamily::CayleyKlein => Self::ck_kind_supported(kind),
            GeometryFamily::Normed | GeometryFamily::Hilbert => self.metric_kind_supported(kind),
            GeometryFamily::Riemannian => Self::riemann_kind_supported(kind),
            GeometryFamily::Inversive => Self::inversive_kind_supported(kind),
            GeometryFamily::Polyhedral => Self::polyhedron_kind_supported(kind),
            GeometryFamily::Finite => Self::finite_kind_supported(kind),
            GeometryFamily::Torus | GeometryFamily::Mobius | GeometryFamily::KleinBottle => {
                Self::glued_kind_supported(kind)
            }
            _ => (self.plane_rules()).is_some_and(|plane| plane.supports(kind)),
        }
    }

    /// The outline of every ellipse, hyperbola and parabola that is defined, in the disk.
    pub(crate) fn hyperbolic_conics(&self) -> BTreeMap<ObjectId, Vec<Vec2>> {
        let positions = self.positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        self.objects
            .iter()
            .filter_map(|object| {
                let outline = hconic_of(&index, object.id, &positions)?.outline()?;
                Some((object.id, outline))
            })
            .collect()
    }

    pub(crate) fn validate_hyperbolic(&self) -> Result<(), GeometryError> {
        let unsupported = |what: &str| {
            Err(GeometryError::InvalidProject(format!(
                "{what} are not supported in hyperbolic geometry"
            )))
        };
        if !self
            .constraints
            .iter()
            .all(|c| c.applies_in(GeometryFamily::Hyperbolic))
        {
            return unsupported("some of these constraints");
        }
        if !self.space.is_empty() || !self.solids.iter().all(|s| crate::hsolid::supports(&s.kind)) {
            return unsupported("some of these 3D objects");
        }
        for object in &self.objects {
            if !self.kind_supported(&object.kind) {
                return unsupported("some of these objects");
            }
            // Bending a plane may carry a point past its boundary, where it is kept but undefined.
            if let (ObjectKind::Point { position }, None) = (&object.kind, self.geometry.curvature)
            {
                HPoint::new(*position).map_err(|_| {
                    GeometryError::InvalidProject(format!(
                        "point {} is not in the closed Poincaré disk",
                        object.id
                    ))
                })?;
            }
        }
        Ok(())
    }

    /// Positions of every defined point of a hyperbolic document, in ID order.
    pub(crate) fn hyperbolic_positions(&self) -> HashMap<ObjectId, Vec2> {
        let mut ordered: Vec<&GeometryObject> = self.objects.iter().collect();
        ordered.sort_by_key(|object| object.id);
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut positions: HashMap<ObjectId, Vec2> = HashMap::new();
        for object in ordered {
            let position = match &object.kind {
                ObjectKind::Point { position } => {
                    HPoint::new(*position).is_ok().then_some(*position)
                }
                // A midpoint needs both ends inside: an ideal end makes the segment infinite.
                ObjectKind::Center { of } => {
                    hcircle(&index, *of, &positions).map(|c| c.center().position())
                }
                ObjectKind::Midpoint { a, b } => match (disk(&positions, a), disk(&positions, b)) {
                    (Some(a), Some(b)) => Some(a.midpoint(b).position()),
                    _ => None,
                },
                ObjectKind::Intersection {
                    first,
                    second,
                    index: which,
                    ..
                } => match (
                    shape(&index, *first, &positions),
                    shape(&index, *second, &positions),
                ) {
                    (Some(a), Some(b)) => meet(a, b, *which).map(DiskPoint::position),
                    _ => conic_meeting(&index, *first, *second, &positions, *which)
                        .map(DiskPoint::position),
                },
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => on_curve(&index, *curve, &positions, *parameter),
                ObjectKind::Reflect { point: p, mirror } => {
                    match (positions.get(p), hcurve(&index, *mirror, &positions)) {
                        (Some(p), Some(mirror)) => Some(mirror.geodesic.reflect(*p)),
                        _ => None,
                    }
                }
                ObjectKind::Rotate {
                    point: p,
                    center,
                    degrees,
                } => match (positions.get(p), disk(&positions, center)) {
                    (Some(p), Some(c)) => Some(c.rotate(*p, degrees.to_radians())),
                    _ => None,
                },
                ObjectKind::Translate { point: p, from, to } => match (
                    positions.get(p),
                    disk(&positions, from),
                    disk(&positions, to),
                ) {
                    (Some(p), Some(f), Some(t)) => Some(f.translate(t, *p)),
                    _ => None,
                },
                ObjectKind::TriangleCentre { a, b, c, centre } => {
                    match (
                        disk(&positions, a),
                        disk(&positions, b),
                        disk(&positions, c),
                    ) {
                        (Some(a), Some(b), Some(c)) => {
                            triangle_centre(*centre, a, b, c).map(|p| p.position())
                        }
                        _ => None,
                    }
                }
                ObjectKind::Offset {
                    from,
                    length,
                    degrees,
                } => disk(&positions, from)
                    .and_then(|f| f.offset(*length, degrees.to_radians()).ok())
                    .map(|p| p.position()),
                _ => None,
            };
            if let Some(p) = position.filter(|p| HPoint::new(*p).is_ok()) {
                positions.insert(object.id, p);
            }
        }
        positions
    }

    /// Where a point asked for at `position` goes in this document's geometry, or `None` when it
    /// cannot go there. In the disk a point must be inside it or on its boundary circle; the
    /// boundary is at infinity, and a point there is made exactly unit. In a finite plane it goes to the nearest point.
    pub(crate) fn admit_position(&self, position: Vec2) -> Option<Vec2> {
        if let Some(plane) = self.own_plane() {
            return plane.admit(position);
        }
        if let Some(glue) = self.glue() {
            return glue.wrap(position).map(|(at, _)| at);
        }
        if self.projective_disk() {
            return self.chart_from_disk(position);
        }
        if self.is_elliptic() {
            return Some(crate::elliptic::wrap(position));
        }
        if self.is_kappa() {
            return self.kappa_admit(position);
        }
        if self.is_polyhedral() {
            return self.polyhedron_home(position);
        }
        if self.is_finite_plane() {
            return Some(self.finite_nearest(position));
        }
        if let Some(sheet) = self.paper_sheet() {
            return Some(sheet.nearest(position));
        }
        if !self.is_hyperbolic() {
            return Some(position);
        }
        HPoint::new(position).ok().map(HPoint::position)
    }

    /// The parameters a point sweeps going once along the curve `id`: the angle round a circle as drawn, or the
    /// coordinate along a geodesic between its ends (just short of an end at infinity).
    pub(crate) fn hyperbolic_parameter_range(&self, id: ObjectId) -> Option<(f64, f64)> {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        if let Some(curve) = hcurve(&index, id, &positions) {
            return Some(geodesic_range(curve));
        }
        if hcircle(&index, id, &positions).is_some() {
            return Some((0.0, std::f64::consts::TAU));
        }
        if let Some(conic) = hconic_of(&index, id, &positions) {
            return Some((0.0, conic.branches() as f64 * std::f64::consts::TAU));
        }
        // Just inside the ends, which are at infinity.
        Some(cycle_range(&cycle(&index, id, &positions)?))
    }

    /// Whether `id` is a line, segment or perpendicular with a defined geodesic.
    pub(crate) fn hyperbolic_curve_defined(&self, id: ObjectId) -> bool {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        hcurve(&index, id, &positions).is_some()
    }

    /// Whether the geometry of the object `id` exists with the current points: a line has a geodesic, a
    /// circle fits inside the disk, a polygon is a simple outline, an angle has its vertex inside the
    /// disk. Objects of other kinds are always defined. Used to refuse a new object that would be empty.
    pub(crate) fn hyperbolic_object_defined(&self, id: ObjectId) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        if !matches!(
            object.kind,
            ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Perpendicular { .. }
                | ObjectKind::PerpendicularBisector { .. }
                | ObjectKind::AngleBisector { .. }
                | ObjectKind::Tangent { .. }
                | ObjectKind::LimitingParallel { .. }
                | ObjectKind::CommonPerpendicular { .. }
                | ObjectKind::TangentAt { .. }
                | ObjectKind::Arc { .. }
                | ObjectKind::Sector { .. }
                | ObjectKind::Semicircle { .. }
                | ObjectKind::Circle { .. }
                | ObjectKind::CircleRadius { .. }
                | ObjectKind::CircleCompass { .. }
                | ObjectKind::CircleThroughThree { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Angle { .. }
                | ObjectKind::LineAngle { .. }
                | ObjectKind::Horocycle { .. }
                | ObjectKind::Hypercycle { .. }
        ) {
            return true;
        }
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        match &object.kind {
            ObjectKind::Line { .. }
            | ObjectKind::Segment { .. }
            | ObjectKind::Ray { .. }
            | ObjectKind::Perpendicular { .. }
            | ObjectKind::PerpendicularBisector { .. }
            | ObjectKind::AngleBisector { .. }
            | ObjectKind::Tangent { .. }
            | ObjectKind::LimitingParallel { .. }
            | ObjectKind::CommonPerpendicular { .. }
            | ObjectKind::TangentAt { .. } => hcurve(&index, id, &positions).is_some(),
            ObjectKind::Arc { .. } | ObjectKind::Sector { .. } | ObjectKind::Semicircle { .. } => {
                harc(&object.kind, &positions).is_some()
            }
            ObjectKind::Circle { .. }
            | ObjectKind::CircleRadius { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::CircleThroughThree { .. } => hcircle(&index, id, &positions).is_some(),
            ObjectKind::Polygon { vertices } => polygon_values(&positions, vertices).is_some(),
            ObjectKind::Horocycle { .. } | ObjectKind::Hypercycle { .. } => {
                cycle(&index, id, &positions).is_some()
            }
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => {
                angle_at(&index, &positions, &object.kind).is_some()
            }
            _ => true,
        }
    }

    /// Whether two hyperbolic shapes (lines, segments or circles) meet in their `index`-th point (used
    /// when creating an intersection).
    pub(crate) fn hyperbolic_curves_meet(
        &self,
        first: ObjectId,
        second: ObjectId,
        index: u8,
    ) -> bool {
        let positions = self.hyperbolic_positions();
        let objects: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        match (
            shape(&objects, first, &positions),
            shape(&objects, second, &positions),
        ) {
            (Some(a), Some(b)) => meet(a, b, index).is_some(),
            _ => conic_meeting(&objects, first, second, &positions, index).is_some(),
        }
    }

    /// Every defined circle of a hyperbolic document, by id.
    pub(crate) fn hyperbolic_circles(&self) -> BTreeMap<ObjectId, HCircle> {
        if !self.is_hyperbolic() {
            return BTreeMap::new();
        }
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        self.objects
            .iter()
            .filter_map(|o| Some((o.id, hcircle(&index, o.id, &positions)?)))
            .collect()
    }

    /// Hyperbolic circles as drawn in the disk: Euclidean `(centre, radius)`, so that drawing and picking
    /// treat them like the circles of the plane.
    pub(crate) fn hyperbolic_circle_images(&self) -> BTreeMap<ObjectId, (Vec2, f64)> {
        self.hyperbolic_circles()
            .into_iter()
            .map(|(id, circle)| (id, circle.euclidean()))
            .collect()
    }

    /// Every angle of a hyperbolic document as `(id, vertex, first, sweep)`: the arm towards the first
    /// point leaves at `first` radians, and the angle opens counter-clockwise by `sweep` (in `[0, 2π)`),
    /// as in the plane. Directions are those of the disk, which is conformal.
    pub fn hyperbolic_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64)> {
        if !self.is_hyperbolic() {
            return Vec::new();
        }
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        self.objects
            .iter()
            .filter_map(|o| {
                let (vertex, from, to) = angle_at(&index, &positions, &o.kind)?;
                let (first, sweep) = o.kind.arc(from.y.atan2(from.x), to.y.atan2(to.x));
                Some((o.id, vertex, first, sweep))
            })
            .collect()
    }

    /// Polylines `(id, [x0, y0, x1, y1, ...])` of every defined line, segment and polygon, at most
    /// `tolerance_px` from the true geodesic on a screen of `pixels_per_unit` pixels per
    /// unit. Lines run to the boundary circle; segments between their end points; a polygon is
    /// the closed outline of its geodesic sides, each vertex listed once.
    pub fn hyperbolic_curves(
        &self,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<(ObjectId, Vec<f64>)> {
        if !self.is_hyperbolic() {
            return Vec::new();
        }
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let mut out = Vec::new();
        for object in &self.objects {
            if let ObjectKind::Sector { .. } = &object.kind {
                if let Some(arc) = harc(&object.kind, &positions) {
                    out.push((
                        object.id,
                        sector_outline(arc, pixels_per_unit, tolerance_px),
                    ));
                }
                continue;
            }
            if let ObjectKind::Polygon { vertices } = &object.kind {
                if let Some(outline) =
                    polygon_outline(&positions, vertices, pixels_per_unit, tolerance_px)
                {
                    out.push((object.id, outline));
                }
                continue;
            }
            if object.kind.is_cycle() {
                if let Some(cycle) = cycle(&index, object.id, &positions) {
                    out.push((object.id, cycle.polyline(pixels_per_unit, tolerance_px)));
                }
                continue;
            }
            if !matches!(
                object.kind,
                ObjectKind::Line { .. }
                    | ObjectKind::Segment { .. }
                    | ObjectKind::Ray { .. }
                    | ObjectKind::Perpendicular { .. }
                    | ObjectKind::PerpendicularBisector { .. }
                    | ObjectKind::AngleBisector { .. }
                    | ObjectKind::Tangent { .. }
                    | ObjectKind::LimitingParallel { .. }
                    | ObjectKind::CommonPerpendicular { .. }
                    | ObjectKind::TangentAt { .. }
            ) {
                continue;
            }
            let Some(curve) = hcurve(&index, object.id, &positions) else {
                continue;
            };
            let (from, to) = match curve.ends {
                Some((a, b)) => (a.position(), b.position()),
                None => {
                    let [e0, e1] = curve.geodesic.ideal_endpoints();
                    (e0, e1)
                }
            };
            let mut points = Vec::new();
            curve
                .geodesic
                .tessellate(from, to, pixels_per_unit, tolerance_px, &mut points);
            out.push((object.id, points));
        }
        out
    }

    /// Polyline of the geodesic through two loose points (a rubber band while a line or
    /// segment is being made). A line runs to the boundary; a segment stops at the points.
    /// Empty when either point is outside the disk or the points coincide.
    pub fn hyperbolic_preview(
        a: Vec2,
        b: Vec2,
        segment: bool,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<f64> {
        let (Ok(a), Ok(b)) = (HPoint::new(a), HPoint::new(b)) else {
            return Vec::new();
        };
        let Ok(geodesic) = a.geodesic_to(b) else {
            return Vec::new();
        };
        let (from, to) = if segment {
            (a.position(), b.position())
        } else {
            let [e0, e1] = geodesic.ideal_endpoints();
            (e0, e1)
        };
        let mut points = Vec::new();
        geodesic.tessellate(from, to, pixels_per_unit, tolerance_px, &mut points);
        points
    }

    /// Polyline of the ray from `start` through `through`, to the boundary circle (rubber band of the
    /// ray tool). Empty when either point is outside the disk or they coincide.
    pub fn hyperbolic_ray_preview(
        start: Vec2,
        through: Vec2,
        pixels_per_unit: f64,
        tolerance_px: f64,
    ) -> Vec<f64> {
        let (Ok(a), Ok(b)) = (HPoint::new(start), HPoint::new(through)) else {
            return Vec::new();
        };
        let (Ok(geodesic), Ok(end)) = (a.geodesic_to(b), a.ray_end(b)) else {
            return Vec::new();
        };
        let mut points = Vec::new();
        geodesic.tessellate(
            a.position(),
            end.position(),
            pixels_per_unit,
            tolerance_px,
            &mut points,
        );
        points
    }

    /// The circle about `center` through `through`, as drawn in the disk (Euclidean centre and radius), for the
    /// rubber band of the circle tool. `None` when either point is outside the disk, they coincide, or the
    /// circle would not fit.
    pub fn hyperbolic_circle_preview(center: Vec2, through: Vec2) -> Option<(Vec2, f64)> {
        let circle =
            HCircle::through(DiskPoint::new(center).ok()?, DiskPoint::new(through).ok()?).ok()?;
        Some(circle.euclidean())
    }

    /// Every arc, sector and semicircle of a hyperbolic document.
    pub(crate) fn hyperbolic_arcs(&self) -> BTreeMap<ObjectId, HArc> {
        if !self.is_hyperbolic() {
            return BTreeMap::new();
        }
        let positions = self.hyperbolic_positions();
        self.objects
            .iter()
            .filter_map(|o| Some((o.id, harc(&o.kind, &positions)?)))
            .collect()
    }

    /// Arcs and semicircles as the Euclidean arcs they are drawn as `(centre, radius, start angle, sweep)`.
    /// (A sector is drawn from its outline, see [`Construction::hyperbolic_curves`].)
    pub(crate) fn hyperbolic_arc_images(&self) -> BTreeMap<ObjectId, (Vec2, f64, f64, f64)> {
        self.hyperbolic_arcs()
            .into_iter()
            .filter(|(id, _)| {
                !matches!(
                    self.get(*id).map(|o| &o.kind),
                    Some(ObjectKind::Sector { .. })
                )
            })
            .map(|(id, arc)| (id, arc.image))
            .collect()
    }

    /// The coordinate (or, on a circle, angle) of the point of curve `curve` nearest to `near`, which
    /// is where a point placed or dragged there goes. `None` when `near` is not in the closed disk or
    /// the curve has no geodesic or circle.
    pub(crate) fn hyperbolic_project(&self, curve: ObjectId, near: Vec2) -> Option<f64> {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        if let Some(conic) = hconic_of(&index, curve, &positions) {
            return conic.project(near);
        }
        if let Some(h) = hcurve(&index, curve, &positions) {
            let foot = h.geodesic.foot_of(near).ok()?;
            return Some(clamp_to_ends(h, h.geodesic.parameter(foot.position())));
        }
        if let Some(cycle) = cycle(&index, curve, &positions) {
            return match cycle.curve {
                Curve::Circle { center, .. } => Some((near - center).y.atan2((near - center).x)),
                Curve::Straight {
                    origin, direction, ..
                } => {
                    let d = near - origin;
                    let t = (d.x * direction.x + d.y * direction.y)
                        / (direction.length() * direction.length());
                    Some(t.clamp(1.0e-3, 1.0 - 1.0e-3))
                }
                Curve::Conic(_) => None,
            };
        }
        let circle = hcircle(&index, curve, &positions)?;
        let towards = HPoint::new(near).ok()?;
        let on = circle
            .center()
            .beside(towards, circle.radius(), 0.0)
            .ok()?
            .position();
        let c = circle.euclidean().0;
        Some((on - c).y.atan2((on - c).x))
    }

    /// The angle of parallelism at point `p` for the straight `line`, in radians, with the direction of the
    /// middle of its arc.
    pub(crate) fn hyperbolic_parallelism(
        &self,
        p: ObjectId,
        line: ObjectId,
    ) -> Option<(f64, Vec2)> {
        let positions = self.hyperbolic_positions();
        let index: Index = self.objects.iter().map(|o| (o.id, o)).collect();
        let (_, from, _, angle) = parallelism(&index, &positions, p, line)?;
        let middle = from.y.atan2(from.x) + angle / 2.0;
        Some((angle, Vec2::new(middle.cos(), middle.sin())))
    }

    /// Hyperbolic distance between two points of a hyperbolic document: infinite when either is ideal.
    pub fn hyperbolic_distance(&self, a: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.hyperbolic_positions();
        Some(point(&positions, &a)?.distance(point(&positions, &b)?))
    }

    /// Hyperbolic angle in radians at `vertex` between the geodesics towards `a` and `b`.
    pub fn hyperbolic_angle(&self, a: ObjectId, vertex: ObjectId, b: ObjectId) -> Option<f64> {
        let positions = self.hyperbolic_positions();
        disk(&positions, &vertex)?
            .angle(disk(&positions, &a)?, disk(&positions, &b)?)
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity;

    fn doc() -> (Construction, ObjectId, ObjectId, ObjectId, ObjectId) {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let p = c.add_point(Vec2::new(-0.4, -0.3)).unwrap();
        let q = c.add_point(Vec2::new(0.3, -0.5)).unwrap();
        (c, a, b, p, q)
    }

    #[test]
    fn points_are_inside_the_disk_or_ideal_on_its_boundary() {
        let mut c = Construction::new_hyperbolic();
        assert!(c.add_point(Vec2::new(0.2, 0.3)).is_ok());
        // On the boundary circle: an ideal point, stored exactly on the unit circle.
        let rim = c.add_point(Vec2::new(0.6, 0.8 + 1e-14)).unwrap();
        let stored = c.positions()[&rim];
        assert!((stored.length() - 1.0).abs() < 1e-16);
        // Between the disk and its boundary circle, or outside it, there is nothing.
        assert!(c.add_point(Vec2::new(1.0 - 1e-10, 0.0)).is_err());
        assert!(c.add_point(Vec2::new(0.9, 0.9)).is_err());
        let id = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        assert!(c.move_point(id, Vec2::new(2.0, 0.0)).is_err());
        assert!(c.move_point(id, Vec2::new(0.5, 0.5)).is_ok());
        // A point can be dragged out to the rim and back in.
        c.move_point(id, Vec2::new(0.0, -1.0)).unwrap();
        assert!(c.positions()[&id].y == -1.0);
        c.move_point(id, Vec2::new(0.0, -0.5)).unwrap();
    }

    #[test]
    fn ideal_points_end_geodesics_and_have_no_midpoint() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.1)).unwrap();
        let rim = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let other = c.add_point(Vec2::new(-1.0, 0.0)).unwrap();
        let line = c.add_line(a, rim).unwrap();
        let ray = c.add_segment(a, rim).unwrap();
        let full = c.add_segment(rim, other).unwrap();
        // A midpoint of an infinite segment does not exist, and nothing is left behind.
        let before = c.objects().len();
        assert!(c.add_midpoint(a, rim).is_err());
        assert!(c.add_midpoint(rim, other).is_err());
        assert_eq!(c.objects().len(), before);
        // The ray from `a` towards the rim is drawn up to the boundary circle, not past it.
        let curves = c.hyperbolic_curves(300.0, 0.25);
        let polyline = |id| curves.iter().find(|(i, _)| *i == id).unwrap().1.clone();
        let end = |id| {
            let p = polyline(id);
            Vec2::new(p[p.len() - 2], p[p.len() - 1])
        };
        assert!((end(ray) - Vec2::new(1.0, 0.0)).length() < 1e-9);
        assert!((end(full) - Vec2::new(-1.0, 0.0)).length() < 1e-9);
        assert!(polyline(line).len() >= 4);
        // A line may cross the ray; it meets it only inside the ray's extent.
        let q = c.add_point(Vec2::new(0.6, 0.5)).unwrap();
        let r = c.add_point(Vec2::new(0.6, -0.5)).unwrap();
        let across = c.add_line(q, r).unwrap();
        assert!(c.add_intersection(across, ray, 0).is_ok());
        let behind = c.add_point(Vec2::new(-0.5, 0.5)).unwrap();
        let behind2 = c.add_point(Vec2::new(-0.5, -0.5)).unwrap();
        let cross_behind = c.add_line(behind, behind2).unwrap();
        // The ray starts at `a` and goes right: this line is on the other side of its start.
        assert!(c.add_intersection(cross_behind, ray, 0).is_err());
        assert!(c.add_intersection(cross_behind, line, 0).is_ok());
    }

    #[test]
    fn geodesics_sharing_an_ideal_end_do_not_meet_and_perpendiculars_reach_the_rim() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.4)).unwrap();
        let b = c.add_point(Vec2::new(0.2, -0.5)).unwrap();
        let rim = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let l1 = c.add_line(a, rim).unwrap();
        let l2 = c.add_line(b, rim).unwrap();
        // Limiting parallels: asymptotic, they never cross.
        assert!(c.add_intersection(l1, l2, 0).is_err());
        // The perpendicular to a line from an ideal point exists and meets the line.
        let far = c.add_point(Vec2::new(0.0, -1.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let p = c.add_perpendicular(far, line).unwrap();
        assert!(c.add_intersection(p, line, 0).is_ok());
        // ...but not from the line's own end point.
        let [e0, _] = {
            let positions = c.positions();
            let g = DiskPoint::new(positions[&a])
                .unwrap()
                .geodesic_to(DiskPoint::new(positions[&b]).unwrap())
                .unwrap();
            g.ideal_endpoints()
        };
        let end = c.add_point(e0).unwrap();
        assert!(c.add_perpendicular(end, line).is_err());
    }

    #[test]
    fn midpoint_and_distance_are_hyperbolic() {
        let (mut c, a, b, ..) = doc();
        let m = c.add_midpoint(a, b).unwrap();
        let (da, db) = (
            c.hyperbolic_distance(a, m).unwrap(),
            c.hyperbolic_distance(m, b).unwrap(),
        );
        assert!((da - db).abs() < 1e-12);
        // The Euclidean midpoint would be different.
        let euclid = (c.point_position(a).unwrap() + c.point_position(b).unwrap()) * 0.5;
        assert!((c.point_position(m).unwrap() - euclid).length() > 1e-3);
    }

    #[test]
    fn lines_intersect_and_the_point_follows_a_drag() {
        let (mut c, a, b, p, q) = doc();
        let l1 = c.add_line(a, p).unwrap();
        let l2 = c.add_line(b, q).unwrap();
        let x = c.add_intersection(l1, l2, 0).unwrap();
        let before = c.point_position(x).unwrap();
        c.move_point(a, Vec2::new(0.6, 0.0)).unwrap();
        assert_ne!(c.point_position(x).unwrap(), before);
        // The intersection lies on both geodesics.
        let curves = c.hyperbolic_curves(400.0, 0.25);
        assert_eq!(curves.len(), 2);
        assert!(c.add_intersection(l1, l2, 1).is_err());
    }

    #[test]
    fn segments_only_intersect_within_their_extent() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.5, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let u = c.add_point(Vec2::new(0.0, 0.2)).unwrap();
        let v = c.add_point(Vec2::new(0.0, 0.6)).unwrap();
        let long = c.add_segment(a, b).unwrap();
        let short = c.add_segment(u, v).unwrap();
        assert!(c.add_intersection(long, short, 0).is_err());
        let line = c.add_line(u, v).unwrap();
        assert!(c.add_intersection(long, line, 0).is_ok());
    }

    #[test]
    fn perpendicular_is_orthogonal_in_the_disk() {
        let (mut c, a, b, p, _) = doc();
        let line = c.add_line(a, b).unwrap();
        let perp = c.add_perpendicular(p, line).unwrap();
        let foot = c.add_intersection(line, perp, 0).unwrap();
        let angle = c.hyperbolic_angle(a, foot, p).unwrap();
        assert!((angle - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    }

    #[test]
    fn limiting_parallels_pass_through_the_point_and_never_meet_the_line() {
        let (mut c, a, b, p, _) = doc();
        let line = c.add_line(a, b).unwrap();
        let first = c.add_limiting_parallel(p, line, 0).unwrap();
        let second = c.add_limiting_parallel(p, line, 1).unwrap();
        // Both pass through p, differ from each other, and meet the line at no point of the plane.
        let positions = c.hyperbolic_positions();
        let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
        let (g0, g1) = (
            hcurve(&index, first, &positions).unwrap().geodesic,
            hcurve(&index, second, &positions).unwrap().geodesic,
        );
        assert!(g0.contains(positions[&p]) && g1.contains(positions[&p]));
        assert!((g0.ideal_endpoints()[0] - g1.ideal_endpoints()[0]).length() > 1e-6);
        assert!(c.add_intersection(line, first, 0).is_err());
        assert!(c.add_intersection(line, second, 0).is_err());
        // A point on the line has no parallel to it, an index above 1 is refused, and the kind
        // does not exist in the Euclidean plane.
        assert!(c.add_limiting_parallel(a, line, 0).is_err());
        assert!(c.add_limiting_parallel(p, line, 2).is_err());
        let mut plane = Construction::new();
        let (u, v, w) = (
            plane.add_point(Vec2::new(0.0, 0.0)).unwrap(),
            plane.add_point(Vec2::new(1.0, 0.0)).unwrap(),
            plane.add_point(Vec2::new(0.0, 1.0)).unwrap(),
        );
        let l = plane.add_line(u, v).unwrap();
        assert!(plane.add_limiting_parallel(w, l, 0).is_err());
        // Saved and loaded again.
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn unsupported_kinds_are_refused() {
        let (c, a, b, ..) = doc();
        for kind in [
            ObjectKind::Parallel {
                through: a,
                reference: b,
            },
            ObjectKind::Dilate {
                point: a,
                center: b,
                factor: 2.0,
                by: None,
            },
        ] {
            assert!(!c.kind_supported(&kind));
        }
        let circle = ObjectKind::Circle {
            center: a,
            through: b,
        };
        assert!(c.kind_supported(&circle));
        assert!(Construction::new().kind_supported(&circle));
    }

    #[test]
    fn hyperbolic_documents_round_trip_and_reject_foreign_content() {
        let (mut c, a, b, ..) = doc();
        c.add_segment(a, b).unwrap();
        let json = c.to_json().unwrap();
        assert!(json.contains("\"hyperbolic\""));
        assert_eq!(Construction::from_json(&json).unwrap(), c);
        // A parallel (which the disk has no single meaning for) smuggled into a hyperbolic file is
        // rejected, not drawn as Euclidean.
        let bad = json
            .replace("\"type\": \"segment\"", "\"type\": \"parallel\"")
            .replace("\"start\": 1", "\"through\": 1")
            .replace("\"end\"", "\"reference\"");
        assert!(bad.contains("\"parallel\""));
        assert_eq!(
            Construction::from_json(&bad).map_err(|e| e.to_string()),
            Err(
                "invalid project: some of these objects are not supported in hyperbolic geometry"
                    .into()
            )
        );
        // A point outside the disk is rejected.
        let outside = json.replace("\"x\": 0.5", "\"x\": 5.0");
        assert!(Construction::from_json(&outside).is_err());
    }

    /// Hyperbolic distance from the centre of a circle object to a point, through the public engine.
    fn dist(c: &Construction, a: ObjectId, b: ObjectId) -> f64 {
        c.hyperbolic_distance(a, b).unwrap()
    }

    #[test]
    fn circles_are_drawn_as_their_image_and_refuse_what_does_not_fit() {
        let mut c = Construction::new_hyperbolic();
        let center = c.add_point(Vec2::new(0.2, 0.1)).unwrap();
        let on = c.add_point(Vec2::new(0.5, 0.4)).unwrap();
        let rim = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        let circle = c.add_circle(center, on).unwrap();
        let (middle, r) = c.circle_geometries()[&circle];
        // The through point is on the drawn circle (a Euclidean one in the disk), which is not centred on `center`.
        let through = c.positions()[&on];
        assert!(((through - middle).length() - r).abs() < 1e-12);
        assert!((middle - c.positions()[&center]).length() > 1e-3);
        // A circle needs a centre inside the disk and a point that is not at infinity.
        assert_eq!(
            c.add_circle(rim, on),
            Err(GeometryError::DegenerateDefinition)
        );
        assert_eq!(
            c.add_circle(center, rim),
            Err(GeometryError::DegenerateDefinition)
        );
        assert_eq!(
            c.add_circle(center, center),
            Err(GeometryError::IdenticalPoints)
        );
        // The radius is a hyperbolic distance: the circle must still fit in the disk.
        let radius = c.add_circle_radius(center, 0.8).unwrap();
        let (m, r) = c.circle_geometries()[&radius];
        assert!(m.length() + r < 1.0);
        assert!(c.add_circle_radius(center, 30.0).is_err());
        assert!(c.add_circle_radius(center, -1.0).is_err());
        // Nothing is left behind by a refusal.
        let count = c.objects.len();
        assert!(c.add_circle_radius(center, 30.0).is_err());
        assert_eq!(c.objects.len(), count);
    }

    #[test]
    fn a_circle_preview_is_the_circle_the_tool_would_make() {
        let (centre, through) = (Vec2::new(0.2, 0.1), Vec2::new(0.5, 0.4));
        let (middle, r) = Construction::hyperbolic_circle_preview(centre, through).unwrap();
        assert!(((through - middle).length() - r).abs() < 1e-12);
        assert!(Construction::hyperbolic_circle_preview(centre, centre).is_none());
        assert!(Construction::hyperbolic_circle_preview(centre, Vec2::new(0.0, 1.0)).is_none());
        assert!(Construction::hyperbolic_circle_preview(Vec2::new(2.0, 0.0), through).is_none());
    }

    #[test]
    fn a_circle_through_three_points_is_refused_off_a_circle() {
        let mut c = Construction::new_hyperbolic();
        let o = c.add_point(Vec2::ZERO).unwrap();
        let on = c.add_point(Vec2::new(0.4, 0.0)).unwrap();
        let ring = c.add_circle(o, on).unwrap();
        let (mid, r) = c.circle_geometries()[&ring];
        let at = |a: f64| Vec2::new(mid.x + r * a.cos(), mid.y + r * a.sin());
        let (p, q, s) = (
            c.add_point(at(0.4)).unwrap(),
            c.add_point(at(2.5)).unwrap(),
            c.add_point(at(4.3)).unwrap(),
        );
        let three = c.add_circle_three(p, q, s).unwrap();
        let (m3, r3) = c.circle_geometries()[&three];
        assert!((m3 - mid).length() < 1e-9 && (r3 - r).abs() < 1e-9);
        // Three points on one geodesic are on no circle.
        let (x, y, z) = (
            c.add_point(Vec2::new(-0.3, 0.0)).unwrap(),
            c.add_point(Vec2::new(0.1, 0.0)).unwrap(),
            c.add_point(Vec2::new(0.6, 0.0)).unwrap(),
        );
        assert_eq!(
            c.add_circle_three(x, y, z),
            Err(GeometryError::DegenerateDefinition)
        );
    }

    #[test]
    fn circles_meet_lines_and_circles_hyperbolically() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.3, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.3, 0.0)).unwrap();
        let ra = c.add_circle_radius(a, 1.2).unwrap();
        let rb = c.add_circle_radius(b, 1.2).unwrap();
        // The classic construction: two circles centred on both ends meet in two points, each
        // 1.2 from both centres (an equilateral triangle on the segment, in the hyperbolic sense).
        let up = c.add_intersection(ra, rb, 0).unwrap();
        let down = c.add_intersection(ra, rb, 1).unwrap();
        for p in [up, down] {
            assert!((dist(&c, a, p) - 1.2).abs() < 1e-9, "{}", dist(&c, a, p));
            assert!((dist(&c, b, p) - 1.2).abs() < 1e-9);
        }
        assert!((c.positions()[&up].y + c.positions()[&down].y).abs() < 1e-9);
        assert!(c.positions()[&up].y.abs() > 0.1);
        assert_eq!(
            c.add_intersection(ra, rb, 2),
            Err(GeometryError::InvalidIntersectionIndex)
        );
        // A line through the centre meets the circle in two points, both at the radius.
        let line = c.add_line(a, b).unwrap();
        let (left, right) = (
            c.add_intersection(line, ra, 0).unwrap(),
            c.add_intersection(line, ra, 1).unwrap(),
        );
        assert!((dist(&c, a, left) - 1.2).abs() < 1e-9 && (dist(&c, a, right) - 1.2).abs() < 1e-9);
        assert!((c.positions()[&left] - c.positions()[&right]).length() > 0.1);
        // A segment that stops short of the circle does not reach it; two lines still meet only once.
        let stop = c.add_point(Vec2::new(-0.2, 0.0)).unwrap();
        let short = c.add_segment(a, stop).unwrap();
        assert_eq!(
            c.add_intersection(short, ra, 0),
            Err(GeometryError::NoIntersection)
        );
        assert_eq!(
            c.add_intersection(line, line, 0),
            Err(GeometryError::NoIntersection)
        );
        // Two circles that do not touch have no common point.
        let far = c.add_point(Vec2::new(0.9, 0.0)).unwrap();
        let tiny = c.add_circle_radius(far, 0.2).unwrap();
        assert_eq!(
            c.add_intersection(ra, tiny, 0),
            Err(GeometryError::NoIntersection)
        );
        // Moving a centre carries the intersection along, and it stays on both circles.
        c.move_point(b, Vec2::new(0.2, 0.1)).unwrap();
        let p = up;
        assert!((dist(&c, a, p) - 1.2).abs() < 1e-9 && (dist(&c, b, p) - 1.2).abs() < 1e-9);
    }

    #[test]
    fn polygons_have_a_geodesic_outline_and_refuse_to_cross_themselves() {
        let mut c = Construction::new_hyperbolic();
        let ids: Vec<ObjectId> = [(-0.5, -0.4), (0.6, -0.3), (0.5, 0.5), (-0.4, 0.4)]
            .iter()
            .map(|&(x, y)| c.add_point(Vec2::new(x, y)).unwrap())
            .collect();
        let square = c.add_polygon(&ids).unwrap();
        let curves = c.hyperbolic_curves(500.0, 0.25);
        let outline = &curves.iter().find(|(id, _)| *id == square).unwrap().1;
        // Each side bulges: far more vertices than corners, and each corner is on it once.
        assert!(outline.len() / 2 > 4 * 3);
        for id in &ids {
            let p = c.positions()[id];
            let hits = outline
                .chunks(2)
                .filter(|q| (q[0] - p.x).abs() < 1e-12 && (q[1] - p.y).abs() < 1e-12)
                .count();
            assert_eq!(hits, 1);
        }
        // A bow tie crosses itself.
        let tie = [ids[0], ids[2], ids[1], ids[3]];
        assert_eq!(
            c.add_polygon(&tie),
            Err(GeometryError::DegenerateDefinition)
        );
        // Triangles with a vertex at infinity are polygons too.
        let rim = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        assert!(c.add_polygon(&[ids[0], ids[1], rim]).is_ok());
        assert!(c.add_polygon(&[ids[0], ids[1]]).is_err());
    }

    #[test]
    fn angles_are_read_from_the_disk_and_open_counter_clockwise() {
        let mut c = Construction::new_hyperbolic();
        let v = c.add_point(Vec2::new(0.1, 0.1)).unwrap();
        let a = c.add_point(Vec2::new(0.6, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(0.1, 0.6)).unwrap();
        let angle = c.add_angle(a, v, b).unwrap();
        let (_, vertex, first, sweep) = c
            .hyperbolic_angles()
            .into_iter()
            .find(|(id, ..)| *id == angle)
            .unwrap();
        assert_eq!(vertex, Vec2::new(0.1, 0.1));
        let expected = c.hyperbolic_angle(a, v, b).unwrap();
        assert!((sweep - expected).abs() < 1e-9, "{sweep} {expected}");
        assert!(first.is_finite());
        // At the centre of the disk the geodesics are straight: a quarter turn from east to north.
        let o = c.add_point(Vec2::ZERO).unwrap();
        let east = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let north = c.add_point(Vec2::new(0.0, 0.5)).unwrap();
        let right = c.add_angle(east, o, north).unwrap();
        let (_, _, east_first, quarter) = c
            .hyperbolic_angles()
            .into_iter()
            .find(|(id, ..)| *id == right)
            .unwrap();
        assert!(east_first.abs() < 1e-9 && (quarter - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        // The other way round opens the other way.
        let back = c.add_angle(b, v, a).unwrap();
        let (_, _, _, reflex) = c
            .hyperbolic_angles()
            .into_iter()
            .find(|(id, ..)| *id == back)
            .unwrap();
        assert!((reflex + sweep - std::f64::consts::TAU).abs() < 1e-9);
        // The vertex cannot be at infinity; the arms can end there.
        let rim = c.add_point(Vec2::new(0.0, 1.0)).unwrap();
        assert_eq!(
            c.add_angle(a, rim, b),
            Err(GeometryError::DegenerateDefinition)
        );
        assert!(c.add_angle(a, v, rim).is_ok());
    }

    #[test]
    fn the_angle_between_two_lines_is_taken_where_they_cross() {
        let mut c = Construction::new_hyperbolic();
        let p = c.add_point(Vec2::new(-0.5, 0.2)).unwrap();
        let q = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        let line = c.add_line(p, q).unwrap();
        let r = c.add_point(Vec2::new(0.0, 0.6)).unwrap();
        let perp = c.add_perpendicular(r, line).unwrap();
        let right = c.add_line_angle(line, perp).unwrap();
        let (_, vertex, _, sweep) = c
            .hyperbolic_angles()
            .into_iter()
            .find(|(id, ..)| *id == right)
            .unwrap();
        // Perpendicular lines make a right angle (a quarter or three quarters turn, by orientation).
        let quarter = std::f64::consts::FRAC_PI_2;
        assert!(
            (sweep - quarter).abs() < 1e-9 || (sweep - 3.0 * quarter).abs() < 1e-9,
            "{sweep}"
        );
        assert!(vertex.length() < 1.0);
        // Lines that never cross make no angle.
        let s = c.add_point(Vec2::new(-0.6, -0.5)).unwrap();
        let t = c.add_point(Vec2::new(0.6, -0.6)).unwrap();
        let apart = c.add_line(s, t).unwrap();
        assert_eq!(
            c.add_line_angle(line, apart),
            Err(GeometryError::DegenerateDefinition)
        );
        // A hyperbolic quadrilateral's angles sum to less than 2π, which the plane would never give.
        let ids: Vec<ObjectId> = [(-0.5, -0.4), (0.6, -0.3), (0.5, 0.5), (-0.4, 0.4)]
            .iter()
            .map(|&(x, y)| c.add_point(Vec2::new(x, y)).unwrap())
            .collect();
        let sum: f64 = (0..4)
            .map(|i| {
                c.hyperbolic_angle(ids[(i + 3) % 4], ids[i], ids[(i + 1) % 4])
                    .unwrap()
            })
            .sum();
        assert!(sum < std::f64::consts::TAU - 0.05, "{sum}");
    }

    #[test]
    fn hyperbolic_circles_polygons_and_angles_round_trip() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let d = c.add_point(Vec2::new(0.0, 0.5)).unwrap();
        c.add_circle(a, b).unwrap();
        c.add_polygon(&[a, b, d]).unwrap();
        c.add_angle(b, a, d).unwrap();
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_ray_runs_from_its_start_through_the_second_point_to_the_boundary() {
        let (mut c, a, b, ..) = doc();
        let ray = c.add_ray(a, b).unwrap();
        let line = c.hyperbolic_curves(200.0, 0.25);
        let (_, points) = line.iter().find(|(id, _)| *id == ray).unwrap();
        let (first, last) = (
            Vec2::new(points[0], points[1]),
            Vec2::new(points[points.len() - 2], points[points.len() - 1]),
        );
        assert!((first - c.positions()[&a]).length() < 1e-9);
        assert!((last.length() - 1.0).abs() < 1e-9);
        // The other half of the line is not part of the ray: a perpendicular behind its start meets the
        // line but not the ray.
        let whole = c.add_line(a, b).unwrap();
        let behind = c.add_translation(a, b, a).unwrap();
        let across = c.add_perpendicular(behind, whole).unwrap();
        assert!(c.add_intersection(whole, across, 0).is_ok());
        assert!(c.add_intersection(ray, across, 0).is_err());
        let ahead = c.add_translation(b, a, b).unwrap();
        let across = c.add_perpendicular(ahead, whole).unwrap();
        assert!(c.add_intersection(ray, across, 0).is_ok());
    }

    #[test]
    fn bisectors_pass_through_the_midpoint_and_split_the_angle() {
        let (mut c, a, b, p, _) = doc();
        let bisector = c.add_perpendicular_bisector(a, b).unwrap();
        let segment = c.add_segment(a, b).unwrap();
        let mid = c.add_midpoint(a, b).unwrap();
        let cross = c.add_intersection(bisector, segment, 0).unwrap();
        let positions = c.positions();
        assert!((positions[&cross] - positions[&mid]).length() < 1e-9);
        // Reflecting in it swaps the two points.
        let image = c.add_reflection(a, bisector).unwrap();
        assert!((c.positions()[&image] - c.positions()[&b]).length() < 1e-9);
        // The bisector of the angle at `a` meets the opposite side of the triangle a, b, p.
        let angle = c.add_angle_bisector(b, a, p).unwrap();
        let side = c.add_segment(b, p).unwrap();
        assert!(c.add_intersection(angle, side, 0).is_ok());
    }

    #[test]
    fn reflections_rotations_and_translations_keep_hyperbolic_distances() {
        let (mut c, a, b, p, q) = doc();
        let mirror = c.add_line(a, b).unwrap();
        let (rp, rq) = (
            c.add_reflection(p, mirror).unwrap(),
            c.add_reflection(q, mirror).unwrap(),
        );
        assert!(close(
            c.hyperbolic_distance(p, q).unwrap(),
            c.hyperbolic_distance(rp, rq).unwrap()
        ));
        // Reflecting twice gives the point back.
        let back = c.add_reflection(rp, mirror).unwrap();
        assert!((c.positions()[&back] - c.positions()[&p]).length() < 1e-9);
        let (tp, tq) = (
            c.add_rotation(p, a, 70.0).unwrap(),
            c.add_rotation(q, a, 70.0).unwrap(),
        );
        assert!(close(
            c.hyperbolic_distance(p, q).unwrap(),
            c.hyperbolic_distance(tp, tq).unwrap()
        ));
        assert!(close(
            c.hyperbolic_distance(a, p).unwrap(),
            c.hyperbolic_distance(a, tp).unwrap()
        ));
        let (sp, sq) = (
            c.add_translation(p, a, b).unwrap(),
            c.add_translation(q, a, b).unwrap(),
        );
        assert!(close(
            c.hyperbolic_distance(p, q).unwrap(),
            c.hyperbolic_distance(sp, sq).unwrap()
        ));
        let start = c.add_translation(a, a, b).unwrap();
        assert!((c.positions()[&start] - c.positions()[&b]).length() < 1e-9);
        // Dragging the mirror's point moves the image with it.
        let before = c.positions()[&rp];
        c.move_point(a, Vec2::new(0.45, -0.1)).unwrap();
        assert!((c.positions()[&rp] - before).length() > 1e-3);
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_new_constructions_survive_saving_and_loading() {
        let (mut c, a, b, p, _) = doc();
        let line = c.add_line(a, b).unwrap();
        c.add_ray(a, p).unwrap();
        c.add_perpendicular_bisector(a, b).unwrap();
        c.add_angle_bisector(b, a, p).unwrap();
        c.add_reflection(p, line).unwrap();
        c.add_rotation(p, a, 30.0).unwrap();
        c.add_translation(p, a, b).unwrap();
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn arcs_sectors_and_semicircles_follow_the_hyperbolic_circle() {
        let mut c = Construction::new_hyperbolic();
        let o = c.add_point(Vec2::new(0.1, 0.0)).unwrap();
        let s = c.add_point(Vec2::new(0.4, 0.0)).unwrap();
        let e = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let arc = c.add_arc(o, s, e).unwrap();
        let sector = c.add_sector(o, s, e).unwrap();
        let (image, radius, from, sweep) = c.arc_geometries()[&arc];
        // The arc is part of the circle about o through s, drawn as its Euclidean image.
        let ring = HCircle::through(
            DiskPoint::new(Vec2::new(0.1, 0.0)).unwrap(),
            DiskPoint::new(Vec2::new(0.4, 0.0)).unwrap(),
        )
        .unwrap();
        assert!(
            (ring.euclidean().0 - image).length() < 1e-9
                && (ring.euclidean().1 - radius).abs() < 1e-9
        );
        // It starts at s and ends where the ray from o towards e meets the circle (a quarter turn here).
        let start = image + Vec2::new(from.cos(), from.sin()) * radius;
        assert!((start - Vec2::new(0.4, 0.0)).length() < 1e-9);
        let end = image + Vec2::new((from + sweep).cos(), (from + sweep).sin()) * radius;
        assert!(close(
            DiskPoint::new(Vec2::new(0.1, 0.0))
                .unwrap()
                .distance(DiskPoint::new(end).unwrap()),
            ring.radius()
        ));
        // A sector is outlined from the centre to the arc and back.
        let outline = c
            .hyperbolic_curves(300.0, 0.25)
            .into_iter()
            .find(|(id, _)| *id == sector)
            .unwrap()
            .1;
        assert!((Vec2::new(outline[0], outline[1]) - Vec2::new(0.1, 0.0)).length() < 1e-9);
        assert!(outline.len() > 20);
        // Semicircle: the arc from b half way round the midpoint to a, whose hyperbolic length is pi sinh(d/2).
        let (a, b) = (
            c.add_point(Vec2::new(-0.5, -0.4)).unwrap(),
            c.add_point(Vec2::new(0.3, -0.5)).unwrap(),
        );
        let half = c.add_semicircle(a, b).unwrap();
        let length = c.add_measure(Quantity::Length, vec![half]).unwrap();
        let d = c.hyperbolic_distance(a, b).unwrap();
        let value = c
            .measurements(300.0)
            .into_iter()
            .find(|m| m.id == length)
            .unwrap()
            .value
            .unwrap();
        assert!(close(value, std::f64::consts::PI * (d / 2.0).sinh()));
        // The sector's area is (cosh r - 1) per radian of the angle at its centre.
        let area = c.add_measure(Quantity::Area, vec![sector]).unwrap();
        let angle = c.hyperbolic_angle(s, o, e).unwrap();
        let value = c
            .measurements(300.0)
            .into_iter()
            .find(|m| m.id == area)
            .unwrap()
            .value
            .unwrap();
        assert!(close(value, (ring.radius().cosh() - 1.0) * angle));
    }

    #[test]
    fn the_compass_makes_a_circle_of_the_distance_between_two_points() {
        let (mut c, a, b, p, q) = doc();
        let circle = c.add_compass(p, a, b).unwrap();
        let on = c.add_point_on(circle, Vec2::new(0.0, 0.0)).unwrap();
        assert!(close(
            c.hyperbolic_distance(p, on).unwrap(),
            c.hyperbolic_distance(a, b).unwrap()
        ));
        // A regular polygon needs the Euclidean angle sum, so it is not offered here.
        assert!(c.add_regular_polygon(a, q, 5).is_err());
    }

    #[test]
    fn points_slide_along_geodesics_and_circles() {
        let (mut c, a, b, p, _) = doc();
        let line = c.add_segment(a, b).unwrap();
        let on = c.add_point_on(line, Vec2::new(0.35, 0.28)).unwrap();
        let q = c.positions()[&on];
        let g = HPoint::new(c.positions()[&a])
            .unwrap()
            .geodesic_to(HPoint::new(c.positions()[&b]).unwrap())
            .unwrap();
        assert!(g.contains(q));
        // Dragging far beyond the segment stops at its end.
        c.move_point(on, Vec2::new(0.9, -0.2)).unwrap();
        assert!((c.positions()[&on] - c.positions()[&a]).length() < 1e-9);
        let circle = c.add_circle(p, a).unwrap();
        let ring = c.add_point_on(circle, Vec2::new(0.0, 0.0)).unwrap();
        assert!(close(
            c.hyperbolic_distance(p, ring).unwrap(),
            c.hyperbolic_distance(p, a).unwrap()
        ));
        let before = c.positions()[&ring];
        c.move_point(p, Vec2::new(-0.3, -0.2)).unwrap();
        assert!((c.positions()[&ring] - before).length() > 1e-3);
        assert!(close(
            c.hyperbolic_distance(p, ring).unwrap(),
            c.hyperbolic_distance(p, a).unwrap()
        ));
    }

    #[test]
    fn tangents_touch_a_circle_where_the_radius_meets_them_at_right_angles() {
        let (mut c, a, b, p, q) = doc();
        // The circle about p through q; a lies outside it.
        let circle = c.add_circle(p, q).unwrap();
        for which in 0..2 {
            let tangent = c.add_tangent(a, circle, which).unwrap();
            // The touching point is the foot of the perpendicular from the centre; it lies on the circle.
            let perpendicular = c.add_perpendicular(p, tangent).unwrap();
            let touch = c.add_intersection(tangent, perpendicular, 0).unwrap();
            assert!(close(
                c.hyperbolic_distance(p, touch).unwrap(),
                c.hyperbolic_distance(p, q).unwrap()
            ));
        }
        // From a point on the circle there is the tangent at it; inside there is none.
        assert!(c.add_tangent(q, circle, 0).is_ok());
        assert!(c.add_tangent(q, circle, 1).is_err());
        let centre_inside = c
            .add_point(c.positions()[&p] + Vec2::new(0.01, 0.0))
            .unwrap();
        assert!(c.add_tangent(centre_inside, circle, 0).is_err());
        // Tangent at a point of the circle.
        let on = c.add_point_on(circle, Vec2::new(0.9, 0.0)).unwrap();
        let at = c.add_tangent_at(on).unwrap();
        let radius = c.add_line(p, on).unwrap();
        assert!(c.add_intersection(at, radius, 0).is_ok());
        let _ = b;
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_preview_is_a_curved_geodesic_and_rejects_points_outside_the_disk() {
        let line = Construction::hyperbolic_preview(
            Vec2::new(0.5, 0.1),
            Vec2::new(0.1, 0.5),
            false,
            400.0,
            0.25,
        );
        assert!(line.len() > 8, "an arc has many vertices, not two");
        let segment = Construction::hyperbolic_preview(
            Vec2::new(0.5, 0.1),
            Vec2::new(0.1, 0.5),
            true,
            400.0,
            0.25,
        );
        assert_eq!((segment[0], segment[1]), (0.5, 0.1));
        assert!(Construction::hyperbolic_preview(
            Vec2::new(2.0, 0.0),
            Vec2::ZERO,
            true,
            400.0,
            0.25
        )
        .is_empty());
        assert!(
            Construction::hyperbolic_preview(Vec2::ZERO, Vec2::ZERO, true, 400.0, 0.25).is_empty()
        );
    }

    #[test]
    fn euclidean_curve_queries_are_empty_in_a_hyperbolic_document() {
        let (mut c, a, b, ..) = doc();
        c.add_line(a, b).unwrap();
        assert!(c.straight_geometries().is_empty());
        assert!(Construction::new()
            .hyperbolic_curves(400.0, 0.25)
            .is_empty());
    }

    #[test]
    fn a_common_perpendicular_needs_two_lines_that_never_meet() {
        let ideal =
            |degrees: f64| Vec2::new(degrees.to_radians().cos(), degrees.to_radians().sin());
        let mut c = Construction::new_hyperbolic();
        let ends: Vec<_> = [0.0, 180.0, 40.0, 140.0, 90.0, 270.0]
            .iter()
            .map(|d| c.add_point(ideal(*d)).unwrap())
            .collect();
        let axis = c.add_line(ends[0], ends[1]).unwrap();
        let across = c.add_line(ends[2], ends[3]).unwrap();
        let crossing = c.add_line(ends[4], ends[5]).unwrap();
        let common = c.add_common_perpendicular(axis, across).unwrap();
        assert!(c.hyperbolic_curve_defined(common));
        assert!(c.add_common_perpendicular(axis, crossing).is_err());
        assert!(c.add_common_perpendicular(axis, axis).is_err());
        // It follows its lines: move an end and it is still perpendicular to the first line.
        c.move_point(ends[2], ideal(20.0)).unwrap();
        assert!(c.hyperbolic_curve_defined(common));
        // A hyperbolic-only kind is refused elsewhere, and saved and loaded back.
        assert!(
            !Construction::new().kind_supported(&ObjectKind::CommonPerpendicular {
                first: axis,
                second: across
            })
        );
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_locus_in_the_disk_follows_its_moving_point() {
        let mut c = Construction::new_hyperbolic();
        let centre = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let rim = c.add_point(Vec2::new(0.3, 0.0)).unwrap();
        let ring = c.add_circle(centre, rim).unwrap();
        let mover = c.add_point_on(ring, Vec2::new(0.0, 0.3)).unwrap();
        let tracer = c.add_midpoint(mover, centre).unwrap();
        let locus = c.add_locus(tracer, mover).unwrap();
        let outline = &c.conic_geometries()[&locus];
        assert!(outline.len() > 100);
        // Every traced point is half way to the centre of the circle: a smaller circle about the origin.
        let radii: Vec<f64> = outline
            .iter()
            .filter(|p| p.x.is_finite())
            .map(|p| p.length())
            .collect();
        let first = radii[0];
        assert!(first > 0.05 && first < 0.3);
        assert!(radii.iter().all(|r| (r - first).abs() < 1e-9));
    }
}

#[cfg(test)]
mod conic_tests {
    use super::*;

    #[test]
    fn conics_meet_lines_circles_and_each_other_and_carry_points_and_tangents() {
        let mut c = Construction::new_hyperbolic();
        let mut at = |x: f64, y: f64| c.add_point(Vec2::new(x, y)).unwrap();
        let (f1, f2, t) = (at(-0.3, 0.0), at(0.3, 0.0), at(0.0, 0.3));
        let (a, b) = (at(-0.6, -0.05), at(0.6, 0.05));
        let (o, r) = (at(0.45, 0.0), at(0.6, 0.0));
        let (g1, g2, s) = (at(0.0, -0.35), at(0.0, 0.35), at(0.12, 0.05));
        let ellipse = c.add_ellipse(f1, f2, t).unwrap();
        let line = c.add_line(a, b).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        let hyperbola = c.add_hyperbola(g1, g2, s).unwrap();
        let crossing = |c: &mut Construction, x: ObjectId, y: ObjectId| {
            (0..8u8)
                .filter_map(|i| c.add_intersection(x, y, i).ok())
                .collect::<Vec<_>>()
        };
        // Through the middle a line crosses the ellipse twice; a small circle at its end crosses it twice; the
        // hyperbola with foci across it crosses it four times, two on each branch.
        let on_line = crossing(&mut c, ellipse, line);
        assert_eq!(on_line.len(), 2, "line");
        assert_eq!(crossing(&mut c, circle, ellipse).len(), 2, "circle");
        let shared = crossing(&mut c, ellipse, hyperbola);
        assert_eq!(shared.len(), 4, "hyperbola");
        // A point on each, and the tangent there.
        let on_ellipse = c.add_point_on(ellipse, Vec2::new(0.1, 0.4)).unwrap();
        let on_hyperbola = c.add_point_on(hyperbola, Vec2::new(0.3, -0.3)).unwrap();
        let touching_ellipse = c.add_tangent_at(on_ellipse).unwrap();
        let touching_hyperbola = c.add_tangent_at(on_hyperbola).unwrap();

        let positions = c.hyperbolic_positions();
        let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
        let d = |id: ObjectId| disk(&positions, &id).unwrap();
        let sum = d(t).distance(d(f1)) + d(t).distance(d(f2));
        let gap = (d(s).distance(d(g1)) - d(s).distance(d(g2))).abs();
        let on_sum = |p: DiskPoint| (p.distance(d(f1)) + p.distance(d(f2)) - sum).abs() < 1e-9;
        let on_gap =
            |p: DiskPoint| ((p.distance(d(g1)) - p.distance(d(g2))).abs() - gap).abs() < 1e-9;
        for id in on_line.iter().chain(&shared) {
            assert!(on_sum(d(*id)), "on the ellipse");
        }
        assert!(shared.iter().all(|id| on_gap(d(*id))), "on the hyperbola");
        assert!(on_sum(d(on_ellipse)) && on_gap(d(on_hyperbola)));
        // A tangent stays on one side of the conic near where it touches.
        for (conic, point, line) in [
            (ellipse, on_ellipse, touching_ellipse),
            (hyperbola, on_hyperbola, touching_hyperbola),
        ] {
            let conic = hconic_of(&index, conic, &positions).unwrap();
            let geodesic = hcurve(&index, line, &positions).unwrap().geodesic;
            let t0 = geodesic.parameter(d(point).position());
            let side = |e: f64| conic.level(geodesic.point_at(t0 + e)).unwrap();
            assert!(
                side(-1e-3) * side(1e-3) > 0.0,
                "the tangent crosses the conic"
            );
            assert!(geodesic.point_at(t0).distance(d(point).position()) < 1e-9);
        }
    }
}

#[cfg(test)]
mod cycle_tests {
    use super::*;
    use crate::measure::Quantity;

    fn hyperbolic(c: &Construction, a: Vec2, b: Vec2) -> f64 {
        assert!(c.is_hyperbolic());
        DiskPoint::new(a)
            .unwrap()
            .distance(DiskPoint::new(b).unwrap())
    }

    #[test]
    fn a_horocycle_touches_the_boundary_and_runs_through_its_point() {
        let mut c = Construction::new_hyperbolic();
        let omega = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(0.2, 0.3)).unwrap();
        let horocycle = c.add_horocycle(omega, p).unwrap();
        let curves = c.hyperbolic_curves(400.0, 0.25);
        let points = &curves.iter().find(|(id, _)| *id == horocycle).unwrap().1;
        // Every drawn point is at one distance from a centre on the radius to omega.
        let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
        let Curve::Circle { center, radius } =
            cycle(&index, horocycle, &c.positions()).unwrap().curve
        else {
            panic!("a circle");
        };
        assert!((center.x + radius - 1.0).abs() < 1e-12 && center.y.abs() < 1e-12);
        assert!((center.distance(c.positions()[&p]) - radius).abs() < 1e-12);
        for at in points.as_chunks::<2>().0 {
            assert!((center.distance(Vec2::new(at[0], at[1])) - radius).abs() < 1e-12);
        }
        // A point put on it stays on it; a centre inside the disk is no horocycle.
        let on = c.add_point_on(horocycle, Vec2::new(0.5, -0.9)).unwrap();
        assert!((center.distance(c.positions()[&on]) - radius).abs() < 1e-12);
        assert!(c.add_horocycle(p, on).is_err());
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap(), c);
    }

    #[test]
    fn a_hypercycle_keeps_one_distance_from_its_line() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.5, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point(Vec2::new(0.1, 0.55)).unwrap();
        let curve = c.add_hypercycle(line, p).unwrap();
        let positions = c.positions();
        let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
        let geodesic = hcurve(&index, line, &positions).unwrap().geodesic;
        let away = |q: Vec2| hyperbolic(&c, q, geodesic.foot_of(q).unwrap().position());
        let wanted = away(positions[&p]);
        let curves = c.hyperbolic_curves(400.0, 0.25);
        let points = &curves.iter().find(|(id, _)| *id == curve).unwrap().1;
        for at in points
            .as_chunks::<2>()
            .0
            .iter()
            .skip(2)
            .take(points.len() / 2 - 4)
        {
            let q = Vec2::new(at[0], at[1]);
            assert!((away(q) - wanted).abs() < 1e-6, "{q:?}");
        }
        // It never meets its line, and a point on the line makes no hypercycle of another kind.
        assert!(c.add_intersection(curve, line, 0).is_err());
    }

    #[test]
    fn the_angle_of_parallelism_follows_the_distance() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.5, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point(Vec2::new(0.0, 0.4)).unwrap();
        let measure = c
            .add_measure(Quantity::ParallelAngle, vec![p, line])
            .unwrap();
        let read = |c: &Construction| {
            c.measurements(400.0)
                .iter()
                .find(|m| m.id == measure)
                .unwrap()
                .value
        };
        // At Euclidean height h above a diameter the distance is 2·atanh h.
        let distance = 2.0 * 0.4f64.atanh();
        let expected = (2.0 * (-distance).exp().atan()).to_degrees();
        assert!((read(&c).unwrap() - expected).abs() < 1e-9);
        let (_, _, _, sweep) = *c
            .hyperbolic_angles()
            .iter()
            .find(|(id, ..)| *id == measure)
            .unwrap();
        assert!((sweep.to_degrees() - expected).abs() < 1e-9);
        // On the line there are no parallels, and no angle.
        c.move_point(p, Vec2::new(0.1, 0.0)).unwrap();
        assert!(read(&c).is_none());
    }

    #[test]
    fn limiting_parallels_keep_their_numbers_as_the_line_crosses_the_centre() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(-0.4, 0.05)).unwrap();
        let b = c.add_point(Vec2::new(0.4, 0.05)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let p = c.add_point(Vec2::new(0.0, 0.6)).unwrap();
        let first = c.add_limiting_parallel(p, line, 0).unwrap();
        let other = c.add_perpendicular(p, line).unwrap();
        let derived = c.add_limiting_parallel(a, other, 0).unwrap();
        let end = |c: &Construction, id: ObjectId| {
            let positions = c.positions();
            let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
            match &index[&id].kind {
                ObjectKind::LimitingParallel {
                    through, reference, ..
                } => {
                    let from = disk(&positions, through).unwrap();
                    parallel_ends(&index, *reference, &positions, from).unwrap()[0]
                }
                _ => unreachable!(),
            }
        };
        let (before, before_derived) = (end(&c, first), end(&c, derived));
        for y in [0.01, 0.0, -0.01, -0.05] {
            c.move_point(a, Vec2::new(-0.4, y)).unwrap();
            c.move_point(b, Vec2::new(0.4, y)).unwrap();
            assert!(end(&c, first).distance(before) < 0.3, "{y}");
            assert!(end(&c, derived).distance(before_derived) < 0.5, "{y}");
        }
    }

    #[test]
    fn tangents_keep_their_numbers_as_the_circle_crosses_the_centre() {
        let mut c = Construction::new_hyperbolic();
        let o = c.add_point(Vec2::new(0.05, -0.2)).unwrap();
        let r = c.add_point(Vec2::new(0.05, -0.05)).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        let p = c.add_point(Vec2::new(0.0, 0.6)).unwrap();
        let tangent = c.add_tangent(p, circle, 0).unwrap();
        // Where the tangent leaves the disk moves a little for a little move of the circle.
        let ends = |c: &Construction| {
            let positions = c.positions();
            let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
            hcurve(&index, tangent, &positions)
                .unwrap()
                .geodesic
                .ideal_endpoints()
        };
        let mut last = ends(&c);
        for step in 1..=40 {
            let y = -0.2 + 0.01 * f64::from(step);
            c.move_point(o, Vec2::new(0.05, y)).unwrap();
            c.move_point(r, Vec2::new(0.05, y + 0.15)).unwrap();
            let now = ends(&c);
            for end in now {
                let jump = end.distance(last[0]).min(end.distance(last[1]));
                assert!(jump < 0.2, "{y}: {jump}");
            }
            last = now;
        }
    }

    #[test]
    fn a_conic_through_five_hyperbolic_points_is_met_and_carries_points() {
        let mut c = Construction::new_hyperbolic();
        let on = [
            (0.5, 0.0),
            (0.1, 0.35),
            (-0.45, 0.1),
            (-0.2, -0.3),
            (0.3, -0.25),
        ];
        let five = on.map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let conic = c.add_conic_through(&five).unwrap();
        // The line through two of its points meets it there and nowhere else.
        let line = c.add_line(five[0], five[2]).unwrap();
        let meets = [0, 1].map(|i| c.add_intersection(line, conic, i).unwrap());
        assert!(c.add_intersection(line, conic, 2).is_err());
        let slides = c.add_point_on(conic, Vec2::new(0.1, 0.35)).unwrap();
        let tangent = c.add_tangent_at(slides).unwrap();
        let at = c.positions();
        for (x, y) in [on[0], on[2]] {
            let p = Vec2::new(x, y);
            assert!(meets.iter().any(|m| at[m].distance(p) < 1e-9));
        }
        assert!(at[&slides].distance(Vec2::new(0.1, 0.35)) < 1e-6);
        assert!(c.hyperbolic_object_defined(tangent));
        // A point near the first stays near it while another of the five is moved.
        let near = c.add_point_on(conic, Vec2::new(0.49, 0.03)).unwrap();
        for step in 1..=30 {
            c.move_point(five[4], Vec2::new(0.3 + 0.01 * f64::from(step), -0.25))
                .unwrap();
            assert!(c.positions()[&near].distance(Vec2::new(0.5, 0.0)) < 0.1);
        }
        assert_eq!(Construction::from_json(&c.to_json().unwrap()).unwrap(), c);
        let line = [(-0.5, 0.0), (0.0, 0.0), (0.4, 0.0), (0.1, 0.5), (0.2, -0.3)];
        let flat = line.map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        assert!(c.add_conic_through(&flat).is_err());
    }

    #[test]
    fn hyperbolic_documents_draw_conics_and_export_them() {
        let mut c = Construction::new_hyperbolic();
        let f1 = c.add_point(Vec2::new(-0.4, 0.0)).unwrap();
        let f2 = c.add_point(Vec2::new(0.4, 0.0)).unwrap();
        let on = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let far = c.add_point(Vec2::new(0.45, 0.3)).unwrap();
        let low = c.add_point(Vec2::new(-0.5, -0.5)).unwrap();
        let line = c.add_line(low, f1).unwrap();
        let ellipse = c.add_ellipse(f1, f2, on).unwrap();
        let hyperbola = c.add_hyperbola(f1, f2, far).unwrap();
        let parabola = c.add_parabola(f2, line).unwrap();
        let outlines = c.conic_geometries();
        for id in [ellipse, hyperbola, parabola] {
            assert!(outlines[&id]
                .iter()
                .all(|p| !p.is_finite() || p.length() < 1.0));
        }
        assert!(
            c.add_parabola(f1, line).is_err(),
            "the focus is on the line"
        );
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back.conic_geometries().len(), 3);
        let svg = crate::export::to_svg(&c, &crate::export::ExportOptions::default()).unwrap();
        assert!(svg.matches("<polyline").count() >= 3);
    }
}
