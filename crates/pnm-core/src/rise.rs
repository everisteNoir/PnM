//! A curved plane on its way out of its flat picture, for the change between the flat view and space.
//!
//! `rise` goes from 0, the picture of the plane as it is drawn flat, to 1, the surface in space. It belongs to the view and
//! not to the document.
//!
//! * A rectangle whose sides are glued stands upright and is rolled up: first to a tube, and the tube to a ring (see
//!   [`Glue::risen`]);
//! * the curved surfaces of the Riemannian plane go straight up from their chart (see `surfaces::Pose`);
//! * the globe grows out of the plane it is projected to. All the way it is a sphere whose places are projected to the plane as
//!   those of the globe are, `w` to `((1 + r) w, √r (1 − w²)) / (1 + r w²)`: with `r` going to 0 it becomes the plane;
//! * the hemisphere of the projective plane goes out along the lines through its middle until it is the plane they are
//!   projected to, or straight down to the disk;
//! * the quadric of a Cayley–Klein plane does so too (see [`Pair`]).

use crate::ck::Signature;
use crate::ckconstruct::{quadric_axes, QUADRIC_FADE};
use crate::geometry::GeometryFamily;
use crate::polyhedron::Solid;
use crate::quotient::Glue;
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, Vec2, PARAMETER_TOLERANCE};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The parts of the way in which a rectangle is rolled to a tube, and the tube to a ring.
const TUBE_ENDS: f64 = 0.65;
const RING_BEGINS: f64 = 0.25;
/// Farther from the middle of space than this nothing of a globe is seen.
const FAR: f64 = 24.0;
/// The parts of the way in which the picture of a quadric that stands on its side is turned, and its nearer half bends; the
/// farther half has the rest.
const TURN_ENDS: f64 = 0.15;
const NEAR_ENDS: f64 = 0.7;
/// How wide the front is with which the farther half comes, as a part of its way.
const FRONT: f64 = 0.15;

