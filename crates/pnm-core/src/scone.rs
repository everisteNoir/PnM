//! Every conic of the sphere and of the elliptic plane as one kind of curve: the conic through five points,
//! and the ellipse, hyperbola and parabola by foci of [`crate::sconic`].
//!
//! A conic of the sphere is where it meets a quadratic cone `vᵀ M v = 0` with its apex at the centre, so the
//! conic through five points is the projective conic through them, with the points as homogeneous coordinates
//! ([`HConic::through`]). The cone has two nappes, opposite each other: on the sphere the conic is both of its
//! ovals, and in the elliptic plane, where opposite points are one, it is one curve.
//!
//! Each conic is a few branches that a parameter runs along, branch `k` over `k·2π .. (k+1)·2π`: the nappes of
//! a cone, or the ovals of a conic by foci. Where something meets a conic is found along its branches, where a
//! quantity that is zero on the other thing changes sign; this works the same for a line, a circle or another
//! conic.

use crate::projective::{symmetric_eigen, HConic, HPoint};
use crate::sconic::Oval;
use crate::sconstruct::{unit, vec as vector_of};
use crate::space::Vec3;
use crate::{GeometryObject, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE};
use std::collections::HashMap;
use std::f64::consts::TAU;

type Index<'a> = HashMap<ObjectId, &'a GeometryObject>;
type Positions = HashMap<ObjectId, Vec2>;

/// The most points a conic shares with another conic or a circle: two cones meet in four lines, eight points
/// of the sphere.
pub(crate) const MOST_MEETINGS: usize = 8;

/// How many steps along a branch are looked at for where something crosses it.
const STEPS: usize = 360;

/// A quadratic cone through the centre, with the frame of its axes: in it the cone is `a x² + b y² = c z²`.
#[derive(Clone, Copy)]
pub(crate) struct Cone {
    m: HConic,
    e1: Vec3,
    e2: Vec3,
    /// The axis, towards the nappe that parameters `0..2π` run round.
    e3: Vec3,
    a: f64,
    b: f64,
    c: f64,
}

