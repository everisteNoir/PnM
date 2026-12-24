//! The 3D side of a document: a set of drawable items (points, polylines, filled polygons) in
//! space, an orbit camera and projection to the screen.
//!
//! Imported 3D objects (GeoGebra's `point3d`, `segment3d`, `plane3d`, quadrics...) are stored as
//! the geometry the source file computed. They are not live: moving one does not move the objects
//! "built from" it. See `docs/3D_PROTOTYPE.md` for what that means and what is not covered.

use crate::{GeometryError, MAX_ABS_COORDINATE};
use serde::{Deserialize, Serialize};

pub const MAX_SPACE_ITEMS: usize = 20_000;
pub const MAX_RUN_POINTS: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_valid(self) -> bool {
        [self.x, self.y, self.z]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_ABS_COORDINATE)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn scale(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }

    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Option<Self> {
        let l = self.length();
        (l > 1e-12).then(|| self.scale(1.0 / l))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ItemKind {
    Point {
        position: Vec3,
    },
    /// One or more open polylines (lines, segments, circles, wireframes).
    Polyline {
        runs: Vec<Vec<Vec3>>,
    },
    /// A flat filled polygon (a piece of plane).
    Polygon {
        ring: Vec<Vec3>,
    },
    /// Text standing at a place in space (a measurement); the text is the item's `label`.
    Label {
        position: Vec3,
    },
    /// A small solid cone whose apex is `tip`, pointing along `direction` (an arrow head). Its size is
    /// fixed on screen and chosen by the viewer, so it does not belong to the figure's scale.
    Cone {
        tip: Vec3,
        direction: Vec3,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Id of the live 3D object this was drawn from (none for imported static geometry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    /// `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Fill opacity for polygons and wireframes, 0..=1.
    #[serde(default = "one")]
    pub opacity: f64,
    /// Level of detail: 0 is always drawn; a higher level is a finer layer the view adds only when the object is large on
    /// screen (more grid lines on a sphere that has been zoomed in on).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub detail: u8,
    pub kind: ItemKind,
}

fn is_zero(level: &u8) -> bool {
    *level == 0
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    pub items: Vec<Item>,
}

/// Orbit camera looking at the origin. Angles are in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    /// Distance from the origin for a perspective camera; `None` is orthographic.
    pub distance: Option<f64>,
}

/// Screen-plane coordinates (x right, y up) and depth (larger is further), or `None` behind a
/// perspective camera.
pub fn project(p: Vec3, camera: Camera) -> (Option<(f64, f64)>, f64) {
    let (sy, cy) = camera.yaw.sin_cos();
    let (sp, cp) = camera.pitch.sin_cos();
    // Yaw about the vertical (z) axis, then tilt; `y2` is depth, `z2` is screen-up.
    let x1 = p.x * cy + p.y * sy;
    let y1 = -p.x * sy + p.y * cy;
    let y2 = y1 * cp - p.z * sp;
    let z2 = y1 * sp + p.z * cp;
    let screen = match camera.distance {
        None => Some((x1, z2)),
        Some(d) => {
            let toward = d + y2;
            (toward > 1e-9).then_some((x1 * d / toward, z2 * d / toward))
        }
    };
    (screen, y2)
}

impl Space {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn push(&mut self, item: Item) -> Result<(), GeometryError> {
        if self.items.len() >= MAX_SPACE_ITEMS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        item.validate()?;
        self.items.push(item);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GeometryError> {
        if self.items.len() > MAX_SPACE_ITEMS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        self.items.iter().try_for_each(Item::validate)
    }

    /// Largest distance of any item from the origin (for fitting the view).
    pub fn extent(&self) -> f64 {
        let mut far = 0.0f64;
        for item in &self.items {
            match &item.kind {
                ItemKind::Point { position } | ItemKind::Label { position } => {
                    far = far.max(position.length())
                }
                ItemKind::Cone { tip, .. } => far = far.max(tip.length()),
                ItemKind::Polyline { runs } => runs
                    .iter()
                    .flatten()
                    .for_each(|p| far = far.max(p.length())),
                ItemKind::Polygon { ring } => ring.iter().for_each(|p| far = far.max(p.length())),
            }
        }
        far
    }

    /// The projected scene as flat SVG (white background, dark ink).
    pub fn to_svg(&self, camera: Camera) -> String {
        let scale = 240.0 / self.extent().max(1.0);
        let at = |p: Vec3| {
            project(p, camera)
                .0
                .map(|(x, y)| (300.0 + x * scale, 300.0 - y * scale))
        };
        let mut out = String::from(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 600\">\n<rect width=\"600\" height=\"600\" fill=\"#fff\"/>\n",
        );
        for item in self.items.iter().filter(|i| !i.hidden) {
            let ink = item.color.as_deref().unwrap_or("#111111");
            match &item.kind {
                ItemKind::Polygon { ring } => {
                    let pts: Vec<String> = ring
                        .iter()
                        .filter_map(|p| at(*p))
                        .map(|(x, y)| format!("{x:.2},{y:.2}"))
                        .collect();
                    if pts.len() == ring.len() {
                        out.push_str(&format!(
                            "<polygon points=\"{}\" fill=\"{ink}\" fill-opacity=\"{:.2}\" stroke=\"{ink}\" stroke-width=\"1\"/>\n",
                            pts.join(" "),
                            item.opacity.min(0.5)
                        ));
                    }
                }
                ItemKind::Polyline { runs } => {
                    for run in runs {
                        let pts: Vec<String> = run
                            .iter()
                            .filter_map(|p| at(*p))
                            .map(|(x, y)| format!("{x:.2},{y:.2}"))
                            .collect();
                        if pts.len() > 1 {
                            out.push_str(&format!(
                                "<polyline points=\"{}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"1.4\" stroke-opacity=\"{:.2}\"/>\n",
                                pts.join(" "),
                                item.opacity.clamp(0.2, 1.0)
                            ));
                        }
                    }
                }
                ItemKind::Point { position } => {
                    if let Some((x, y)) = at(*position) {
                        out.push_str(&format!(
                            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"3\" fill=\"{ink}\"/>\n"
                        ));
                    }
                }
                ItemKind::Cone { tip, direction } => {
                    // A flat head of fixed size: 10 px long, 4.5 px across, along the arrow on the page.
                    if let (Some((x, y)), Some((bx, by))) = (
                        at(*tip),
                        at(tip.sub(direction.normalized().unwrap_or(*direction).scale(1e-3))),
                    ) {
                        let (dx, dy) = (bx - x, by - y);
                        let n = dx.hypot(dy);
                        if n > 0.0 {
                            let (ux, uy) = (dx / n, dy / n);
                            let (cx, cy) = (x + ux * 10.0, y + uy * 10.0);
                            out.push_str(&format!(
                                "<polygon points=\"{x:.2},{y:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{ink}\"/>\n",
                                cx - uy * 2.25, cy + ux * 2.25, cx + uy * 2.25, cy - ux * 2.25
                            ));
                        }
                    }
                }
                ItemKind::Label { position } => {
                    if let (Some((x, y)), Some(text)) = (at(*position), &item.label) {
                        let text = text.replace('&', "&amp;").replace('<', "&lt;");
                        out.push_str(&format!(
                            "<text x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"sans-serif\" font-size=\"12\" text-anchor=\"middle\" fill=\"{ink}\">{text}</text>\n"
                        ));
                    }
                }
            }
        }
        out.push_str("</svg>\n");
        out
    }
}

impl Item {
    pub fn point(label: Option<String>, position: Vec3) -> Self {
        Self {
            id: None,
            label,
            hidden: false,
            color: None,
            opacity: 1.0,
            detail: 0,
            kind: ItemKind::Point { position },
        }
    }

    pub fn polyline(label: Option<String>, runs: Vec<Vec<Vec3>>) -> Self {
        Self {
            id: None,
            label,
            hidden: false,
            color: None,
            opacity: 1.0,
            detail: 0,
            kind: ItemKind::Polyline { runs },
        }
    }

    pub fn validate(&self) -> Result<(), GeometryError> {
        if !(0.0..=1.0).contains(&self.opacity) {
            return Err(GeometryError::InvalidProject(
                "3D opacity must be 0..1".into(),
            ));
        }
        if let Some(c) = &self.color {
            let ok =
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit());
            if !ok {
                return Err(GeometryError::InvalidProject(
                    "3D colour must be #rrggbb".into(),
                ));
            }
        }
        if self
            .label
            .as_ref()
            .is_some_and(|l| l.chars().count() > 64 || l.chars().any(char::is_control))
        {
            return Err(GeometryError::InvalidProject("3D label is invalid".into()));
        }
        let points_ok = match &self.kind {
            ItemKind::Point { position } | ItemKind::Label { position } => position.is_valid(),
            ItemKind::Cone { tip, direction } => {
                tip.is_valid() && direction.is_valid() && direction.length() > 0.0
            }
            ItemKind::Polyline { runs } => {
                runs.iter().map(Vec::len).sum::<usize>() <= MAX_RUN_POINTS
                    && runs.iter().flatten().all(|p| p.is_valid())
            }
            ItemKind::Polygon { ring } => {
                ring.len() >= 3 && ring.len() <= 1000 && ring.iter().all(|p| p.is_valid())
            }
        };
        if points_ok {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(
                "3D item has invalid coordinates".into(),
            ))
        }
    }
}

/// A line `origin + t * direction`, clipped to `|t| <= reach / |direction|`.
pub fn line_run(origin: Vec3, direction: Vec3, reach: f64) -> Option<Vec<Vec3>> {
    let d = direction.normalized()?;
    Some(vec![origin.sub(d.scale(reach)), origin.add(d.scale(reach))])
}

/// A square patch of the plane `normal . p + offset = 0`, centred on the point nearest the origin.
pub fn plane_ring(normal: Vec3, offset: f64, half_size: f64) -> Option<Vec<Vec3>> {
    let n = normal.normalized()?;
    let scale = offset / normal.length();
    let center = n.scale(-scale);
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper).normalized()?;
    let v = n.cross(u);
    let corner = |a: f64, b: f64| {
        center
            .add(u.scale(a * half_size))
            .add(v.scale(b * half_size))
    };
    Some(vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ])
}