fn mix(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

/// Where the place at `angle` of a circle of radius 1 is when the circle has `share` of its curvature and begins there with
/// the whole of its length: along the way it sets out, and to the side it bends to.
fn bent(angle: f64, share: f64) -> (f64, f64) {
    if share <= PARAMETER_TOLERANCE {
        return (angle, 0.0);
    }
    let (sin, cos) = (angle * share).sin_cos();
    (sin / share, (1.0 - cos) / share)
}

impl Glue {
    /// The place in space above `p` while the rectangle is rolled up to a ring of radius 1 with a tube of radius `tube`.
    pub(crate) fn rolled(self, p: Vec2, tube: f64, rise: f64) -> Vec3 {
        let closed = (rise / TUBE_ENDS).min(1.0);
        let round = ((rise - RING_BEGINS) / (1.0 - RING_BEGINS)).max(0.0);
        let (u, v) = (TAU * p.x / self.width, TAU * p.y / self.height);
        let (up, deep) = bent(v, closed);
        let size = mix(self.height / self.width, tube, closed);
        let (sin, cos) = (u * round).sin_cos();
        let (along, back) = bent(u, round);
        let out = mix(1.0, 1.0 + tube, round);
        Vec3::new(
            (1.0 + tube) * round - back * out - deep * size * cos,
            along * out - deep * size * sin,
            up * size,
        )
    }

    /// The same of a strip that is twisted on its way round, with its rim `band` from the middle.
    pub(crate) fn wound(self, p: Vec2, band: f64, rise: f64) -> Vec3 {
        let u = TAU * p.x / self.width;
        let s = p.y * mix(TAU / self.width, 2.0 * band / self.height, rise);
        let (lean, height) = mix(FRAC_PI_2, u / 2.0, rise).sin_cos();
        let (sin, cos) = (u * rise).sin_cos();
        let (along, back) = bent(u, rise);
        Vec3::new(
            rise - back + s * height * cos,
            along + s * height * sin,
            s * lean,
        )
    }

    /// How many units of the plane one of space is while the rectangle is flat.
    pub(crate) fn unit(self) -> f64 {
        self.width / TAU
    }
}

fn seen(p: &Vec3) -> bool {
    p.length() <= FAR
}

/// Where a place of the unit sphere is on its way from the plane it is projected to from the south pole.
fn blown(p: Vec3, rise: f64) -> Vec3 {
    let below = 1.0 + rise + p.z * (1.0 - rise);
    let out = (1.0 + rise) / below;
    Vec3::new(p.x * out, p.y * out, 2.0 * rise.sqrt() * p.z / below)
}

/// The same of the upper half of it and the plane it is projected to from its middle.
fn spread(p: Vec3, rise: f64) -> Vec3 {
    let out = (rise + (1.0 - rise) * p.z).max(PARAMETER_TOLERANCE).recip();
    Vec3::new(p.x * out, p.y * out, p.z * out - (1.0 - rise))
}

/// From 0 to 1 with a gentle start and end, for the part of the way between `from` and `to`.
fn eased(rise: f64, from: f64, to: f64) -> f64 {
    let t = ((rise - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The quadric of a Cayley–Klein plane, on which each place of the plane is a pair of opposite ones. The nearer half goes out
/// of the flat picture along the lines through the eye the picture is seen from. Once it is in place, the other half spreads
/// from the rim the two have in common, or from its middle where they have none.
#[derive(Clone, Copy)]
struct Pair {
    /// Which axis of the quadric, `X`, `Y` or `W`, stands upright in space.
    up: usize,
    /// How far behind the middle the eye is: 0 for the chart, 1 for the picture that keeps angles.
    eye: f64,
    /// How far the picture has turned in its own plane, for a quadric on which `X` goes up; how far the nearer half has come;
    /// and how much of the other one is there.
    turn: f64,
    near: f64,
    far: f64,
    /// Whether the halves meet, and how far the farther one reaches from there.
    rim: bool,
    reach: f64,
}

impl Pair {
    fn new(plane: Signature, eye: f64, rise: f64) -> Self {
        let (c, up) = quadric_axes(plane);
        let turned = if up == 0 { TURN_ENDS } else { 0.0 };
        Self {
            up,
            eye,
            turn: if up == 0 {
                eased(rise, 0.0, turned)
            } else {
                0.0
            },
            near: eased(rise, turned, NEAR_ENDS),
            far: ((rise - NEAR_ENDS) / (1.0 - NEAR_ENDS)).clamp(0.0, 1.0),
            rim: c[0] > 0.0 || c[1] > 0.0,
            reach: if c[0] >= 0.0 && c[1] >= 0.0 && c[0] + c[1] > 0.0 {
                1.0
            } else {
                QUADRIC_FADE.1
            },
        }
    }

    /// Which coordinate of space `W` is, the way out of the picture.
    fn out(self) -> usize {
        [1, 0, 2][self.up]
    }

    /// `X`, `Y` and `W` of a place on the quadric.
    fn parts(self, p: Vec3) -> [f64; 3] {
        let mut q = [0.0; 3];
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            q[(self.up + 1 + k) % 3] = v;
        }
        q
    }

    /// Whether a place is on the farther half. The sign of a zero tells the half a place on the rim belongs to.
    fn is_far(self, p: Vec3) -> bool {
        self.parts(p)[2].is_sign_negative()
    }

    /// How much of the way over its half a place is, for the front with which the farther one spreads.
    fn along(self, p: Vec3) -> f64 {
        let [x, y, w] = self.parts(p);
        (if self.rim { w.abs() } else { x.hypot(y) }) / self.reach
    }

    /// How far the front has come.
    fn front(self) -> f64 {
        self.far * (1.0 + FRONT)
    }

    /// How much is seen of a place: those of the farther half come as the front passes them.
    fn shown(self, p: Vec3) -> f64 {
        if self.is_far(p) {
            ((self.front() - self.along(p)) / FRONT).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    fn at(self, p: Vec3) -> Vec3 {
        if self.is_far(p) {
            return p;
        }
        self.nearer(p)
    }

    fn nearer(self, p: Vec3) -> Vec3 {
        let [x, y, w] = self.parts(p);
        let (w, near, eye) = (w.max(0.0), self.near, self.eye);
        let out = mix((w + eye) / (1.0 + eye), 1.0, near);
        let out = out.max(PARAMETER_TOLERANCE).recip();
        let (x, y, w) = (x * out, y * out, (w + eye) * out - eye - (1.0 - near));
        match self.up {
            2 => Vec3::new(x, y, w),
            1 => Vec3::new(w, x, y),
            _ => {
                // It is looked at along the y-axis, with `X` to the right at first and upwards then.
                let (sin, cos) = (self.turn * FRAC_PI_2).sin_cos();
                Vec3::new(y * sin - x * cos, w, x * sin + y * cos)
            }
        }
    }

    /// The part of a line of the farther half that the front has passed.
    fn passed(self, run: &[Vec3]) -> Vec<Vec<Vec3>> {
        let front = self.front();
        let mut parts: Vec<Vec<Vec3>> = vec![Vec::new()];
        for (i, p) in run.iter().enumerate() {
            let b = self.along(*p);
            if let Some(from) = i.checked_sub(1).map(|i| run[i]) {
                let a = self.along(from);
                if (a <= front) != (b <= front) {
                    let edge = from.add(p.sub(from).scale((front - a) / (b - a)));
                    parts.last_mut().expect("there is a part").push(edge);
                    if a <= front {
                        parts.push(Vec::new());
                    }
                }
            }
            if b <= front {
                parts.last_mut().expect("there is a part").push(*p);
            }
        }
        parts
    }

    /// A line on the quadric in parts that keep to one half of it, for on the way the halves are apart.
    fn parted(self, run: Vec<Vec3>) -> Vec<Vec<Vec3>> {
        let k = self.out();
        let of = |p: Vec3| [p.x, p.y, p.z][k];
        let mut parts: Vec<Vec<Vec3>> = vec![Vec::new()];
        for p in run {
            let last = parts.last_mut().expect("there is a part");
            if let Some(&from) = last.last() {
                let (a, b) = (of(from), of(p));
                if a.is_sign_negative() != b.is_sign_negative() {
                    let share = if a == b { 0.0 } else { a / (a - b) };
                    let rim = from.add(p.sub(from).scale(share));
                    let on = |side: f64| {
                        let mut q = [rim.x, rim.y, rim.z];
                        q[k] = 0.0_f64.copysign(side);
                        Vec3::new(q[0], q[1], q[2])
                    };
                    last.push(on(a));
                    parts.push(vec![on(b)]);
                }
            }
            parts.last_mut().expect("there is a part").push(p);
        }
        parts
    }
}

impl Construction {
    /// The quadric of the plane on its way.
    fn pair(&self, rise: f64) -> Option<Pair> {
        let eye = self.view_map().conformal().map_or(0.0, |(_, share)| share);
        Some(Pair::new(self.quadric_plane()?, eye, rise))
    }

    /// Lines of a globe on its way out of the plane, without what is too far away to be seen.
    fn rising_runs(&self, runs: Vec<Vec<Vec3>>, rise: f64) -> Vec<Vec<Vec3>> {
        let Some(way) = self.way_up(rise) else {
            return runs;
        };
        let runs = match self.pair(rise) {
            Some(pair) => (runs.into_iter().flat_map(|run| pair.parted(run)))
                .flat_map(|run| match run.first() {
                    Some(p) if pair.is_far(*p) => pair.passed(&run),
                    _ => vec![run],
                })
                .collect(),
            None => runs,
        };
        (runs.into_iter())
            .flat_map(|run| {
                let run: Vec<Vec3> = run.into_iter().map(&way).collect();
                let parts = run.split(|p| !seen(p)).map(<[Vec3]>::to_vec);
                parts.filter(|part| part.len() > 1).collect::<Vec<_>>()
            })
            .collect()
    }

    /// The grid of [`Self::ck_surface_grid`] on that way.
    pub fn rising_grid(&self, rise: f64) -> Vec<Vec<Vec3>> {
        self.rising_runs(self.ck_surface_grid(), rise)
    }

    /// Where the places of a globe or a hemisphere are on the way; `None` where the surface rises otherwise, or not.
    fn way_up(&self, rise: f64) -> Option<Box<dyn Fn(Vec3) -> Vec3>> {
        if rise >= 1.0 || self.is_sphere_space() {
            return None;
        }
        // At 0 the far side would be infinitely far away.
        let rise = rise.max(PARAMETER_TOLERANCE);
        if let Some(pair) = self.pair(rise) {
            return Some(Box::new(move |p| pair.at(p)));
        }
        match self.geometry.family {
            GeometryFamily::Spherical | GeometryFamily::Elliptic => {
                Some(Box::new(move |p| blown(p, rise)))
            }
            GeometryFamily::Projective if !self.projective_disk() => {
                Some(Box::new(move |p| spread(p, rise)))
            }
            GeometryFamily::Projective | GeometryFamily::Inversive => {
                Some(Box::new(move |p| Vec3::new(p.x, p.y, p.z * rise)))
            }
            _ => None,
        }
    }

    /// The rectangle that is rolled up in space.
    fn glue_in_space(&self) -> Option<Glue> {
        if self.is_finite_plane() {
            Some(self.residues().glue())
        } else {
            self.glue()
        }
    }

    /// The items of a globe on its way out of the plane.
    pub fn rising(&self, items: Vec<Item>, rise: f64) -> Vec<Item> {
        let Some(way) = self.way_up(rise) else {
            return items;
        };
        let pair = self.pair(rise);
        let mut out = Vec::with_capacity(items.len());
        for mut item in items {
            match &mut item.kind {
                ItemKind::Point { position } | ItemKind::Label { position } => {
                    item.opacity *= pair.map_or(1.0, |pair| pair.shown(*position));
                    *position = way(*position);
                    if !seen(position) {
                        continue;
                    }
                }
                ItemKind::Polyline { runs } => {
                    *runs = self.rising_runs(std::mem::take(runs), rise);
                }
                ItemKind::Polygon { ring } => {
                    let middle = (ring.iter())
                        .fold(Vec3::new(0.0, 0.0, 0.0), |sum, p| sum.add(*p))
                        .scale(1.0 / ring.len() as f64);
                    item.opacity *= pair.map_or(1.0, |pair| pair.shown(middle));
                    let far = pair.is_some_and(|pair| pair.is_far(middle));
                    for p in ring.iter_mut().filter(|_| !far) {
                        *p = pair.map_or_else(|| way(*p), |pair| pair.nearer(*p));
                    }
                    if !ring.iter().all(seen) {
                        continue;
                    }
                }
                _ => {}
            }
            // The sphere above an inversive plane is no other picture of it: it comes and goes.
            if self.is_inversive() {
                item.opacity *= rise;
            }
            if item.opacity > 0.0 {
                out.push(item);
            }
        }
        out
    }

    /// One place of a globe on its way out of the plane.
    pub fn risen(&self, p: Vec3, rise: f64) -> Vec3 {
        self.way_up(rise).map_or(p, |way| way(p))
    }

    /// How the flat picture lies in space when a surface has not risen yet: how many units of the plane one of space is,
    /// how it stands, and the place that is in the middle. It lies on the ground (0), or stands upright and is looked at along the
    /// x-axis (1), `x` to the right along the y-axis, or along the y-axis (2), `x` to the right against the x-axis. `None` where
    /// nothing is known of it.
    pub fn flat_in_space(&self) -> Option<(f64, u8, Vec2)> {
        let about = Vec2::ZERO;
        if let Some(plane) = self.own_plane() {
            return plane.lies(self);
        }
        if let Some(surface) = self.geometry.surface {
            return Some((surface.unit(), u8::from(surface.glue().is_some()), about));
        }
        if let Some(glue) = self.glue_in_space() {
            return Some((glue.unit(), 1, about));
        }
        if self.is_inversive() {
            return Some((crate::inversive::EQUATOR, 0, about));
        }
        if let Some(solid) = self.geometry.polyhedron {
            return Some((1.0, 0, Solid::of(solid).net_middle()));
        }
        if let Some(pair) = self.pair(0.0) {
            return Some((self.ck_surface_unit(), [2, 1, 0][pair.up], about));
        }
        // In the 3-sphere, too, the flat picture is the plane `z = 0`.
        let one = matches!(
            self.geometry.family,
            GeometryFamily::Spherical | GeometryFamily::Elliptic | GeometryFamily::Projective
        );
        one.then(|| (self.scales().0, 0, about))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{SurfaceConfig, SurfaceKind};
    use crate::surfaces::Pose;

    fn near(a: Vec3, b: Vec3) -> bool {
        a.sub(b).length() < 1e-9
    }

    fn places(glue: Glue) -> Vec<Vec2> {
        (0..=8)
            .flat_map(|i| {
                (0..=8).map(move |j| (f64::from(i) / 8.0 - 0.5, f64::from(j) / 8.0 - 0.5))
            })
            .map(|(x, y)| Vec2::new(x * glue.width, y * glue.height))
            .collect()
    }

    #[test]
    fn a_rectangle_is_rolled_up_from_its_flat_picture_to_the_surface() {
        for c in [
            Construction::new_glued(GeometryFamily::Torus).unwrap(),
            Construction::new_glued(GeometryFamily::Mobius).unwrap(),
            Construction::new_finite(),
        ] {
            let glue = c.glue_in_space().unwrap();
            let unit = c.flat_in_space().unwrap();
            assert_eq!(unit.1, 1);
            for p in places(glue) {
                let flat = Vec3::new(0.0, p.x / unit.0, p.y / unit.0);
                assert!(near(glue.risen(p, 0.0), flat), "{p:?}");
                // Right before the end it is where it will be.
                let gap = glue.risen(p, 1.0 - 1e-9).sub(glue.embed(p)).length();
                assert!(gap < 1e-7, "{p:?} {gap}");
                for step in 0..100 {
                    let rise = f64::from(step) / 100.0;
                    let moved = glue.risen(p, rise).sub(glue.risen(p, rise + 0.01)).length();
                    assert!(moved < 0.25, "{p:?} {rise} {moved}");
                }
            }
        }
    }

    #[test]
    fn curved_surfaces_rise_from_their_chart() {
        for (kind, size) in [
            (SurfaceKind::Wormhole, 1.0),
            (SurfaceKind::Saddle, 0.3),
            (SurfaceKind::Ring, 0.4),
        ] {
            let surface = SurfaceConfig {
                kind,
                size,
                outline: Default::default(),
            };
            let glue = surface.glue();
            for p in [(0.5, 0.2), (-2.0, 1.0), (1.0, -1.5), (3.0, 0.7)] {
                let p = Vec2::new(p.0, p.1);
                let at = |rise: f64| surface.embed(p, Pose { twist: 0.0, rise }, 0);
                let flat = p * (1.0 / surface.unit());
                let flat = match glue {
                    Some(_) => Vec3::new(0.0, flat.x, flat.y),
                    None => Vec3::new(flat.x, flat.y, 0.0),
                };
                assert!(near(at(0.0), flat), "{kind:?} {p:?}");
                assert!(
                    at(1.0 - 1e-9).sub(at(1.0)).length() < 1e-6,
                    "{kind:?} {p:?}"
                );
            }
        }
    }

    #[test]
    fn a_globe_is_a_sphere_all_the_way_from_the_plane() {
        let p =
            |lat: f64, lon: f64| Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
        for lat in [-1.4, -0.6, 0.0, 0.3, 1.2] {
            for lon in [0.1, 2.0, 4.0] {
                let at = p(lat, lon);
                assert!(near(blown(at, 1.0), at));
                assert!(near(
                    spread(p(lat.abs().max(0.1), lon), 1.0),
                    p(lat.abs().max(0.1), lon)
                ));
                let flat = blown(at, 0.0);
                let chart = Vec2::new(at.x, at.y) * (1.0 + at.z).recip();
                assert!(near(flat, Vec3::new(chart.x, chart.y, 0.0)));
                // The top and the bottom are the ends of a diameter.
                for rise in [0.05, 0.4, 0.8] {
                    let (top, low) = (
                        blown(p(FRAC_PI_2, 0.0), rise),
                        blown(p(-FRAC_PI_2, 0.0), rise),
                    );
                    let middle = top.add(low).scale(0.5);
                    let radius = top.sub(low).length() / 2.0;
                    let away = blown(at, rise).sub(middle).length();
                    assert!(
                        (away - radius).abs() < 1e-9 * radius,
                        "{rise} {away} {radius}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_quadric_parts_from_the_picture_of_its_plane() {
        // All ways its axis can stand, in the chart, between the pictures and in the one that keeps angles.
        for (k1, k2) in [
            (0.0, 0.0),
            (0.0, -1.0),
            (1.0, 0.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (-1.0, -1.0),
        ] {
            for eye in [0.0, 0.4, 1.0] {
                let plane = crate::ck::Signature::new(k1, k2).unwrap();
                let up = quadric_axes(plane).1;
                for (x, y) in [(0.3, 0.2), (-0.5, 0.1), (0.2, -0.6), (0.0, 0.0)] {
                    let q = 1.0 + k1 * (k2 * x * x + y * y);
                    let on = [x, y, 1.0].map(|v| v / q.sqrt());
                    let p = Vec3::new(on[(up + 1) % 3], on[(up + 2) % 3], on[up]);
                    let pair = |rise: f64| Pair::new(plane, eye, rise);
                    let at = |p: Vec3, rise: f64| pair(rise).at(p);
                    let flat = plane.pictured(Vec2::new(x, y).into(), eye);
                    let flat = match up {
                        2 => Vec3::new(flat.x, flat.y, 0.0),
                        1 => Vec3::new(0.0, flat.x, flat.y),
                        _ => Vec3::new(-flat.x, 0.0, flat.y),
                    };
                    assert!(near(at(p, 0.0), flat), "{k1} {k2} {eye} {x} {y}");
                    assert!(near(at(p, 1.0), p), "{k1} {k2} {eye} {x} {y}");
                    // The other half is where it stays, and comes when the nearer one is in place.
                    let other = p.scale(-1.0);
                    assert_eq!(pair(0.0).shown(p), 1.0);
                    assert_eq!(pair(NEAR_ENDS).shown(other), 0.0);
                    assert!(near(at(p, NEAR_ENDS), p));
                    assert!(pair(1.0).shown(other) > 1.0 - 1e-9);
                    for step in 0..100 {
                        let rise = f64::from(step) / 100.0;
                        let moved = at(p, rise).sub(at(p, rise + 0.01)).length();
                        assert!(moved < 0.2, "{k1} {k2} {eye} {x} {y} {rise} {moved}");
                        assert!(near(at(other, rise), other));
                        let came = pair(rise + 0.01).shown(other) - pair(rise).shown(other);
                        assert!((0.0..0.35).contains(&came), "{rise} {came}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_through_infinity_is_parted_and_closes_again() {
        let mut c = Construction::new_cayley_klein(1.0, 0.0).unwrap();
        let a = c.add_point(Vec2::new(0.2, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.6)).unwrap();
        c.add_line(a, b).unwrap();
        let unit = c.ck_surface_unit();
        let items = c.ck_surface_items(unit);
        assert_eq!(c.rising(items.clone(), 1.0), items);
        let runs = |items: &[Item]| -> Vec<Vec<Vec3>> {
            (items.iter())
                .filter_map(|item| match &item.kind {
                    ItemKind::Polyline { runs } => Some(runs.clone()),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let longest = |runs: &[Vec<Vec3>]| {
            (runs.iter())
                .flat_map(|run| run.windows(2).map(|w| w[0].sub(w[1]).length()))
                .fold(0.0, f64::max)
        };
        let before = longest(&runs(&items));
        // From the flat picture on only one half is there, until it is in place.
        let near_half = runs(&c.rising(items.clone(), NEAR_ENDS));
        assert!(near_half.iter().flatten().all(|p| p.y >= 0.0));
        let nearly = runs(&c.rising(items.clone(), 1.0 - 1e-9));
        assert!(longest(&nearly) < before + 1e-6);
        // The ends that met before still do.
        let ends: Vec<Vec3> = nearly.iter().flat_map(|r| [r[0], r[r.len() - 1]]).collect();
        for (i, p) in ends.iter().enumerate() {
            let other = |(j, q): (usize, &Vec3)| i != j && p.sub(*q).length() < 1e-6;
            assert!(ends.iter().enumerate().any(other), "{p:?}");
        }
        for rise in [0.0, 0.2, 0.6] {
            assert!(runs(&c.rising(items.clone(), rise))
                .iter()
                .flatten()
                .all(seen));
        }
    }

    #[test]
    fn what_goes_far_away_on_the_way_is_left_out() {
        let mut c = Construction::new_spherical();
        c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        // Near the south pole.
        c.add_point(Vec2::new(900.0, 0.0)).unwrap();
        let items = c.spherical_items();
        let points = |items: &[Item]| {
            (items.iter())
                .filter(|item| matches!(item.kind, ItemKind::Point { .. }))
                .count()
        };
        assert_eq!(points(&items), 2);
        assert_eq!(points(&c.rising(items.clone(), 0.0)), 1);
        assert_eq!(c.rising(items.clone(), 1.0), items);
        let all = c.rising(items, 0.0);
        let far = |item: &Item| match &item.kind {
            ItemKind::Polyline { runs } => runs.iter().flatten().any(|p| p.length() > FAR),
            _ => false,
        };
        assert!(!all.iter().any(far));
    }
}