impl Cone {
    /// The cone of the conic `m`; `None` when it has no real point (`M` definite) or is degenerate.
    fn new(m: HConic) -> Option<Self> {
        let (values, vectors) = symmetric_eigen(m.rows());
        let positives = values.iter().filter(|v| **v > 0.0).count();
        if positives == 0 || positives == 3 {
            return None;
        }
        // The eigenvalue whose sign differs from the other two belongs to the axis.
        let odd = if positives == 1 { 1.0 } else { -1.0 };
        let axis = (0..3).find(|i| values[*i] * odd > 0.0)?;
        let [i, j] = match axis {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        let column = |k: usize| Vec3::new(vectors[0][k], vectors[1][k], vectors[2][k]);
        let (a, b, c) = (values[i].abs(), values[j].abs(), values[axis].abs());
        let smallest = RELATIVE_TOLERANCE * a.max(b).max(c);
        if a <= smallest || b <= smallest || c <= smallest {
            return None;
        }
        let (e1, e2) = (column(i), column(j));
        // A right-handed frame, so that the parameter runs anticlockwise about the axis.
        let e3 = e1.cross(e2);
        Some(Self {
            m,
            e1,
            e2,
            e3,
            a,
            b,
            c,
        })
    }

    /// The cone through five points of the sphere, no three of them on one great circle; its axis points
    /// to the nappe of the first.
    pub(crate) fn through(points: [Vec3; 5]) -> Option<Self> {
        let h: Option<Vec<HPoint>> = points
            .iter()
            .map(|p| HPoint::new(p.x, p.y, p.z).ok())
            .collect();
        let cone = Self::new(HConic::through(<[HPoint; 5]>::try_from(h?).ok()?).ok()?)?;
        Some(if cone.e3.dot(points[0]) < 0.0 {
            Self {
                e2: cone.e2.scale(-1.0),
                e3: cone.e3.scale(-1.0),
                ..cone
            }
        } else {
            cone
        })
    }

    /// The point of the first nappe at `t`; the other nappe is its opposite.
    pub(crate) fn point_at(&self, t: f64) -> Vec3 {
        let (x, y, z) = (
            t.cos() / self.a.sqrt(),
            t.sin() / self.b.sqrt(),
            1.0 / self.c.sqrt(),
        );
        let v = self.e1.scale(x).add(self.e2.scale(y)).add(self.e3.scale(z));
        v.scale(1.0 / v.length())
    }

    /// The nappe (0 the first, 1 the other) and the parameter on it of the point of the cone nearest to `p`:
    /// the one straight out from the axis, near enough to start from.
    fn parameter(&self, p: Vec3) -> (usize, f64) {
        let (x, y, z) = (p.dot(self.e1), p.dot(self.e2), p.dot(self.e3));
        let (x, y, other) = if z < 0.0 { (-x, -y, 1) } else { (x, y, 0) };
        (other, (y * self.b.sqrt()).atan2(x * self.a.sqrt()))
    }

    /// `pᵀ M p`: zero on the cone, positive on one side of it and negative on the other.
    fn level(&self, p: Vec3) -> f64 {
        let r = self.m.rows();
        let v = [p.x, p.y, p.z];
        (0..3)
            .map(|i| (0..3).map(|j| v[i] * r[i][j] * v[j]).sum::<f64>())
            .sum()
    }

    /// The normal of the tangent plane at `p`, a point of the conic: the polar of `p`.
    fn tangent_at(&self, p: Vec3) -> Option<Vec3> {
        let r = self.m.rows();
        let row = |i: usize| r[i][0] * p.x + r[i][1] * p.y + r[i][2] * p.z;
        unit(Vec3::new(row(0), row(1), row(2)))
    }
}

/// A conic of the sphere or of the elliptic plane, as the branches a parameter runs along.
pub(crate) enum SConic {
    /// The conic through five points: both nappes of its cone on the sphere, one in the elliptic plane.
    Cone { cone: Cone, nappes: usize },
    /// An ellipse, hyperbola or parabola by foci: one branch for each oval.
    Ovals(Vec<Oval>),
}

/// The conic `id`, or `None` when it is no conic or is degenerate.
pub(crate) fn sconic(
    index: &Index,
    id: ObjectId,
    positions: &Positions,
    elliptic: bool,
) -> Option<SConic> {
    match &index.get(&id)?.kind {
        ObjectKind::ConicFive { points } => {
            let found: Option<Vec<Vec3>> = points.iter().map(|p| vector_of(positions, p)).collect();
            let cone = Cone::through(<[Vec3; 5]>::try_from(found?).ok()?)?;
            let nappes = if elliptic { 1 } else { 2 };
            Some(SConic::Cone { cone, nappes })
        }
        ObjectKind::Ellipse { .. } | ObjectKind::Hyperbola { .. } | ObjectKind::Parabola { .. } => {
            crate::sconic::ovals(index, id, positions, elliptic).map(SConic::Ovals)
        }
        _ => None,
    }
}

impl SConic {
    /// How many branches the parameter runs along: it goes from 0 to this many turns.
    pub(crate) fn branches(&self) -> usize {
        match self {
            Self::Cone { nappes, .. } => *nappes,
            Self::Ovals(ovals) => ovals.len(),
        }
    }

    /// The point at the angle `theta` along branch `k`; `None` where an oval is not defined.
    pub(crate) fn at(&self, k: usize, theta: f64) -> Option<Vec3> {
        match self {
            Self::Cone { .. } => Some(self.at_or_end(k, theta)),
            Self::Ovals(ovals) => ovals.get(k)?.point(theta),
        }
    }

    /// The point at `theta` along branch `k`, or where the way out of an oval's focus ends when it does not
    /// meet the oval there: for drawing up to the ends of what is defined.
    pub(crate) fn at_or_end(&self, k: usize, theta: f64) -> Vec3 {
        match self {
            Self::Cone { cone, .. } => cone.point_at(theta).scale(if k == 0 { 1.0 } else { -1.0 }),
            Self::Ovals(ovals) => ovals[k.min(ovals.len() - 1)].point_or_end(theta),
        }
    }

    /// The branch and the angle along it of the parameter `t`; the end of the last branch is its own.
    fn split(&self, t: f64) -> (usize, f64) {
        let k = ((t / TAU).floor().max(0.0) as usize).min(self.branches() - 1);
        (k, t - k as f64 * TAU)
    }

    /// The parameter of the angle `theta` along branch `k`.
    fn parameter_of(k: usize, theta: f64) -> f64 {
        k as f64 * TAU + theta.rem_euclid(TAU)
    }