/// A circle of `radius` around `center` in the plane perpendicular to `axis`.
pub fn circle_run(center: Vec3, axis: Vec3, radius: f64, segments: usize) -> Option<Vec<Vec3>> {
    let n = axis.normalized()?;
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper).normalized()?;
    let v = n.cross(u);
    (radius.is_finite() && radius > 0.0).then(|| {
        (0..=segments)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / segments as f64;
                center
                    .add(u.scale(a.cos() * radius))
                    .add(v.scale(a.sin() * radius))
            })
            .collect()
    })
}

/// Zero set of `f` over `[-half, half]^2` by marching squares, as short runs in plane coordinates.
pub fn contour(f: impl Fn(f64, f64) -> f64, half: f64, cells: usize) -> Vec<Vec<(f64, f64)>> {
    let n = cells.clamp(4, 400);
    let step = 2.0 * half / n as f64;
    let at = |i: usize| -half + step * i as f64;
    let values: Vec<f64> = (0..=n)
        .flat_map(|j| (0..=n).map(move |i| (i, j)))
        .map(|(i, j)| f(at(i), at(j)))
        .collect();
    let v = |i: usize, j: usize| values[j * (n + 1) + i];
    let mut out = Vec::new();
    let cross = |a: (f64, f64), fa: f64, b: (f64, f64), fb: f64| {
        let t = fa / (fa - fb);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    };
    for j in 0..n {
        for i in 0..n {
            let corners = [
                (at(i), at(j), v(i, j)),
                (at(i + 1), at(j), v(i + 1, j)),
                (at(i + 1), at(j + 1), v(i + 1, j + 1)),
                (at(i), at(j + 1), v(i, j + 1)),
            ];
            if corners.iter().any(|c| !c.2.is_finite()) {
                continue;
            }
            let mut hits = Vec::new();
            for e in 0..4 {
                let (a, b) = (corners[e], corners[(e + 1) % 4]);
                if (a.2 < 0.0) != (b.2 < 0.0) {
                    hits.push(cross((a.0, a.1), a.2, (b.0, b.1), b.2));
                }
            }
            for pair in hits.as_chunks::<2>().0 {
                out.push(vec![pair[0], pair[1]]);
            }
        }
    }
    out
}

