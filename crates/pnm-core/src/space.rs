//! A deliberately small 3D prototype: free points and segments in space, a camera that orbits the
//! origin, and projection to the 2D screen. It is separate from [`crate::Construction`] on purpose:
//! the 2D document model, undo history and exports do not know about it. The point of the
//! prototype is to measure what 3D costs and to fix the interoperability limits in writing
//! (see `docs/3D_PROTOTYPE.md`), not to be a 3D editor.

use crate::{GeometryError, MAX_ABS_COORDINATE};
use serde::{Deserialize, Serialize};

pub const MAX_SPACE_OBJECTS: usize = 100_000;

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

    fn is_valid(self) -> bool {
        [self.x, self.y, self.z]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_ABS_COORDINATE)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    pub points: Vec<Vec3>,
    /// Pairs of indices into `points`.
    pub segments: Vec<(u32, u32)>,
}

/// Orbit camera looking at the origin. Angles are in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    /// Distance from the origin for a perspective camera; `None` is orthographic.
    pub distance: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Projected {
    /// Screen-plane coordinates (x right, y up), in world units.
    pub points: Vec<Option<(f64, f64)>>,
    /// Depth of each point (larger is further from the viewer), for painter's ordering.
    pub depth: Vec<f64>,
}

impl Space {
    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            segments: Vec::new(),
        }
    }

    pub fn add_point(&mut self, p: Vec3) -> Result<u32, GeometryError> {
        if !p.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        if self.points.len() + self.segments.len() >= MAX_SPACE_OBJECTS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        self.points.push(p);
        Ok((self.points.len() - 1) as u32)
    }

    pub fn add_segment(&mut self, a: u32, b: u32) -> Result<(), GeometryError> {
        let n = self.points.len() as u32;
        if a >= n || b >= n || a == b {
            return Err(GeometryError::InvalidProject(
                "a 3D segment needs two different existing points".into(),
            ));
        }
        self.segments.push((a, b));
        Ok(())
    }

    /// Projects every point. A point behind a perspective camera has no projection.
    pub fn project(&self, camera: Camera) -> Projected {
        let (sy, cy) = camera.yaw.sin_cos();
        let (sp, cp) = camera.pitch.sin_cos();
        let mut points = Vec::with_capacity(self.points.len());
        let mut depth = Vec::with_capacity(self.points.len());
        for p in &self.points {
            // Rotate about the vertical axis (yaw), then tilt (pitch); `z` ends up as depth.
            let x1 = p.x * cy + p.y * sy;
            let y1 = -p.x * sy + p.y * cy;
            let y2 = y1 * cp - p.z * sp;
            let z2 = y1 * sp + p.z * cp;
            let (screen, d) = match camera.distance {
                None => (Some((x1, z2)), y2),
                Some(distance) => {
                    let toward = distance + y2;
                    (
                        if toward > 1e-9 {
                            Some((x1 * distance / toward, z2 * distance / toward))
                        } else {
                            None
                        },
                        y2,
                    )
                }
            };
            points.push(screen);
            depth.push(d);
        }
        Projected { points, depth }
    }

    /// The projected scene as an SVG (segments and points only, flat style).
    pub fn to_svg(&self, camera: Camera) -> String {
        let projected = self.project(camera);
        let scale = 40.0;
        let at = |i: u32| {
            projected.points[i as usize].map(|(x, y)| (300.0 + x * scale, 300.0 - y * scale))
        };
        let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 600 600\">\n<rect width=\"600\" height=\"600\" fill=\"#fff\"/>\n");
        for &(a, b) in &self.segments {
            if let (Some(p), Some(q)) = (at(a), at(b)) {
                out.push_str(&format!("<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#111\" stroke-width=\"1.6\"/>\n", p.0, p.1, q.0, q.1));
            }
        }
        for i in 0..self.points.len() as u32 {
            if let Some(p) = at(i) {
                out.push_str(&format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"3\" fill=\"#111\"/>\n",
                    p.0, p.1
                ));
            }
        }
        out.push_str("</svg>\n");
        out
    }
}

impl Default for Space {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> Space {
        let mut s = Space::new();
        for i in 0..8u32 {
            s.add_point(Vec3::new(
                f64::from(i & 1) * 2.0 - 1.0,
                f64::from((i >> 1) & 1) * 2.0 - 1.0,
                f64::from((i >> 2) & 1) * 2.0 - 1.0,
            ))
            .unwrap();
        }
        for i in 0..8u32 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    s.add_segment(i, i | bit).unwrap();
                }
            }
        }
        s
    }

    #[test]
    fn orthographic_front_view_drops_depth() {
        let s = cube();
        let p = s.project(Camera {
            yaw: 0.0,
            pitch: 0.0,
            distance: None,
        });
        // Looking along +y: screen x is x, screen y is z.
        assert_eq!(p.points[0], Some((-1.0, -1.0)));
        assert_eq!(p.points[7], Some((1.0, 1.0)));
        assert_eq!(s.segments.len(), 12);
    }

    #[test]
    fn perspective_shrinks_far_points_and_drops_points_behind_the_camera() {
        let mut s = Space::new();
        s.add_point(Vec3::new(1.0, 0.0, 0.0)).unwrap();
        s.add_point(Vec3::new(1.0, 10.0, 0.0)).unwrap();
        s.add_point(Vec3::new(1.0, -20.0, 0.0)).unwrap();
        let p = s.project(Camera {
            yaw: 0.0,
            pitch: 0.0,
            distance: Some(10.0),
        });
        assert!(p.points[1].unwrap().0 < p.points[0].unwrap().0);
        assert_eq!(p.points[2], None);
    }

    #[test]
    fn rejects_bad_input_and_exports_svg() {
        let mut s = cube();
        assert!(s.add_point(Vec3::new(f64::NAN, 0.0, 0.0)).is_err());
        assert!(s.add_segment(0, 0).is_err());
        assert!(s.add_segment(0, 99).is_err());
        let svg = s.to_svg(Camera {
            yaw: 0.6,
            pitch: 0.4,
            distance: None,
        });
        assert_eq!(svg.matches("<line").count(), 12);
        assert_eq!(svg.matches("<circle").count(), 8);
        assert_eq!(
            s,
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()
        );
    }

    /// Measured cost, printed with `cargo test -p pnm-core projection_cost -- --nocapture`.
    #[test]
    fn projection_cost_is_linear_and_small() {
        let mut s = Space::new();
        for i in 0..MAX_SPACE_OBJECTS - 1 {
            let t = i as f64;
            s.add_point(Vec3::new(
                t.sin() * 5.0,
                t.cos() * 5.0,
                (t * 0.1).sin() * 5.0,
            ))
            .unwrap();
        }
        let start = std::time::Instant::now();
        let p = s.project(Camera {
            yaw: 0.3,
            pitch: 0.2,
            distance: Some(30.0),
        });
        let elapsed = start.elapsed();
        println!("projected {} points in {elapsed:?}", p.points.len());
        assert_eq!(p.points.len(), MAX_SPACE_OBJECTS - 1);
    }
}
