//! The hyperbolic plane on a surface in space: the hemisphere, the hyperboloid and the pseudosphere, beside the
//! flat disk of the ball view. The first three are pictures of one plane seen from the point `(0, 0, -1)`: the
//! disk point `p` goes to `(s p, s - 1)`, with `1 / s = 1` on the disk, `(1 + |p|²) / 2` on the hemisphere and
//! `(1 - |p|²) / 2` on the hyperboloid. The pseudosphere is the upper half plane above a horocycle, rolled up.
//!
//! One picture turns into another along one of four ways, each continuous from end to end:
//!
//! * disk and hemisphere: evenly from the one `1 / s` to the other, inside the ball;
//! * hemisphere and hyperboloid: the same, so the dome flattens out and bends the other way;
//! * hyperboloid and disk: the bowl closes into the lower half of the sphere through the quadrics
//!   `ρ² = 2h − K h²`, `K` from −1 to 1, and what is on it then rises to the equator;
//! * hemisphere and pseudosphere: the dome opens (from a point of its rim) into the upright half plane, and that
//!   sheet rolls up.
//!
//! Any other pair goes by way of the hemisphere.

use crate::carry::{turned_arrows, CARRIED_LENGTH};
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE};
use std::f64::consts::{PI, TAU};

/// The hyperboloid is shown up to this height, a bowl with a rim like the hemisphere's; what is higher, farther
/// out in the plane, is left off.
const HEIGHT_CAP: f64 = 6.0;
/// The height the view of the hyperboloid is centred and fitted by: the whole bowl.
const HEIGHT_FRAME: f64 = HEIGHT_CAP;
/// A lifted side is halved while its middle stands farther than this from the straight piece.
const LIFT_SLACK: f64 = 0.001;
const MAX_SPLITS: u32 = 10;
/// Rows of small flat triangles in each wedge of a filled shape.
const ROWS: usize = 6;
/// The share of the way from the hyperboloid to the disk spent closing the bowl; the rest raises it.
const CLOSING: f64 = 0.6;
/// The height of the half plane, in its own units, at the edge of the pseudosphere: the strip shown is above it.
const HORN_BASE: f64 = 0.5;
/// The size on screen of one unit of the flat sheet on its way to being rolled.
const SHEET: f64 = 0.22;
/// The radius of the pseudosphere at that edge.
const HORN_SIZE: f64 = 1.0;
/// The pseudosphere is shown up to this many times the height of its edge, fading out on the way.
const HORN_CAP: f64 = 64.0;
/// The part of that the dome opens into and the view is centred by; the rest grows out of it as it rolls.
const HORN_FRAME: f64 = 8.0;
/// How far to either side the rolled sheet reaches. What goes high up the horn winds round it many times there,
/// where it has faded, so no line stops short in plain sight.
const HORN_WIND: f64 = HORN_CAP;
/// How far to either side the sheet reaches while still flat: once round each way.
const HORN_REACH: f64 = TAU;
/// Added to the ids of the objects of the space while they fade, so they are not taken for objects of the plane.
pub const FADING_SOLIDS: u32 = 1 << 30;

/// A picture of the plane in space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// The disk itself, flat.
    Disk,
    Hemisphere,
    Hyperboloid,
    Pseudosphere,
}

impl Surface {
    /// The height put at the middle of the view, so the surface turns about its own centre.
    fn middle(self) -> f64 {
        match self {
            Self::Hyperboloid => (1.0 + HEIGHT_FRAME) / 2.0,
            _ => 0.0,
        }
    }
}

/// One of the four ways, named by its ends; a fraction of 0 is the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Dome,
    Bend,
    Close,
    Roll,
}

/// A surface, or a moment on the way from one to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lift {
    way: Way,
    u: f64,
    /// The surface arrived at.
    to: Surface,
    settled: bool,
    /// Whether it comes from the flat picture of the plane, so that nothing of the ball is there.
    plain: bool,
}

/// The stretch of the route from `from` to `to`, `share` of it done, when the two are neighbours.
fn leg(from: Surface, to: Surface, share: f64) -> Option<(Way, f64)> {
    use Surface::{Disk, Hemisphere, Hyperboloid, Pseudosphere};
    Some(match (from, to) {
        (Disk, Hemisphere) => (Way::Dome, share),
        (Hemisphere, Disk) => (Way::Dome, 1.0 - share),
        (Hemisphere, Hyperboloid) => (Way::Bend, share),
        (Hyperboloid, Hemisphere) => (Way::Bend, 1.0 - share),
        (Hyperboloid, Disk) => (Way::Close, share),
        (Disk, Hyperboloid) => (Way::Close, 1.0 - share),
        (Hemisphere, Pseudosphere) => (Way::Roll, share),
        (Pseudosphere, Hemisphere) => (Way::Roll, 1.0 - share),
        _ => return None,
    })
}

/// How far the sheet of the pseudosphere reaches: what the disk point is in the half plane, in the units of
/// the sheet, `(across, up)`; `None` for the point at infinity.
fn sheet(p: Vec2) -> Option<(f64, f64)> {
    let d = (1.0 - p.x) * (1.0 - p.x) + p.y * p.y;
    (d > 1e3 * RELATIVE_TOLERANCE).then(|| {
        let across = -2.0 * p.y / d;
        let up = (1.0 - p.x * p.x - p.y * p.y).max(0.0) / d;
        (across / HORN_BASE, up / HORN_BASE)
    })
}

/// The disk point of the half-plane point `(across, up)` in the units of the sheet.
fn unsheet(across: f64, up: f64) -> Vec2 {
    let (x, y) = (across * HORN_BASE, up * HORN_BASE);
    let d = x * x + (y + 1.0) * (y + 1.0);
    Vec2::new((x * x + y * y - 1.0) / d, -2.0 * x / d)
}

/// The height of the pseudosphere above its edge, at `up` times the height of the edge in the half plane.
fn horn_height(up: f64) -> f64 {
    let up = up.max(1.0);
    HORN_SIZE * (up.acosh() - (1.0 - 1.0 / (up * up)).max(0.0).sqrt())
}

impl Lift {
    pub fn between(from: Surface, to: Surface, fraction: f64) -> Self {
        let t = fraction.clamp(0.0, 1.0);
        let settled = from == to || t >= 1.0;
        let (way, u) = if settled {
            match to {
                Surface::Disk => (Way::Dome, 0.0),
                Surface::Hemisphere => (Way::Dome, 1.0),
                Surface::Hyperboloid => (Way::Bend, 1.0),
                Surface::Pseudosphere => (Way::Roll, 1.0),
            }
        } else {
            leg(from, to, t).unwrap_or_else(|| {
                // By way of the hemisphere: half the time on each stretch.
                let (a, b) = (from, Surface::Hemisphere);
                let found = if t < 0.5 {
                    leg(a, b, 2.0 * t)
                } else {
                    leg(b, to, 2.0 * t - 1.0)
                };
                found.unwrap_or((Way::Dome, 1.0))
            })
        };
        Self {
            way,
            u,
            to,
            settled,
            plain: false,
        }
    }

