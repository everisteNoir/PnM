//! The hyperbolic plane on a surface in space: the hyperboloid and the hemisphere, beside the flat disk they
//! rise from. All three are pictures of one plane seen from the point `(0, 0, -1)`: the disk point `p` goes to
//! `(s p, s - 1)`, with `1 / s = 1` on the disk, `(1 + |p|²) / 2` on the hemisphere and `(1 - |p|²) / 2` on the
//! hyperboloid. One surface turns into another by going evenly from the one `1 / s` to the other, so that every
//! shape on the way is a quadric too and nothing jumps: the dome flattens out and then bends the other way.

use crate::sconstruct::measure_number;
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE};

/// The hyperboloid is shown up to this height; what is higher, farther out in the plane, is left off.
const HEIGHT_CAP: f64 = 6.0;
/// A lifted side is halved while its middle stands farther than this from the straight piece.
const LIFT_SLACK: f64 = 0.001;
const MAX_SPLITS: u32 = 10;
/// Rows of small flat triangles in each wedge of a filled shape.
const ROWS: usize = 6;

/// A picture of the plane in space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// The disk itself, flat.
    Disk,
    Hemisphere,
    Hyperboloid,
}

impl Surface {
    /// `1 / s`: the nearness to `(0, 0, -1)` of the surface above the disk point, along the line through both.
    fn nearness(self, r2: f64) -> f64 {
        match self {
            Self::Disk => 1.0,
            Self::Hemisphere => (1.0 + r2) / 2.0,
            Self::Hyperboloid => (1.0 - r2) / 2.0,
        }
    }

    /// The scale the outlines of the plane are made for before they are lifted. Near its cap the hyperboloid
    /// rises so steeply that a small error in the disk is a large one on it.
    fn outline_scale(self) -> f64 {
        match self {
            Self::Hyperboloid => 2000.0,
            _ => 600.0,
        }
    }

    /// The height put at the middle of the view, so the surface turns about its own centre.
    fn middle(self) -> f64 {
        match self {
            Self::Hyperboloid => (1.0 + HEIGHT_CAP) / 2.0,
            _ => 0.0,
        }
    }
}

/// A surface, or a moment on the way from one to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lift {
    from: Surface,
    to: Surface,
    t: f64,
    /// The height put at the middle of the view.
    offset: f64,
}

impl Lift {
    pub fn between(from: Surface, to: Surface, fraction: f64) -> Self {
        let t = fraction.clamp(0.0, 1.0);
        let mut lift = Self {
            from,
            to,
            t,
            offset: to.middle(),
        };
        if t < 1.0 {
            // On the way the middle follows what is shown, so the shape grows and shrinks about the centre of
            // the view and does not wander up or down.
            let aside = |s: Surface| {
                let settled = Self {
                    from: s,
                    to: s,
                    t: 1.0,
                    offset: 0.0,
                };
                settled.mean_height() - s.middle()
            };
            lift.offset = lift.mean_height() - lift.mix(aside(from), aside(to));
        }
        lift
    }

    /// The finer of what the two ends need, while turning from one into the other.
    fn outline_scale(self) -> f64 {
        if self.t >= 1.0 {
            self.to.outline_scale()
        } else {
            self.from.outline_scale().max(self.to.outline_scale())
        }
    }

    /// Whether this is the flat disk and nothing is on the way.
    pub fn is_flat(self) -> bool {
        self.to == Surface::Disk && self.t >= 1.0
    }

    fn mix(self, from: f64, to: f64) -> f64 {
        from + (to - from) * self.t
    }

    /// How far along the line from `(0, 0, -1)` through the disk point, at distance `r` from the middle, what is
    /// shown is; `None` farther from the axis than the hyperboloid gets at its cap.
    fn scale(self, r2: f64) -> Option<f64> {
        let nearness = self.mix(self.from.nearness(r2), self.to.nearness(r2));
        let s = 1.0 / nearness;
        (nearness > 0.0 && s * s * r2 <= HEIGHT_CAP * HEIGHT_CAP - 1.0 + 1e-9).then_some(s)
    }

    /// Where the disk point `p` is in space; `None` where the surface shown does not reach.
    pub fn point(self, p: Vec2) -> Option<Vec3> {
        let r2 = p.x * p.x + p.y * p.y;
        if r2 > 1.0 + 1e3 * RELATIVE_TOLERANCE {
            return None;
        }
        let s = self.scale(r2)?;
        Some(Vec3::new(s * p.x, s * p.y, s - 1.0 - self.offset))
    }

    /// Half way between the heights of the middle of the shape and of its edge.
    fn mean_height(self) -> f64 {
        let rim = self.rim_radius();
        let height = |r2: f64| self.scale(r2).map_or(0.0, |s| s - 1.0);
        (height(0.0) + height(rim * rim)) / 2.0
    }