    /// The point at the parameter `t`; `None` where an oval is not defined.
    pub(crate) fn point(&self, t: f64) -> Option<Vec3> {
        let (k, theta) = self.split(t);
        self.at(k, theta)
    }

    /// Whether the conic has any point: an oval by foci may be defined in no direction at all.
    pub(crate) fn exists(&self) -> bool {
        match self {
            Self::Cone { .. } => true,
            Self::Ovals(ovals) => ovals.iter().any(|oval| !oval.runs().is_empty()),
        }
    }

    /// The runs `(branch, from, to)` of angles along a branch in which the conic is defined. For an oval this
    /// takes a search; what only asks which side of the conic a point is on uses [`Self::level`] instead.
    pub(crate) fn runs(&self) -> Vec<(usize, f64, f64)> {
        match self {
            Self::Cone { nappes, .. } => (0..*nappes).map(|k| (k, 0.0, TAU)).collect(),
            Self::Ovals(ovals) => ovals
                .iter()
                .enumerate()
                .flat_map(|(k, oval)| oval.runs().into_iter().map(move |(from, to)| (k, from, to)))
                .collect(),
        }
    }

    /// Zero on the conic and of opposite signs on its two sides.
    pub(crate) fn level(&self, p: Vec3) -> f64 {
        match self {
            Self::Cone { cone, .. } => cone.level(p),
            Self::Ovals(ovals) => ovals.iter().map(|o| o.level(p)).product(),
        }
    }

    /// The parameters at which `g` changes sign along the conic, in order: where it crosses what `g` is zero on.
    pub(crate) fn crossings(&self, g: &dyn Fn(Vec3) -> f64) -> Vec<f64> {
        let mut out = Vec::new();
        for (k, from, to) in self.runs() {
            let found = self.crossings_on(k, from, to, g);
            out.extend(found.into_iter().map(|theta| Self::parameter_of(k, theta)));
        }
        out
    }

    /// The angles between `from` and `to` along branch `k` at which `g` changes sign, in order.
    pub(crate) fn crossings_on(
        &self,
        k: usize,
        from: f64,
        to: f64,
        g: &dyn Fn(Vec3) -> f64,
    ) -> Vec<f64> {
        roots(&|t| self.at_or_end(k, t), from, to, g)
    }

    /// The normal of the great circle that touches the conic at `t`.
    pub(crate) fn tangent(&self, t: f64) -> Option<Vec3> {
        let (k, theta) = self.split(t);
        let p = self.at(k, theta)?;
        match self {
            Self::Cone { cone, .. } => cone.tangent_at(p),
            Self::Ovals(_) => {
                // Along the oval, a little each way (or only one way at the end of a run).
                let h = 1.0e-5;
                let before = self.at(k, theta - h).unwrap_or(p);
                let after = self.at(k, theta + h).unwrap_or(p);
                unit(p.cross(after.sub(before)))
            }
        }
    }