    /// The plane on its way out of its flat picture, `fraction` of it done.
    pub fn rising(to: Surface, fraction: f64) -> Self {
        Self {
            plain: fraction < 1.0,
            ..Self::between(Surface::Disk, to, fraction)
        }
    }

    /// The scale the outlines of the plane are made for before they are lifted. Near its cap the hyperboloid
    /// rises so steeply that a small error in the disk is a large one on it.
    fn outline_scale(self) -> f64 {
        let steep = match self.way {
            Way::Bend => self.u > 0.5,
            Way::Close => self.u < CLOSING,
            Way::Roll => self.u > 0.0,
            Way::Dome => false,
        };
        if steep {
            2000.0
        } else {
            600.0
        }
    }

    /// Whether this is the flat disk and nothing is on the way.
    pub fn is_flat(self) -> bool {
        self.settled && self.to == Surface::Disk
    }

    /// The scale along the line from `(0, 0, -1)` through the disk point, and the height, of the dome and the
    /// bowl of the hyperboloid and every shape between them.
    fn bent(u: f64, r2: f64, cap: f64) -> Option<(f64, f64)> {
        let (dome, bowl) = ((1.0 + r2) / 2.0, (1.0 - r2) / 2.0);
        let nearness = dome + (bowl - dome) * u;
        let s = 1.0 / nearness;
        (nearness > 0.0 && s * s * r2 <= cap * cap - 1.0 + 1e-9).then_some((s, s - 1.0))
    }