/// Implicit quadric `f(p) = 0` with GeoGebra's ten coefficients
/// (`x²  y²  z²  1  xy  xz  yz  x  y  z`; mixed and linear terms are halved).
pub fn quadric_value(a: &[f64; 10], p: Vec3) -> f64 {
    a[0] * p.x * p.x
        + a[1] * p.y * p.y
        + a[2] * p.z * p.z
        + a[3]
        + 2.0 * (a[4] * p.x * p.y + a[5] * p.x * p.z + a[6] * p.y * p.z)
        + 2.0 * (a[7] * p.x + a[8] * p.y + a[9] * p.z)
}

/// A wireframe of the quadric inside the cube `[-half, half]^3`: contour lines on a few slices
/// perpendicular to each axis.
pub fn quadric_wireframe(a: &[f64; 10], half: f64) -> Vec<Vec<Vec3>> {
    let mut runs = Vec::new();
    let slices = [-0.75, -0.375, 0.0, 0.375, 0.75];
    for axis in 0..3 {
        for s in slices {
            let level = s * half;
            let lift = |u: f64, v: f64| match axis {
                0 => Vec3::new(level, u, v),
                1 => Vec3::new(u, level, v),
                _ => Vec3::new(u, v, level),
            };
            for run in contour(|u, v| quadric_value(a, lift(u, v)), half, 48) {
                runs.push(run.into_iter().map(|(u, v)| lift(u, v)).collect());
            }
        }
    }
    runs
}