    /// The parameter of the point of the conic nearest to `p`; in the elliptic plane `p` stands for its
    /// antipode too.
    pub(crate) fn project(&self, p: Vec3, elliptic: bool) -> Option<f64> {
        let near = |k: usize, theta: f64| {
            self.at(k, theta).map_or(f64::NEG_INFINITY, |q| {
                let d = q.dot(p);
                if elliptic {
                    d.abs()
                } else {
                    d
                }
            })
        };
        let step = TAU / STEPS as f64;
        let (k, theta) = if let Self::Cone { cone, nappes } = self {
            let (k, theta) = cone.parameter(p);
            (k.min(nappes - 1), theta)
        } else {
            let mut best: Option<(usize, f64, f64)> = None;
            for (k, from, to) in self.runs() {
                let along = (to - from) / STEPS as f64;
                for i in 0..=STEPS {
                    let theta = from + along * i as f64;
                    let value = near(k, theta);
                    if best.is_none_or(|(_, _, b)| value > b) {
                        best = Some((k, theta, value));
                    }
                }
            }
            let (k, theta, _) = best?;
            (k, theta)
        };
        let theta = refine(&|t| near(k, t), theta - step, theta + step);
        Some(Self::parameter_of(k, theta))
    }
}

/// The parameters between `from` and `to` at which `g` changes sign along the path `f`, in order.
pub(crate) fn roots(
    f: &dyn Fn(f64) -> Vec3,
    from: f64,
    to: f64,
    g: &dyn Fn(Vec3) -> f64,
) -> Vec<f64> {
    let at = |t: f64| g(f(t));
    let step = (to - from) / STEPS as f64;
    let mut out = Vec::new();
    let mut last = (from, at(from));
    for i in 1..=STEPS {
        let t = from + step * i as f64;
        let here = at(t);
        if last.1 == 0.0 {
            out.push(last.0);
        } else if last.1 * here < 0.0 {
            let (mut low, mut high) = (last.0, t);
            for _ in 0..60 {
                let middle = (low + high) / 2.0;
                if (at(middle) < 0.0) == (last.1 < 0.0) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            out.push((low + high) / 2.0);
        }
        last = (t, here);
    }
    out
}

/// Where the path `f` (a line or a circle) crosses the conic between `from` and `to`, in order along the path.
/// The path is followed and not the conic, whose points may each take a search to find.
pub(crate) fn meet_path(f: &dyn Fn(f64) -> Vec3, from: f64, to: f64, conic: &SConic) -> Vec<Vec3> {
    roots(f, from, to, &|p| conic.level(p))
        .into_iter()
        .map(f)
        .collect()
}

/// Where two conics cross, in order along the first; a conic through five points is followed rather than one
/// by foci, whose points each take a search.
pub(crate) fn meet_conics(first: &SConic, second: &SConic) -> Vec<Vec3> {
    let (along, other) = match (first, second) {
        (SConic::Ovals(_), SConic::Cone { .. }) => (second, first),
        _ => (first, second),
    };
    along
        .crossings(&|p| other.level(p))
        .into_iter()
        .filter_map(|t| along.point(t))
        .collect()
}

/// Where `f`, which has one greatest value between `low` and `high`, has it.
fn refine(f: &dyn Fn(f64) -> f64, low: f64, high: f64) -> f64 {
    let (mut low, mut high) = (low, high);
    for _ in 0..80 {
        let third = (high - low) / 3.0;
        if f(low + third) < f(high - third) {
            low += third;
        } else {
            high -= third;
        }
    }
    (low + high) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Construction;

    fn on(lat: f64, lon: f64) -> Vec3 {
        Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
    }

    fn five() -> [Vec3; 5] {
        [
            on(1.0, 0.0),
            on(0.9, 1.3),
            on(1.2, 2.5),
            on(0.8, 3.9),
            on(1.1, 5.0),
        ]
    }

    #[test]
    fn the_cone_through_five_points_holds_them_and_its_parameters() {
        let cone = Cone::through(five()).unwrap();
        let conic = SConic::Cone { cone, nappes: 2 };
        for p in five() {
            assert!(cone.level(p).abs() < 1e-9);
            let t = conic.project(p, false).unwrap();
            assert!(t < TAU, "the first nappe holds the five points");
            assert!(conic.point(t).unwrap().sub(p).length() < 1e-7);
            // The opposite point is past 2π on the sphere.
            let s = conic.project(p.scale(-1.0), false).unwrap();
            assert!(s >= TAU && conic.point(s).unwrap().add(p).length() < 1e-7);
        }
        for k in 0..12 {
            assert!(cone.level(cone.point_at(f64::from(k))).abs() < 1e-9);
        }
    }

    #[test]
    fn a_great_circle_crosses_both_ovals_and_a_tangent_is_perpendicular() {
        let cone = Cone::through(five()).unwrap();
        let sphere = SConic::Cone { cone, nappes: 2 };
        // A great circle through the pole crosses the oval about it twice, and the opposite oval twice.
        let n = Vec3::new(1.0, 0.0, 0.0);
        let found = sphere.crossings(&|p| p.dot(n));
        assert_eq!(found.len(), 4);
        for t in &found {
            let p = sphere.point(*t).unwrap();
            assert!(cone.level(p).abs() < 1e-9 && p.x.abs() < 1e-9);
        }
        // In the elliptic plane the two ovals are one curve, crossed twice.
        let plane = SConic::Cone { cone, nappes: 1 };
        assert_eq!(plane.crossings(&|p| p.dot(n)).len(), 2);
        // The tangent at a point is perpendicular to it and to the curve there.
        let t = 1.0;
        let (p, normal) = (cone.point_at(t), plane.tangent(t).unwrap());
        let along = cone.point_at(t + 1e-6).sub(cone.point_at(t - 1e-6));
        assert!(normal.dot(p).abs() < 1e-9);
        assert!(normal.dot(along).abs() < 1e-9);
    }

    /// Whether the great circle with normal `n` through `p`, a point of the conic, stays on one side of it
    /// near `p`: whether it touches the conic there.
    fn touches(conic: &SConic, p: Vec3, n: Vec3) -> bool {
        let along = n.cross(p);
        let side = |e: f64| conic.level(p.scale(e.cos()).add(along.scale(e.sin())));
        let (before, after) = (side(-1e-3), side(1e-3));
        before * after > 0.0 && conic.level(p).abs() < 1e-9
    }

    #[test]
    fn conics_meet_lines_circles_and_each_other_and_carry_points_and_tangents() {
        for elliptic in [false, true] {
            let mut c = if elliptic {
                Construction::new_elliptic()
            } else {
                Construction::new_spherical()
            };
            let mut at = |x: f64, y: f64| c.add_point(Vec2::new(x, y)).unwrap();
            let five = [
                at(0.3, 0.0),
                at(0.1, 0.32),
                at(-0.28, 0.12),
                at(-0.2, -0.25),
                at(0.15, -0.3),
            ];
            let (a, b) = (at(-0.05, 0.02), at(0.05, -0.01));
            let (o, r) = (at(0.3, 0.0), at(0.45, 0.0));
            let (f1, f2, t) = (at(-0.3, 0.0), at(0.3, 0.0), at(0.0, 0.2));
            let conic = c.add_conic_through(&five).unwrap();
            let line = c.add_line(a, b).unwrap();
            let circle = c.add_circle(o, r).unwrap();
            let ellipse = c.add_ellipse(f1, f2, t).unwrap();
            let drawn = if elliptic {
                c.elliptic_curves(300.0, 0.25)
            } else {
                c.spherical_curves(300.0, 0.25)
            };
            assert!(drawn.iter().any(|(id, _)| *id == conic), "drawn");
            // Through the middle a line crosses the oval twice (and on the sphere the opposite oval twice).
            let crossing = |c: &mut Construction, x: ObjectId, y: ObjectId| {
                (0..8u8)
                    .filter_map(|i| c.add_intersection(x, y, i).ok())
                    .collect::<Vec<_>>()
            };
            let on_line = crossing(&mut c, conic, line);
            assert_eq!(on_line.len(), if elliptic { 2 } else { 4 }, "line");
            // A small circle about one of the five points crosses near it twice; the ellipse crosses four times.
            assert_eq!(crossing(&mut c, conic, circle).len(), 2, "circle");
            let shared = crossing(&mut c, conic, ellipse);
            assert_eq!(shared.len(), 4, "elliptic {elliptic}: ellipse");
            assert_eq!(
                crossing(&mut c, ellipse, conic).len(),
                4,
                "either way round"
            );

            // A point on each conic, and the tangent there.
            let on_conic = c.add_point_on(conic, Vec2::new(0.35, 0.05)).unwrap();
            let on_ellipse = c.add_point_on(ellipse, Vec2::new(0.0, -0.25)).unwrap();
            c.add_tangent_at(on_conic).unwrap();
            c.add_tangent_at(on_ellipse).unwrap();

            let positions = if elliptic {
                c.elliptic_positions()
            } else {
                c.spherical_positions()
            };
            let index: Index = c.objects.iter().map(|o| (o.id, o)).collect();
            let v = |id: ObjectId| vector_of(&positions, &id).unwrap();
            let five_point = sconic(&index, conic, &positions, elliptic).unwrap();
            let by_foci = sconic(&index, ellipse, &positions, elliptic).unwrap();
            for id in on_line.iter().chain(&shared) {
                assert!(five_point.level(v(*id)).abs() < 1e-9);
            }
            for id in &shared {
                assert!(by_foci.level(v(*id)).abs() < 1e-9);
            }
            for (conic, point) in [(&five_point, on_conic), (&by_foci, on_ellipse)] {
                let ObjectKind::PointOn { parameter, .. } = c.get(point).unwrap().kind else {
                    panic!("a point on the conic");
                };
                let p = conic.point(parameter).unwrap();
                assert!(p.sub(v(point)).length() < 1e-7 || p.add(v(point)).length() < 1e-7);
                assert!(touches(conic, p, conic.tangent(parameter).unwrap()));
            }
        }
    }
}