    /// The disk point under the ray from `origin` along `direction`, on the surface arrived at: the nearest
    /// place where the ray meets it. `None` when it misses, and on the flat disk, which is not clicked this way.
    pub fn under(self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let o = Vec3::new(origin.x, origin.y, origin.z + self.to.middle());
        let d = direction;
        // The quadric `z² ∓ (x² + y²)`, with the sign of the surface; the sphere is `x² + y² + z² = 1`.
        let sign = match self.to {
            Surface::Hemisphere => 1.0,
            Surface::Hyperboloid => -1.0,
            Surface::Disk => return None,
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
    /// where the hyperboloid is cut off.
    fn rim_radius(self) -> f64 {
        let reaches = |r: f64| self.scale(r * r).is_some();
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

/// The circle about the middle of the disk as it lies on the surface, taken point by point along the circle
/// itself: a chord of it would dip below a steep surface.
fn ring(lift: Lift, radius: f64) -> Option<Vec<Vec3>> {
    (0..=180)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 180.0;
            lift.point(Vec2::new(radius * a.cos(), radius * a.sin()))
        })
        .collect()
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

    /// The hyperbolic document as 3D items on a surface: a grid of circles about the middle and rays from it,
    /// the boundary, and the figure drawn on the plane. It is a view; the objects are built and dragged with the
    /// disk point under the pointer ([`Lift::under`]).
    pub fn hyperbolic_surface_items(&self, lift: Lift) -> Vec<Item> {
        let mut out = Vec::new();
        // The ball's own wireframe fades out as the disk rises out of it and in as it settles back, and the
        // grid of the surface the other way, so neither comes or goes at once.
        let ball = lift.mix(
            f64::from(lift.from == Surface::Disk),
            f64::from(lift.to == Surface::Disk),
        );
        if ball > 0.0 {
            let mut shell = crate::hsolid::boundary();
            shell.opacity *= ball;
            out.push(shell);
        }
        let grid_share = 1.0 - ball;
        let mut graticule = Vec::new();
        // Circles of hyperbolic radius 0.5, 1, ... are circles of radius tanh(r / 2) in the disk.
        for k in 1..=5 {
            graticule.extend(ring(lift, (0.25 * f64::from(k)).tanh()));
        }
        let rim = lift.rim_radius();
        for k in 0..12 {
            let a = std::f64::consts::TAU * f64::from(k) / 12.0;
            let spoke = [Vec2::ZERO, Vec2::new(rim * a.cos(), rim * a.sin())];
            graticule.extend(lift.runs(&spoke));
        }
        let mut grid = Item::polyline(None, graticule);
        grid.opacity = 0.22 * grid_share;
        grid.color = Some("#8aa0b8".into());
        out.push(grid);
        let mut edge = Item::polyline(
            Some("boundary".into()),
            ring(lift, rim).into_iter().collect(),
        );
        edge.opacity = (if rim >= 1.0 { 0.5 } else { 0.28 }) * grid_share;
        edge.color = Some("#d8e1ee".into());
        out.push(edge);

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
                point.label = object.label.clone().or(point.label);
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
                    opacity: 0.16,
                    detail: 0,
                    kind: ItemKind::Polygon { ring },
                };
                if let Some(opacity) = object.style.as_ref().and_then(|s| s.opacity) {
                    tile.opacity = opacity * 0.5;
                }
                tile.opacity *= grid_share;
                out.push(tile);
            }
        }
        self.surface_measure_items(lift, grid_share, &mut out);
        out
    }

    /// Each measurement's number, standing just above the surface where the disk writes it, and its dimension
    /// line and gauge lines when it has them. They are `share` of the way in, as the ball view does not draw them.
    fn surface_measure_items(&self, lift: Lift, share: f64, out: &mut Vec<Item>) {
        for m in self.measurements(100.0) {
            let Some(object) = self.get(m.id).filter(|o| !o.hidden) else {
                continue;
            };
            let ObjectKind::Measure { quantity, .. } = &object.kind else {
                continue;
            };
            let color = object.style.as_ref().and_then(|s| s.color.clone());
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
        let rim = ring(lift, lift.rim_radius()).unwrap();
        assert!(rim.windows(2).all(|w| (w[0].z - w[1].z).abs() < 1e-9));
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
                    let found = lift.under(origin, d).unwrap();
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
                .under(Vec3::new(30.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0))
                .is_none());
        }
    }

    /// Turning from any surface into another, step by step, no point of the plane moves far at once, not even
    /// at the edge, and the edge itself only ever grows or only ever shrinks.
    fn nothing_jumps() {
        let all = [Surface::Disk, Surface::Hemisphere, Surface::Hyperboloid];
        for from in all {
            for to in all {
                for r in [0.0, 0.4, 0.8, 1.0] {
                    let mut last = Lift::between(from, to, 0.0).point(Vec2::new(r, 0.0));
                    for step in 1..=60 {
                        let lift = Lift::between(from, to, f64::from(step) / 60.0);
                        let at = lift.point(Vec2::new(r, 0.0));
                        if let (Some(a), Some(b)) = (last, at) {
                            assert!(a.sub(b).length() < 0.8, "{from:?} {to:?} {r} {step}");
                        }
                        last = at;
                    }
                }
                let width = |step: u32| {
                    let lift = Lift::between(from, to, f64::from(step) / 60.0);
                    let rim = lift.rim_radius();
                    lift.point(Vec2::new(rim, 0.0)).unwrap().x
                };
                let widths: Vec<f64> = (0..=60).map(width).collect();
                assert!(widths.windows(2).all(|w| (w[0] - w[1]).abs() < 0.8));
                assert!(
                    widths.windows(2).all(|w| w[1] >= w[0] - 1e-6)
                        || widths.windows(2).all(|w| w[1] <= w[0] + 1e-6),
                    "{from:?} {to:?}"
                );
            }
        }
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
        nothing_jumps();
        assert_eq!(c.surface_hidden_count(settled(Surface::Hyperboloid)), 0);
        c.add_point(Vec2::new(0.95, 0.0)).unwrap();
        assert_eq!(c.surface_hidden_count(settled(Surface::Hyperboloid)), 1);
    }
}