    /// The height at the middle of the view while the dome bends into the bowl: the shape stays about the
    /// centre and does not wander up or down.
    fn bend_offset(u: f64) -> f64 {
        let mean = |u: f64| {
            let height = |r: f64| Self::bent(u, r * r, HEIGHT_FRAME).map(|(_, z)| z);
            let (mut low, mut high) = (0.0, 1.0);
            if height(1.0).is_none() {
                for _ in 0..40 {
                    let middle = (low + high) / 2.0;
                    if height(middle).is_some() {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                high = low;
            }
            (height(0.0).unwrap_or(0.0) + height(high).unwrap_or(0.0)) / 2.0
        };
        let aside = |u: f64, s: Surface| mean(u) - s.middle();
        mean(u)
            - (aside(0.0, Surface::Hemisphere) * (1.0 - u) + aside(1.0, Surface::Hyperboloid) * u)
    }

    /// Where the disk point `p` is in space; `None` where the surface shown does not reach.
    pub fn point(self, p: Vec2) -> Option<Vec3> {
        let r2 = p.x * p.x + p.y * p.y;
        if r2 > 1.0 + 1e3 * RELATIVE_TOLERANCE {
            return None;
        }
        let u = self.u;
        let scaled = |s: f64, z: f64| Some(Vec3::new(s * p.x, s * p.y, z));
        match self.way {
            Way::Dome => {
                let s = 1.0 / (1.0 + ((1.0 + r2) / 2.0 - 1.0) * u);
                scaled(s, s - 1.0)
            }
            Way::Bend => {
                let (s, z) = Self::bent(u, r2, HEIGHT_CAP)?;
                scaled(s, z - Self::bend_offset(u))
            }
            Way::Close if u < CLOSING => {
                let k = -1.0 + 2.0 * u / CLOSING;
                let nearness = (1.0 + k * r2) / 2.0;
                if nearness <= 0.0 {
                    return None;
                }
                let h = r2 / nearness;
                if h > HEIGHT_CAP - 1.0 + 1e-9 {
                    return None;
                }
                // The shape comes to have its rim in the middle of the view, from having its middle there.
                let tall = (2.0 / (1.0 + k).max(1e-12)).min(HEIGHT_FRAME - 1.0);
                scaled(1.0 / nearness, h - tall * (0.5 + 0.25 * (k + 1.0)))
            }
            Way::Close => {
                let w = (u - CLOSING) / (1.0 - CLOSING);
                let dome = (1.0 + r2) / 2.0;
                let s = 1.0 / (dome + (1.0 - dome) * w);
                scaled(s, 1.0 - s)
            }
            Way::Roll => self.rolled(p, r2),
        }
    }

    /// The way from the hemisphere to the pseudosphere.
    fn rolled(self, p: Vec2, r2: f64) -> Option<Vec3> {
        let dome_s = 2.0 / (1.0 + r2);
        let dome = Vec3::new(dome_s * p.x, dome_s * p.y, dome_s - 1.0);
        if self.u <= 0.0 {
            return Some(dome);
        }
        // How far the dome has opened; what the pseudosphere has no room for is trimmed away as it does.
        let open = (2.0 * self.u).min(1.0);
        let (across, up) = sheet(p)?;
        let slack = 1.0 + 1e-6;
        // The edge at infinity stays a moment, then the trimming comes up from it to the horocycle.
        let floor = ((open - 0.2) / 0.8).max(0.0);
        let roll = (2.0 * self.u - 1.0).max(0.0);
        if up * slack < floor
            || up * open > Self::horn_top(roll) * slack
            || across.abs() * open > Self::horn_reach(roll) * slack
        {
            return None;
        }
        let tall = SHEET * HORN_FRAME / 2.0;
        if self.u <= 0.5 {
            // Slow to start: what is near the point at infinity swings far, and only as the trimming allows.
            let weight = open * open * (3.0 - 2.0 * open);
            let flat = Vec3::new(0.0, -across * SHEET, up * SHEET - tall);
            return Some(dome.scale(1.0 - weight).add(flat.scale(weight)));
        }
        // Each level of the sheet keeps to a circle whose curvature grows to that of the pseudosphere's.
        let up = up.max(1.0);
        let radius = HORN_SIZE / up;
        let unit = SHEET + (radius - SHEET) * roll;
        let curve = roll / radius;
        let angle = curve * unit * across;
        let (side, depth) = if curve > 1e-9 {
            (angle.sin() / curve, (1.0 - angle.cos()) / curve)
        } else {
            (unit * across, 0.0)
        };
        Some(Vec3::new(
            depth - roll * radius,
            -side,
            Self::rolled_height(up, roll),
        ))
    }

    /// How far up the half plane is shown when the sheet is `roll` of the way rolled.
    fn horn_top(roll: f64) -> f64 {
        HORN_FRAME + (HORN_CAP - HORN_FRAME) * roll * roll * roll
    }

    /// How far to either side it is shown: once each way round while flat, far round once rolled.
    fn horn_reach(roll: f64) -> f64 {
        HORN_REACH + (HORN_WIND - HORN_REACH) * roll * roll * roll
    }

    /// The height in space of the level `up` of the sheet, `roll` of the way rolled.
    fn rolled_height(up: f64, roll: f64) -> f64 {
        let flat = SHEET * HORN_FRAME / 2.0;
        let middle = flat + (horn_height(HORN_FRAME) / 2.0 - flat) * roll;
        SHEET * up + (horn_height(up) - SHEET * up) * roll - middle
    }

    /// The heights in space between which what goes on forever fades out: all of it shows below the first and
    /// nothing above the second. `None` where the surface is all there.
    pub fn fade(self) -> Option<(f64, f64)> {
        let u = self.u;
        match self.way {
            // The bowl ends at its rim, all of it there: nothing fades once it has settled.
            Way::Bend if u > 0.0 => Some((6.0 - 3.5 * u, 8.0 - 3.5 * u)),
            Way::Close if u < CLOSING => {
                let a = u / CLOSING;
                Some((2.5 + 3.5 * a, 4.5 + 3.5 * a))
            }
            Way::Roll if u > 0.5 => {
                let roll = 2.0 * u - 1.0;
                let top = Self::rolled_height(Self::horn_top(roll), roll);
                Some((top - (top - 0.3) * roll, top))
            }
            _ => None,
        }
    }

    /// The disk point under the ray from `origin` along `direction`, on the surface arrived at: the nearest
    /// place where the ray meets it. `None` when it misses, and on the flat disk, which is not clicked this way.
    /// The pseudosphere shows many places of the plane at one spot: the one nearest `near` is taken.
    pub fn under(self, origin: Vec3, direction: Vec3, near: Option<Vec2>) -> Option<Vec2> {
        if self.to == Surface::Pseudosphere {
            return Self::under_horn(self.to, origin, direction, near);
        }
        let o = Vec3::new(origin.x, origin.y, origin.z + self.to.middle());
        let d = direction;
        // The quadric `z² ∓ (x² + y²)`, with the sign of the surface; the sphere is `x² + y² + z² = 1`.
        let sign = match self.to {
            Surface::Hemisphere => 1.0,
            Surface::Hyperboloid => -1.0,
            Surface::Disk | Surface::Pseudosphere => return None,
        };
        let a = d.z * d.z + sign * (d.x * d.x + d.y * d.y);
        let b = 2.0 * (o.z * d.z + sign * (o.x * d.x + o.y * d.y));
        let c = o.z * o.z + sign * (o.x * o.x + o.y * o.y) - 1.0;
        let roots = if a.abs() <= RELATIVE_TOLERANCE * d.dot(d) {
            [-c / b, f64::NAN]
        } else {
            let under = b * b - 4.0 * a * c;
            if under < 0.0 {
                return None;
            }
            let root = under.sqrt();
            [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)]
        };
        let (low, high) = match self.to {
            Surface::Hemisphere => (0.0, 1.0),
            _ => (1.0, HEIGHT_CAP),
        };
        roots
            .into_iter()
            .filter(|t| t.is_finite() && *t > 0.0)
            .map(|t| (t, o.add(d.scale(t))))
            .filter(|(_, at)| at.z >= low - 1e-9 && at.z <= high + 1e-9)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, at)| Vec2::new(at.x / (1.0 + at.z), at.y / (1.0 + at.z)))
    }

    /// The ray against a fine mesh of the pseudosphere, once round.
    fn under_horn(to: Surface, origin: Vec3, direction: Vec3, near: Option<Vec2>) -> Option<Vec2> {
        const ROUND: usize = 96;
        const UP: usize = 48;
        let lift = Self::between(to, to, 1.0);
        let at = |i: usize, j: usize| {
            (
                TAU * (i as f64 / ROUND as f64 - 0.5),
                HORN_CAP.powf(j as f64 / UP as f64),
            )
        };
        let place = |(across, up): (f64, f64)| lift.point(unsheet(across, up));
        let mut best: Option<(f64, (f64, f64))> = None;
        for i in 0..ROUND {
            for j in 0..UP {
                let square = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
                    let flat = [square[a], square[b], square[c]];
                    let (Some(p), Some(q), Some(r)) =
                        (place(flat[0]), place(flat[1]), place(flat[2]))
                    else {
                        continue;
                    };
                    let (e, f) = (q.sub(p), r.sub(p));
                    let h = direction.cross(f);
                    let det = e.dot(h);
                    if det.abs() <= 1e-14 {
                        continue;
                    }
                    let s = origin.sub(p);
                    let k = s.cross(e);
                    let (u, v) = (s.dot(h) / det, direction.dot(k) / det);
                    let t = f.dot(k) / det;
                    if u < -1e-9 || v < -1e-9 || u + v > 1.0 + 1e-9 || t <= 0.0 {
                        continue;
                    }
                    if best.is_none_or(|(nearest, _)| t < nearest) {
                        let mix = |a: f64, b: f64, c: f64| a + (b - a) * u + (c - a) * v;
                        best = Some((
                            t,
                            (
                                mix(flat[0].0, flat[1].0, flat[2].0),
                                mix(flat[0].1, flat[1].1, flat[2].1),
                            ),
                        ));
                    }
                }
            }
        }
        best.map(|(_, (mut across, up))| {
            if let Some((beside, _)) = near.and_then(sheet) {
                let turned = across + TAU * ((beside - across) / TAU).round();
                if turned.abs() <= HORN_WIND {
                    across = turned;
                }
            }
            unsheet(across, up.clamp(1.0, HORN_CAP))
        })
    }

    /// The polyline of the disk lifted, cut where the surface does not reach.
    fn runs(self, points: &[Vec2]) -> Vec<Vec<Vec3>> {
        let mut runs = vec![Vec::new()];
        for pair in points.windows(2) {
            self.piece(pair[0], pair[1], 0, &mut runs);
        }
        runs.retain(|run| run.len() > 1);
        runs
    }

    fn piece(self, a: Vec2, b: Vec2, depth: u32, runs: &mut Vec<Vec<Vec3>>) {
        let middle = (a + b) * 0.5;
        let (from, at, to) = (self.point(a), self.point(middle), self.point(b));
        let straight = match (from, at, to) {
            (Some(from), Some(at), Some(to)) => {
                at.sub(from.add(to).scale(0.5)).length() <= LIFT_SLACK
            }
            (None, None, None) => depth >= 3,
            _ => false,
        };
        if !straight && depth < MAX_SPLITS {
            self.piece(a, middle, depth + 1, runs);
            self.piece(middle, b, depth + 1, runs);
            return;
        }
        let Some(run) = runs.last_mut() else { return };
        match (from, to) {
            (Some(from), Some(to)) => {
                if run.last() != Some(&from) {
                    if !run.is_empty() {
                        runs.push(vec![from]);
                    } else {
                        run.push(from);
                    }
                }
                if let Some(run) = runs.last_mut() {
                    run.push(to);
                }
            }
            _ => {
                if !run.is_empty() {
                    runs.push(Vec::new());
                }
            }
        }
    }

    /// The largest circle of the disk about its middle that the surface reaches: the boundary at infinity, or
    /// where the hyperboloid is cut off. The pseudosphere, which is not round, is left to its own grid.
    fn rim_radius(self) -> f64 {
        if self.way == Way::Roll {
            return 1.0;
        }
        let reaches = |r: f64| self.point(Vec2::new(r, 0.0)).is_some();
        if reaches(1.0) {
            return 1.0;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if reaches(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        // A hair inside, so that no point of the circle is lost to rounding.
        low * (1.0 - 1e3 * RELATIVE_TOLERANCE)
    }
}

/// The circle about the middle of the disk, as points of the disk.
fn circle(radius: f64) -> Vec<Vec2> {
    (0..=180)
        .map(|i| {
            let a = TAU * f64::from(i) / 180.0;
            Vec2::new(radius * a.cos(), radius * a.sin())
        })
        .collect()
}

/// The circle of the disk as it lies on the surface, point by point along the circle itself (a chord of it
/// would dip below a steep surface), cut where the surface does not reach.
fn ring(lift: Lift, radius: f64) -> Vec<Vec<Vec3>> {
    let points: Vec<Option<Vec3>> = circle(radius).into_iter().map(|p| lift.point(p)).collect();
    points
        .split(Option::is_none)
        .map(|run| run.iter().copied().flatten().collect::<Vec<_>>())
        .filter(|run| run.len() > 1)
        .collect()
}

/// The meridians and parallels of one half of the sphere that bounds the ball: a layer of the grid that every sphere
/// of the 3D view has, where the second fills in between the lines of the first.
fn half_sphere(upper: bool, layer: u8) -> Vec<Vec<Vec3>> {
    let side = if upper { 1.0 } else { -1.0 };
    let finer = i32::from(layer) + 1;
    let new = move |k: &i32| layer == 0 || k % 2 != 0;
    let mut runs: Vec<Vec<Vec3>> = (0..5 * finer)
        .filter(new)
        .map(|k| {
            let longitude = PI * f64::from(k) / f64::from(5 * finer);
            (0..=48)
                .map(|i| {
                    let a = PI * f64::from(i) / 48.0;
                    Vec3::new(
                        a.cos() * longitude.cos(),
                        a.cos() * longitude.sin(),
                        side * a.sin(),
                    )
                })
                .collect()
        })
        .collect();
    // The equator belongs to the upper half.
    let first = if upper { 0 } else { 1 };
    runs.extend((first..3 * finer).filter(new).map(|k| {
        let latitude = side * PI * f64::from(k) / f64::from(6 * finer);
        (0..=96)
            .map(|i| {
                let a = TAU * f64::from(i) / 96.0;
                Vec3::new(
                    latitude.cos() * a.cos(),
                    latitude.cos() * a.sin(),
                    latitude.sin(),
                )
            })
            .collect()
    }));
    runs
}

/// The grid of the ball's sphere and of the plane carried off it: its layers, how strong it is and its colour.
const LAYERS: [u8; 2] = [0, 1];
const GRID_OPACITY: f64 = 0.2;
const GRID: &str = "#8aa0b8";

/// The sphere that bounds hyperbolic space: its grid, and the sign that the ball is there, for a theme that fills it.
pub fn hyperbolic_boundary() -> Vec<Item> {
    let mut out = Vec::new();
    shell(&mut out, 1.0, 1.0);
    out
}

/// One layer of that grid, as strong as the share of it that is there.
fn grid_layer(out: &mut Vec<Item>, runs: Vec<Vec<Vec3>>, share: f64, layer: u8) {
    let before = out.len();
    lines(out, runs, GRID_OPACITY * share, GRID);
    for item in &mut out[before..] {
        item.detail = layer;
    }
}

/// The two halves of that sphere, each as strongly as it is there.
fn shell(out: &mut Vec<Item>, upper: f64, lower: f64) {
    for (half, there) in [(true, upper), (false, lower)] {
        for layer in LAYERS {
            grid_layer(out, half_sphere(half, layer), there, layer);
        }
    }
    if upper.min(lower) > 0.0 {
        let mut ball = Item::polyline(Some("ball".into()), Vec::new());
        ball.opacity = upper.min(lower);
        ball.color = Some(GRID.into());
        out.push(ball);
    }
}

/// The horocycles and upright lines of the strip that is rolled into the pseudosphere, as polylines of the disk.
fn horn_grid() -> Vec<Vec<Vec2>> {
    let level = [1.0, 1.6, 2.6, 4.5, 8.0, 16.0, 32.0].map(|up| {
        (0..=180)
            .map(|i| unsheet(PI * (f64::from(i) / 90.0 - 1.0), up))
            .collect()
    });
    let upright = (-6..=6).map(|k| {
        (0..=40)
            .map(|j| unsheet(PI * f64::from(k) / 6.0, HORN_CAP.powf(f64::from(j) / 40.0)))
            .collect()
    });
    level.into_iter().chain(upright).collect()
}

/// How strongly each part of the scenery shows at one moment.
#[derive(Default)]
struct Scenery {
    /// The halves of the ball's sphere, standing where they are.
    shell_up: f64,
    shell_low: f64,
    /// The upper (or lower) half carried along with the surface.
    carried_up: f64,
    carried_low: f64,
    /// Hyperbolic circles and rays on the surface.
    graticule: f64,
    /// The line round the edge.
    edge: f64,
    /// The grid of the pseudosphere.
    horn: f64,
    /// The objects of the space.
    solids: f64,
    /// Numbers and dimension lines.
    words: f64,
}

impl Lift {
    fn scenery(self) -> Scenery {
        let u = self.u;
        let shown = Scenery {
            words: 1.0,
            ..Scenery::default()
        };
        match self.way {
            Way::Dome if self.plain => Scenery {
                carried_up: (3.0 * u).min(1.0),
                edge: 0.8,
                ..shown
            },
            Way::Close if self.plain => Scenery {
                carried_low: (u / CLOSING).min((1.0 - u) / (1.0 - CLOSING)),
                graticule: 1.0,
                edge: 0.8,
                ..shown
            },
            Way::Dome => Scenery {
                shell_up: 1.0,
                shell_low: (1.0 - u / 0.7).max(0.0),
                edge: 0.8 * u,
                solids: (1.0 - u / 0.6).max(0.0),
                words: u,
                ..shown
            },
            Way::Bend => Scenery {
                carried_up: 1.0 - u,
                graticule: u,
                edge: 0.8,
                ..shown
            },
            Way::Close if u < CLOSING => {
                let a = u / CLOSING;
                Scenery {
                    carried_low: a,
                    graticule: 1.0,
                    edge: 0.8,
                    ..shown
                }
            }
            Way::Close => {
                let w = (u - CLOSING) / (1.0 - CLOSING);
                Scenery {
                    shell_up: w,
                    shell_low: 1.0,
                    graticule: 1.0 - w,
                    edge: 0.8 * (1.0 - w),
                    solids: w,
                    words: 1.0 - w,
                    ..shown
                }
            }
            Way::Roll => Scenery {
                carried_up: (1.0 - u / 0.3).max(0.0),
                edge: 0.8 * (1.0 - u / 0.1).max(0.0),
                horn: (2.0 * u).min(1.0),
                ..shown
            },
        }
    }
}

/// A face of the skin of a surface: a polygon with no object, labelled `skin`, as solid as `opacity`.
fn skin_face(out: &mut Vec<Item>, ring: Vec<Vec3>, opacity: f64) {
    let mut face = Item::polyline(Some("skin".into()), Vec::new());
    face.kind = ItemKind::Polygon { ring };
    face.opacity = opacity;
    out.push(face);
}

/// The skin of one half of the unit sphere that bounds the ball: `bands` of latitude, and longitude.
fn shell_skin(out: &mut Vec<Item>, upper: bool, opacity: f64, bands: u32) {
    const SIDES: u32 = 64;
    let side = if upper { 1.0 } else { -1.0 };
    let at = |band: u32, k: u32| {
        let latitude = side * PI / 2.0 * f64::from(band) / f64::from(bands);
        let longitude = TAU * f64::from(k) / f64::from(SIDES);
        Vec3::new(
            latitude.cos() * longitude.cos(),
            latitude.cos() * longitude.sin(),
            latitude.sin(),
        )
    };
    for band in 0..bands {
        for k in 0..SIDES {
            let mut ring = vec![at(band, k), at(band, k + 1), at(band + 1, k + 1)];
            if band + 1 < bands {
                ring.push(at(band + 1, k));
            }
            // Both halves go round the same way seen from outside, so their faces agree where they meet.
            if !upper {
                ring.reverse();
            }
            skin_face(out, ring, opacity);
        }
    }
}

/// The skin of the sphere that bounds the hyperbolic ball, for a theme that shades surfaces: faint, since the
/// space is seen through it.
pub fn ball_skin() -> Vec<Item> {
    let mut out = Vec::new();
    // It stands still, so it can be as round as it looks.
    shell_skin(&mut out, true, BALL_SKIN, 2 * BANDS);
    shell_skin(&mut out, false, BALL_SKIN, 2 * BANDS);
    out
}

/// Bands of latitude on the skin of a half sphere.
const BANDS: u32 = 8;
/// How solid the skin of the ball's sphere is: the space inside is seen through it.
const BALL_SKIN: f64 = 0.45;
/// How solid the skin of a surface the plane is shown on is.
const SHEET_SKIN: f64 = 0.9;
/// How solid the skin of the hyperboloid is: as solid as the other surfaces, glossy like them.
const BOWL_SKIN: f64 = SHEET_SKIN;

impl Lift {
    /// The skin of what is shown, for a theme that shades surfaces (the Manim stage): small faces over the
    /// surface, or over the ball's sphere while it is there, as polygons labelled `skin` with no object.
    pub fn skin(self) -> Vec<Item> {
        let u = self.u;
        // How solid each part is: the halves of the ball's sphere, the plane lifted, and the strip of the horn.
        let (up, low, sheet, horn) = match self.way {
            Way::Dome if self.plain => (0.0, 0.0, SHEET_SKIN * (2.0 * u).min(1.0), 0.0),
            Way::Dome => (
                BALL_SKIN + (SHEET_SKIN - BALL_SKIN) * u,
                BALL_SKIN * (1.0 - u / 0.7).max(0.0),
                0.0,
                0.0,
            ),
            Way::Bend => (0.0, 0.0, SHEET_SKIN + (BOWL_SKIN - SHEET_SKIN) * u, 0.0),
            Way::Close if u < CLOSING => (0.0, 0.0, BOWL_SKIN, 0.0),
            Way::Close => {
                let w = (u - CLOSING) / (1.0 - CLOSING);
                let ball = if self.plain { 0.0 } else { BALL_SKIN * w };
                (ball, ball, BOWL_SKIN * (1.0 - w), 0.0)
            }
            Way::Roll => (
                0.0,
                0.0,
                SHEET_SKIN * (1.0 - 2.0 * u).max(0.0),
                SHEET_SKIN * (2.0 * u).min(1.0),
            ),
        };
        let mut out = Vec::new();
        // The whole ball shows its outline, so it is rounder than a half sphere that is built on.
        let bands = if low > 0.0 { BANDS * 3 / 2 } else { BANDS };
        if up > 0.0 {
            shell_skin(&mut out, true, up, bands);
        }
        if low > 0.0 {
            shell_skin(&mut out, false, low, bands);
        }
        // A face is left out where the surface does not reach one of its corners.
        let quad = |out: &mut Vec<Item>, corners: &[Vec2], opacity: f64| {
            let ring: Option<Vec<Vec3>> = corners.iter().map(|p| self.point(*p)).collect();
            if let Some(mut ring) = ring {
                ring.dedup();
                if ring.len() >= 3 {
                    skin_face(out, ring, opacity);
                }
            }
        };
        if sheet > 0.0 {
            // Rings about the middle of the disk, closer together toward the rim, where the surface is steepest.
            const RINGS: u32 = 12;
            const SIDES: u32 = 64;
            let rim = self.rim_radius();
            let at = |i: u32, k: u32| {
                let t = f64::from(i) / f64::from(RINGS);
                let r = rim * (1.0 - (1.0 - t) * (1.0 - t));
                let a = TAU * f64::from(k) / f64::from(SIDES);
                Vec2::new(r * a.cos(), r * a.sin())
            };
            for i in 0..RINGS {
                for k in 0..SIDES {
                    quad(
                        &mut out,
                        &[at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)],
                        sheet,
                    );
                }
            }
        }
        if horn > 0.0 {
            // The strip rolled into the horn, cut along its height and round it.
            const LEVELS: u32 = 14;
            const SIDES: u32 = 64;
            let at = |j: u32, k: u32| {
                let up = HORN_CAP.powf(f64::from(j) / f64::from(LEVELS));
                unsheet(PI * (2.0 * f64::from(k) / f64::from(SIDES) - 1.0), up)
            };
            for j in 0..LEVELS {
                for k in 0..SIDES {
                    quad(
                        &mut out,
                        &[at(j, k), at(j, k + 1), at(j + 1, k + 1), at(j + 1, k)],
                        horn,
                    );
                }
            }
        }
        out
    }
}