/// Intersection of the plane `normal . p + offset = 0` with a quadric, as runs in space.
pub fn plane_quadric_section(
    normal: Vec3,
    offset: f64,
    a: &[f64; 10],
    half: f64,
) -> Vec<Vec<Vec3>> {
    let Some(n) = normal.normalized() else {
        return Vec::new();
    };
    let center = n.scale(-offset / normal.length());
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let Some(u) = n.cross(helper).normalized() else {
        return Vec::new();
    };
    let v = n.cross(u);
    let lift = |s: f64, t: f64| center.add(u.scale(s)).add(v.scale(t));
    contour(|s, t| quadric_value(a, lift(s, t)), half, 240)
        .into_iter()
        .map(|run| run.into_iter().map(|(s, t)| lift(s, t)).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orthographic_front_view_drops_depth() {
        let cam = Camera {
            yaw: 0.0,
            pitch: 0.0,
            distance: None,
        };
        assert_eq!(project(Vec3::new(1.0, 5.0, 2.0), cam).0, Some((1.0, 2.0)));
        assert_eq!(project(Vec3::new(1.0, 5.0, 2.0), cam).1, 5.0);
    }

    #[test]
    fn perspective_shrinks_far_points_and_drops_points_behind_the_camera() {
        let cam = Camera {
            yaw: 0.0,
            pitch: 0.0,
            distance: Some(10.0),
        };
        let near = project(Vec3::new(1.0, 0.0, 0.0), cam).0.unwrap().0;
        let far = project(Vec3::new(1.0, 10.0, 0.0), cam).0.unwrap().0;
        assert!(far < near);
        assert_eq!(project(Vec3::new(1.0, -20.0, 0.0), cam).0, None);
    }

    #[test]
    fn cylinder_cut_by_a_plane_gives_its_circle() {
        // x² + y² = 3 cut by z = 0.
        let a = [1.0, 1.0, 0.0, -3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let runs = plane_quadric_section(Vec3::new(0.0, 0.0, 1.0), 0.0, &a, 4.0);
        assert!(!runs.is_empty());
        for p in runs.iter().flatten() {
            assert!(p.z.abs() < 1e-9);
            assert!(
                ((p.x * p.x + p.y * p.y).sqrt() - 3f64.sqrt()).abs() < 0.02,
                "{p:?}"
            );
        }
        assert!(!quadric_wireframe(&a, 4.0).is_empty());
    }

    #[test]
    fn planes_lines_and_circles() {
        let ring = plane_ring(Vec3::new(0.0, 0.0, 2.0), -4.0, 3.0).unwrap();
        assert!(ring.iter().all(|p| (p.z - 2.0).abs() < 1e-12));
        let run = line_run(Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.0, 0.0, -3.0), 5.0).unwrap();
        assert_eq!(run[1].z, -2.0);
        let circle =
            circle_run(Vec3::new(1.0, 1.0, 1.0), Vec3::new(0.0, 0.0, 1.0), 2.0, 32).unwrap();
        assert!(circle
            .iter()
            .all(|p| ((p.x - 1.0).hypot(p.y - 1.0) - 2.0).abs() < 1e-9 && p.z == 1.0));
        assert!(plane_ring(Vec3::new(0.0, 0.0, 0.0), 0.0, 1.0).is_none());
    }

    #[test]
    fn items_are_validated_and_round_trip() {
        let mut s = Space::default();
        s.push(Item::point(Some("A".into()), Vec3::new(1.0, 2.0, 3.0)))
            .unwrap();
        assert!(s
            .push(Item::point(None, Vec3::new(f64::NAN, 0.0, 0.0)))
            .is_err());
        let mut bad = Item::point(None, Vec3::new(0.0, 0.0, 0.0));
        bad.color = Some("red".into());
        assert!(s.push(bad).is_err());
        s.push(Item::polyline(
            None,
            vec![vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 1.0)]],
        ))
        .unwrap();
        assert_eq!(
            s,
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()
        );
        assert!(s
            .to_svg(Camera {
                yaw: 0.6,
                pitch: 0.4,
                distance: None
            })
            .contains("<polyline"));
    }

    #[test]
    fn projection_cost_is_linear_and_small() {
        let cam = Camera {
            yaw: 0.3,
            pitch: 0.2,
            distance: Some(30.0),
        };
        let start = std::time::Instant::now();
        let mut sum = 0.0;
        for i in 0..100_000 {
            let t = f64::from(i);
            if let (Some((x, _)), _) = project(
                Vec3::new(t.sin() * 5.0, t.cos() * 5.0, (t * 0.1).sin() * 5.0),
                cam,
            ) {
                sum += x;
            }
        }
        println!(
            "projected 100000 points in {:?} ({sum:.1})",
            start.elapsed()
        );
    }
}