/// A faint set of lines of the scenery, when there is anything of it to see.
fn lines(out: &mut Vec<Item>, runs: Vec<Vec<Vec3>>, opacity: f64, color: &str) {
    if opacity > 0.0 && !runs.is_empty() {
        let mut item = Item::polyline(None, runs);
        item.opacity = opacity;
        item.color = Some(color.into());
        out.push(item);
    }
}

/// The disk point halfway and the like between two, along the straight chord of the Klein model, where the
/// sides of a polygon are straight.
fn along(a: Vec2, b: Vec2, t: f64) -> Vec2 {
    a + (b - a) * t
}

fn to_klein(p: Vec2) -> Vec2 {
    p * (2.0 / (1.0 + p.x * p.x + p.y * p.y))
}

fn from_klein(k: Vec2) -> Vec2 {
    k * (1.0 / (1.0 + (1.0 - k.x * k.x - k.y * k.y).max(0.0).sqrt()))
}

/// The inside of the outline, a shape that is convex or nearly so, as small flat triangles on the surface: a
/// fan from the middle of its corners (all in Klein coordinates, where sides are straight).
fn fill(lift: Lift, corners: &[Vec2]) -> Vec<Vec<Vec3>> {
    let n = corners.len();
    if n < 3 {
        return Vec::new();
    }
    let centre = corners.iter().fold(Vec2::ZERO, |sum, c| sum + *c) * (1.0 / n as f64);
    let mut pieces = Vec::new();
    // A shape with many corners has a wedge of its own for each, so it needs fewer rows.
    let rows = if n > 8 { 4 } else { ROWS };
    for (i, a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % n];
        let at = |r: usize, k: usize| {
            let p = if r == 0 {
                centre
            } else {
                along(
                    centre,
                    along(*a, b, k as f64 / r as f64),
                    r as f64 / rows as f64,
                )
            };
            lift.point(from_klein(p))
        };
        let mut triangle = |x: (usize, usize), y: (usize, usize), z: (usize, usize)| {
            if let (Some(x), Some(y), Some(z)) = (at(x.0, x.1), at(y.0, y.1), at(z.0, z.1)) {
                pieces.push(vec![x, y, z]);
            }
        };
        for r in 0..rows {
            for k in 0..=r {
                triangle((r, k), (r + 1, k), (r + 1, k + 1));
                if k < r {
                    triangle((r, k), (r + 1, k + 1), (r, k + 1));
                }
            }
        }
    }
    pieces
}

fn points_of(flat: &[f64]) -> Vec<Vec2> {
    flat.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect()
}

impl Construction {
    /// How many points of a hyperbolic document the surface does not reach.
    pub fn surface_hidden_count(&self, lift: Lift) -> usize {
        self.positions()
            .values()
            .filter(|p| lift.point(**p).is_none())
            .count()
    }

    /// The hyperbolic document as 3D items on a surface: the scenery of the moment and the figure drawn on the
    /// plane. It is a view; the objects are built and dragged with the disk point under the pointer
    /// ([`Lift::under`]). While the ball is coming or going, so are its sphere and the objects of the space.
    pub fn hyperbolic_surface_items(&self, lift: Lift) -> Vec<Item> {
        let mut out = Vec::new();
        let scene = lift.scenery();
        shell(&mut out, scene.shell_up, scene.shell_low);
        for (upper, share) in [(true, scene.carried_up), (false, scene.carried_low)] {
            for layer in LAYERS.into_iter().filter(|_| share > 0.0) {
                // The disk point under each point of the half sphere, seen from the far pole.
                let carried = half_sphere(upper, layer)
                    .iter()
                    .flat_map(|run| {
                        let flat: Vec<Vec2> = run
                            .iter()
                            .map(|q| Vec2::new(q.x, q.y) * (1.0 / (1.0 + q.z.abs())))
                            .collect();
                        lift.runs(&flat)
                    })
                    .collect();
                grid_layer(&mut out, carried, share, layer);
            }
        }
        let rim = lift.rim_radius();
        if scene.graticule > 0.0 {
            let mut graticule = Vec::new();
            // Circles of hyperbolic radius 0.5, 1, ... are circles of radius tanh(r / 2) in the disk.
            for k in 1..=5 {
                graticule.extend(lift.runs(&circle((0.25 * f64::from(k)).tanh())));
            }
            for k in 0..12 {
                let a = TAU * f64::from(k) / 12.0;
                let spoke = [Vec2::ZERO, Vec2::new(rim * a.cos(), rim * a.sin())];
                graticule.extend(lift.runs(&spoke));
            }
            lines(&mut out, graticule, 0.22 * scene.graticule, GRID);
        }
        if scene.horn > 0.0 {
            let grid = horn_grid().iter().flat_map(|run| lift.runs(run)).collect();
            lines(&mut out, grid, 0.24 * scene.horn, GRID);
        }
        if scene.edge > 0.0 {
            let runs = ring(lift, rim);
            if !runs.is_empty() {
                let mut edge = Item::polyline(Some("boundary".into()), runs);
                edge.opacity = scene.edge;
                edge.color = Some("#f2f6ff".into());
                out.push(edge);
            }
        }
        if scene.solids > 0.0 {
            // As in the ball view: the imported geometry and the live objects.
            let solids = self.solid_items(1.0e5);
            for mut item in self.space.items.iter().cloned().chain(solids) {
                item.id = item.id.map(|id| id + FADING_SOLIDS);
                item.opacity *= scene.solids;
                out.push(item);
            }
        }

        let positions = self.positions();
        let curves: std::collections::HashMap<ObjectId, Vec<f64>> = self
            .hyperbolic_outlines(lift.outline_scale(), 0.25)
            .into_iter()
            .collect();
        let conics = self.conic_geometries();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let runs = if let Some(flat) = curves.get(&object.id) {
                Some(lift.runs(&points_of(flat)))
            } else {
                conics.get(&object.id).map(|run| {
                    run.split(|p| !p.x.is_finite())
                        .flat_map(|piece| lift.runs(piece))
                        .collect()
                })
            };
            let mut item = if let Some(runs) = runs {
                if runs.is_empty() {
                    continue;
                }
                Item::polyline(None, runs)
            } else if let Some(at) = positions.get(&object.id).and_then(|p| lift.point(*p)) {
                let mut point = Item::point(Some(format!("P{}", object.id.0)), at);
                // The flat disk of the ball view names only the points that were given a name.
                point.label = match scene.words < 0.5 {
                    true => object.label.clone(),
                    false => object.label.clone().or(point.label),
                };
                point
            } else {
                continue;
            };
            item.id = Some(object.id.0);
            item.color = object.style.as_ref().and_then(|s| s.color.clone());
            if let Some(opacity) = object.style.as_ref().and_then(|s| s.opacity) {
                item.opacity = opacity;
            }
            out.push(item);
            let corners: Vec<Vec2> = match &object.kind {
                ObjectKind::Polygon { vertices } => vertices
                    .iter()
                    .filter_map(|id| positions.get(id))
                    .map(|p| to_klein(*p))
                    .collect(),
                // A sector's outline is already its corners, many of them along the arc.
                ObjectKind::Sector { .. } => curves.get(&object.id).map_or_else(Vec::new, |flat| {
                    let outline = points_of(flat);
                    let step = (outline.len() / 48).max(1);
                    outline.iter().step_by(step).map(|p| to_klein(*p)).collect()
                }),
                _ => Vec::new(),
            };
            for ring in fill(lift, &corners) {
                let mut tile = Item {
                    id: Some(object.id.0),
                    label: None,
                    hidden: false,
                    color: object.style.as_ref().and_then(|s| s.color.clone()),
                    // Nearly as strong as on the flat disk of the ball view while that is coming or going.
                    opacity: 0.29 - 0.13 * scene.words,
                    detail: 0,
                    kind: ItemKind::Polygon { ring },
                };
                if let Some(opacity) = object.style.as_ref().and_then(|s| s.opacity) {
                    tile.opacity = opacity * 0.5;
                }
                out.push(tile);
            }
        }
        self.surface_measure_items(lift, scene.words, &mut out);
        out
    }

    /// Each measurement's number, standing just above the surface where the disk writes it, and its dimension
    /// line and gauge lines when it has them. They are `share` of the way in, as the ball view does not draw them.
    fn surface_measure_items(&self, lift: Lift, share: f64, out: &mut Vec<Item>) {
        for (id, style, regions) in self.nearest_lines() {
            let runs = regions.runs.iter().flat_map(|run| lift.runs(run));
            let mut lines = Item::polyline(None, runs.collect());
            lines.id = Some(id.0);
            lines.color = style.color;
            lines.opacity = style.opacity.unwrap_or(1.0);
            out.push(lines);
        }
        for m in self.measurements(100.0) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, targets } = &object.kind else {
                continue;
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
            for (strength, arrows) in turned_arrows(self, *quantity, targets, CARRIED_LENGTH) {
                let runs = arrows.iter().flat_map(|run| lift.runs(run)).collect();
                let mut arrows = Item::polyline(None, runs);
                arrows.id = Some(m.id.0);
                arrows.color = color.clone();
                arrows.opacity = strength * share;
                out.push(arrows);
            }
            if let Some(dimension) = &m.dimension {
                let runs = std::iter::once(&dimension.line)
                    .chain(dimension.feet.iter())
                    .flat_map(|run| lift.runs(run))
                    .collect();
                let mut line = Item::polyline(None, runs);
                line.id = Some(m.id.0);
                line.color = color.clone();
                line.opacity = 0.7 * share;
                out.push(line);
            }
            let Some(at) = lift.point(m.anchor) else {
                continue;
            };
            let text = quantity.written(m.value);
            out.push(Item {
                id: Some(m.id.0),
                label: Some(text),
                hidden: false,
                color,
                opacity: share,
                detail: 0,
                kind: ItemKind::Label {
                    position: Vec3::new(at.x, at.y, at.z + 0.08),
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity;

    #[test]
    fn a_plane_that_rises_from_its_flat_picture_brings_nothing_of_the_ball() {
        let mut c = Construction::new_hyperbolic();
        for p in [(0.1, 0.2), (0.4, -0.1), (-0.3, 0.0)] {
            c.add_point(Vec2::new(p.0, p.1)).unwrap();
        }
        c.add_solid_point(Vec3::new(0.1, 0.2, 0.3)).unwrap();
        for to in [
            Surface::Hemisphere,
            Surface::Hyperboloid,
            Surface::Pseudosphere,
        ] {
            for share in [0.0, 0.2, 0.4, 0.6, 0.9] {
                let lift = Lift::rising(to, share);
                assert!(!lift.is_flat());
                let items = c.hyperbolic_surface_items(lift);
                assert!(items
                    .iter()
                    .all(|item| item.id.is_none_or(|id| id < FADING_SOLIDS)));
                // The figure is where the flat picture has it, and all of it is on the surface.
                for item in items.iter().filter(|item| item.id.is_some()) {
                    if let (ItemKind::Point { position }, true) = (&item.kind, share == 0.0) {
                        assert!(position.z.abs() < 1e-9, "{to:?} {position:?}");
                    }
                }
            }
            // It arrives as the surface itself.
            assert_eq!(Lift::rising(to, 1.0), Lift::between(to, to, 1.0));
        }
    }

    #[test]
    fn the_skin_lies_on_the_surface_shown() {
        let skin = |s: Surface| Lift::between(s, s, 1.0).skin();
        let faces = |items: &[Item]| -> Vec<Vec<Vec3>> {
            items
                .iter()
                .map(|item| {
                    assert_eq!(item.label.as_deref(), Some("skin"));
                    assert!(item.id.is_none() && item.opacity > 0.0 && item.opacity <= 1.0);
                    match &item.kind {
                        ItemKind::Polygon { ring } => ring.clone(),
                        _ => panic!("a skin face is a polygon"),
                    }
                })
                .collect()
        };
        // The hemisphere: the upper half of the unit sphere, solid.
        let dome = faces(&skin(Surface::Hemisphere));
        assert!(dome.len() > 100);
        for v in dome.iter().flatten() {
            assert!((v.length() - 1.0).abs() < 1e-9 && v.z >= -1e-9);
        }
        // The hyperboloid and the pseudosphere have skins of their own, the hyperboloid's seen through, and the ball
        // a faint sphere.
        let bowl = skin(Surface::Hyperboloid);
        assert!(faces(&bowl).len() > 100 && bowl.iter().all(|item| item.opacity >= 0.7));
        assert!(faces(&skin(Surface::Pseudosphere)).len() > 100);
        let ball = ball_skin();
        assert!(ball.iter().all(|item| item.opacity < 0.5));
        for ring in faces(&ball) {
            assert!(ring.iter().all(|v| (v.length() - 1.0).abs() < 1e-9));
            // Every face of the sphere goes round counterclockwise seen from outside.
            let (a, b, c) = (ring[0], ring[1], ring[2]);
            let n = b.sub(a).cross(c.sub(a));
            assert!(n.dot(a.add(b).add(c)) > 0.0);
        }
    }

    fn settled(surface: Surface) -> Lift {
        Lift::between(surface, surface, 1.0)
    }

    #[test]
    fn a_point_lies_on_its_surface() {
        for p in [(0.0, 0.0), (0.3, -0.4), (-0.5, 0.6)] {
            let p = Vec2::new(p.0, p.1);
            let h = settled(Surface::Hemisphere).point(p).unwrap();
            assert!((h.dot(h) - 1.0).abs() < 1e-12 && h.z >= 0.0);
            let y = settled(Surface::Hyperboloid).point(p).unwrap();
            let z = y.z + Surface::Hyperboloid.middle();
            assert!((z * z - y.x * y.x - y.y * y.y - 1.0).abs() < 1e-9 && z >= 1.0);
            let flat = settled(Surface::Disk).point(p).unwrap();
            assert_eq!((flat.x, flat.y, flat.z), (p.x, p.y, 0.0));
        }
        // The hyperboloid's end is one unbroken circle.
        let lift = settled(Surface::Hyperboloid);
        let rim = ring(lift, lift.rim_radius()).concat();
        assert!(rim.len() > 180 && rim.windows(2).all(|w| (w[0].z - w[1].z).abs() < 1e-9));
        // The rim is the hemisphere's equator and beyond the hyperboloid's end.
        let rim = Vec2::new(1.0, 0.0);
        assert!(settled(Surface::Hemisphere).point(rim).is_some());
        assert!(settled(Surface::Hyperboloid).point(rim).is_none());
    }

    #[test]
    fn a_ray_finds_the_point_it_passes_through() {
        for surface in [Surface::Hemisphere, Surface::Hyperboloid] {
            let lift = settled(surface);
            for p in [(0.0, 0.0), (0.3, -0.4), (-0.5, 0.5)] {
                let p = Vec2::new(p.0, p.1);
                let at = lift.point(p).unwrap();
                // Looking straight down meets the hemisphere there first, and so does a slanted look.
                for d in [Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.1, -0.05, -1.0)] {
                    let origin = at.sub(d.scale(20.0));
                    let found = lift.under(origin, d, None).unwrap();
                    let seen = lift.point(found).unwrap();
                    // The ray meets the surface where it was aimed, or earlier on its way there.
                    let first = seen.sub(origin).length();
                    assert!(first <= at.sub(origin).length() + 1e-9, "{surface:?}");
                    if surface == Surface::Hemisphere {
                        assert!(found.distance(p) < 1e-9, "{found:?} {p:?}");
                    }
                }
            }
            assert!(lift
                .under(Vec3::new(30.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0), None)
                .is_none());
        }
    }

    const ALL: [Surface; 4] = [
        Surface::Disk,
        Surface::Hemisphere,
        Surface::Hyperboloid,
        Surface::Pseudosphere,
    ];

    #[test]
    fn turning_from_one_picture_into_another_nothing_jumps() {
        const STEPS: u32 = 600;
        let probes = [
            (0.0, 0.0),
            (0.4, 0.1),
            (-0.3, 0.6),
            (-0.8, -0.1),
            (0.1, -0.9),
        ];
        for from in ALL {
            for to in ALL {
                if from == to {
                    continue;
                }
                for p in probes {
                    let p = Vec2::new(p.0, p.1);
                    // Each end is the picture standing still.
                    let ends = [(0.0, from), (1.0, to)];
                    for (t, surface) in ends {
                        let moving = Lift::between(from, to, t).point(p);
                        let still = settled(surface).point(p);
                        if let (Some(a), Some(b)) = (moving, still) {
                            assert!(a.sub(b).length() < 1e-9, "{from:?} {to:?} {p:?} {t}");
                        }
                    }
                    let mut last = Lift::between(from, to, 0.0).point(p);
                    for step in 1..=STEPS {
                        let t = f64::from(step) / f64::from(STEPS);
                        let at = Lift::between(from, to, t).point(p);
                        if let (Some(a), Some(b)) = (last, at) {
                            let far = (a.length() / 4.0).max(1.0); // what is far off, and faded, moves faster
                            assert!(a.sub(b).length() < 0.15 * far, "{from:?} {to:?} {p:?} {t}");
                        }
                        last = at;
                    }
                }
            }
        }
    }

    #[test]
    fn the_dome_opens_without_flinging_anything_away() {
        // Just after it leaves the hemisphere nothing of it is far off, not even by the point at infinity.
        for step in [1, 5, 20] {
            let lift = Lift::between(
                Surface::Hemisphere,
                Surface::Pseudosphere,
                f64::from(step) / 1000.0,
            );
            for i in 0..=100 {
                for k in 0..360 {
                    let r = f64::from(i) / 100.0;
                    let a = f64::from(k).to_radians();
                    if let Some(at) = lift.point(Vec2::new(r * a.cos(), r * a.sin())) {
                        assert!(at.length() < 1.2, "{step} {r} {k} {at:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_pseudosphere_keeps_lengths_and_is_clicked_where_it_is_seen() {
        let horn = settled(Surface::Pseudosphere);
        // A short step on the horn is as long as in the plane, times the size of the horn.
        let step = 1e-4;
        for (across, up) in [(0.0, 1.5), (2.0, 3.0), (-3.0, 6.0)] {
            let at = |a: f64, u: f64| horn.point(unsheet(a, u)).unwrap();
            for (a, u) in [(step, 0.0), (0.0, step)] {
                let length = at(across + a, up + u).sub(at(across, up)).length();
                assert!(
                    (length * up / (HORN_SIZE * step) - 1.0).abs() < 1e-3,
                    "{across} {up}"
                );
            }
        }
        // It winds round: a turn later is the same place, and the point nearest the given one is taken.
        let p = unsheet(1.0, 2.0);
        let at = horn.point(p).unwrap();
        assert!(
            at.sub(horn.point(unsheet(1.0 - TAU, 2.0)).unwrap())
                .length()
                < 1e-9
        );
        // Seen from outside, along the normal of the circle the point is on.
        let out = Vec3::new(at.x, at.y, 0.0);
        let found = horn
            .under(at.add(out.scale(10.0)), out.scale(-1.0), None)
            .unwrap();
        assert!(found.distance(p) < 0.01, "{found:?} {p:?}");
        let near = unsheet(-4.5, 2.0);
        let turned = horn
            .under(at.add(out.scale(10.0)), out.scale(-1.0), Some(near))
            .unwrap();
        assert!(
            turned.distance(unsheet(1.0 - TAU, 2.0)) < 0.01,
            "{turned:?}"
        );
        // Below the horocycle there is no horn.
        assert!(horn.point(unsheet(0.0, 0.5)).is_none());
    }

    #[test]
    fn the_figure_lies_on_the_surface_and_turns_without_tearing() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.2)).unwrap();
        let b = c.add_point(Vec2::new(0.6, -0.1)).unwrap();
        let d = c.add_point(Vec2::new(-0.3, -0.5)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let ring = c.add_circle(a, b).unwrap();
        c.add_polygon(&[a, b, d]).unwrap();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        for surface in [Surface::Hemisphere, Surface::Hyperboloid] {
            let lift = settled(surface);
            let items = c.hyperbolic_surface_items(lift);
            let on = |p: &Vec3| {
                let z = p.z + surface.middle();
                let flat = p.x * p.x + p.y * p.y;
                let off = match surface {
                    Surface::Hemisphere => z * z + flat - 1.0,
                    _ => z * z - flat - 1.0,
                };
                off.abs() < 1e-6
            };
            for id in [line, ring] {
                let item = items.iter().find(|i| i.id == Some(id.0)).unwrap();
                let ItemKind::Polyline { runs } = &item.kind else {
                    panic!("a curve");
                };
                assert!(runs.iter().flatten().all(on), "{surface:?}");
                for run in runs {
                    assert!(run.windows(2).all(|w| w[1].sub(w[0]).length() < 0.6));
                }
            }
            assert!(items
                .iter()
                .any(|i| matches!(i.kind, ItemKind::Polygon { .. })));
            assert!(items
                .iter()
                .any(|i| matches!(i.kind, ItemKind::Label { .. })));
        }
        // Half way from the disk to the hyperboloid a point is between the two.
        let half = Lift::between(Surface::Disk, Surface::Hyperboloid, 0.5);
        let p = half.point(Vec2::new(0.5, 0.0)).unwrap();
        assert!(p.x > 0.5 && p.x < 2.0 * 0.5 / 0.75);
        assert_eq!(c.surface_hidden_count(settled(Surface::Hyperboloid)), 0);
        c.add_point(Vec2::new(0.95, 0.0)).unwrap();
        assert_eq!(c.surface_hidden_count(settled(Surface::Hyperboloid)), 1);
    }
}
