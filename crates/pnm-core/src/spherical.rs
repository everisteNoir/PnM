//! Spherical geometry on the unit sphere (curvature `K = +1`).
//!
//! Points are unit vectors in ℝ³ (reusing [`crate::space::Vec3`]), geodesics are great
//! circles, and distance is the angle between two vectors. Projections to the plane are
//! a display choice; they never change the construction. Antipodal points have no unique
//! shortest geodesic, so operations that need one report [`SphericalError::Antipodal`]
//! instead of choosing. This is spherical, not elliptic, geometry: antipodes stay distinct.

use crate::space::Vec3;
use crate::{MAX_ABS_COORDINATE, RELATIVE_TOLERANCE};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SphericalError {
    /// A component is NaN, infinite or beyond `MAX_ABS_COORDINATE`.
    InvalidVector,
    /// The zero vector has no direction.
    ZeroVector,
    /// The points are the same, so they do not determine a great circle.
    Coincident,
    /// The points are opposite: every great circle through one passes through the other.
    Antipodal,
}

impl fmt::Display for SphericalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVector => write!(f, "coordinates must be finite and within range"),
            Self::ZeroVector => write!(f, "the zero vector is not a point of the sphere"),
            Self::Coincident => write!(f, "the two points coincide"),
            Self::Antipodal => write!(f, "the points are antipodal, so the geodesic is not unique"),
        }
    }
}

impl Error for SphericalError {}

/// Scales to unit length without overflow or underflow.
fn unit(v: Vec3) -> Result<Vec3, SphericalError> {
    if !v.is_valid() {
        return Err(SphericalError::InvalidVector);
    }
    let largest = v.x.abs().max(v.y.abs()).max(v.z.abs());
    if largest == 0.0 {
        return Err(SphericalError::ZeroVector);
    }
    let scaled = v.scale(1.0 / largest);
    Ok(scaled.scale(1.0 / scaled.length()))
}

/// A point of the unit sphere (a unit vector).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpherePoint(Vec3);

/// A great circle, given by the unit normal of its plane through the centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GreatCircle(Vec3);

impl SpherePoint {
    /// Normalizes `v` onto the sphere; zero and non-finite vectors are rejected, not clamped.
    pub fn new(v: Vec3) -> Result<Self, SphericalError> {
        unit(v).map(Self)
    }

    pub fn vector(self) -> Vec3 {
        self.0
    }

    pub fn antipode(self) -> Self {
        Self(self.0.scale(-1.0))
    }

    /// Geodesic distance in `[0, π]`. `atan2(|a×b|, a·b)` stays accurate for very close
    /// and nearly antipodal points, where `acos(a·b)` loses precision.
    pub fn distance(self, other: Self) -> f64 {
        self.0.cross(other.0).length().atan2(self.0.dot(other.0))
    }

    pub fn lies_on(self, circle: GreatCircle) -> bool {
        self.0.dot(circle.0).abs() <= RELATIVE_TOLERANCE
    }

    /// The great circle through two points.
    pub fn great_circle(self, other: Self) -> Result<GreatCircle, SphericalError> {
        let normal = self.0.cross(other.0);
        if normal.length() <= RELATIVE_TOLERANCE {
            return Err(if self.0.dot(other.0) > 0.0 {
                SphericalError::Coincident
            } else {
                SphericalError::Antipodal
            });
        }
        unit(normal).map(GreatCircle)
    }

    /// Midpoint of the shorter arc. Coincident points give themselves; antipodal points
    /// have no unique midpoint.
    pub fn midpoint(self, other: Self) -> Result<Self, SphericalError> {
        let sum = self.0.add(other.0);
        if sum.length() <= RELATIVE_TOLERANCE {
            return Err(SphericalError::Antipodal);
        }
        unit(sum).map(Self)
    }
}

impl GreatCircle {
    /// The great circle whose plane has the given normal.
    pub fn from_normal(normal: Vec3) -> Result<Self, SphericalError> {
        unit(normal).map(Self)
    }

    pub fn normal(self) -> Vec3 {
        self.0
    }

    /// The two (antipodal) points where two distinct great circles meet.
    pub fn intersect(self, other: Self) -> Result<[SpherePoint; 2], SphericalError> {
        let direction = self.0.cross(other.0);
        if direction.length() <= RELATIVE_TOLERANCE {
            return Err(SphericalError::Coincident);
        }
        let p = SpherePoint(unit(direction)?);
        Ok([p, p.antipode()])
    }
}

/// An orthonormal frame describing how the sphere is viewed: `forward` points at the
/// viewer-facing pole, `right` and `up` span the picture plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewFrame {
    right: Vec3,
    up: Vec3,
    forward: Vec3,
}

impl ViewFrame {
    /// Looks at `center`, keeping `up_hint` roughly upward. A hint parallel to the view
    /// direction falls back to another axis.
    pub fn looking_at(center: SpherePoint, up_hint: Vec3) -> Result<Self, SphericalError> {
        let forward = center.0;
        let hints = [up_hint, Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 0.0)];
        for hint in hints {
            if !hint.is_valid() {
                continue;
            }
            let right = hint.cross(forward);
            if right.length() > RELATIVE_TOLERANCE {
                let right = unit(right)?;
                return Ok(Self {
                    right,
                    up: forward.cross(right),
                    forward,
                });
            }
        }
        Err(SphericalError::InvalidVector)
    }

    /// Orthographic projection: the visible hemisphere maps to the unit disk. Returns the
    /// picture coordinates and whether the point is on the visible side.
    pub fn orthographic(self, p: SpherePoint) -> ((f64, f64), bool) {
        (
            (p.0.dot(self.right), p.0.dot(self.up)),
            p.0.dot(self.forward) >= 0.0,
        )
    }

    /// Stereographic projection from the point opposite the view centre: the whole sphere
    /// maps to the plane, the centre to the origin. The projection pole itself has no
    /// image (`None`), and points near it map very far away.
    pub fn stereographic(self, p: SpherePoint) -> Option<(f64, f64)> {
        let denominator = 1.0 + p.0.dot(self.forward);
        if denominator <= RELATIVE_TOLERANCE {
            return None;
        }
        let (x, y) = (
            p.0.dot(self.right) / denominator,
            p.0.dot(self.up) / denominator,
        );
        (x.abs() <= MAX_ABS_COORDINATE && y.abs() <= MAX_ABS_COORDINATE).then_some((x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    fn sp(x: f64, y: f64, z: f64) -> SpherePoint {
        SpherePoint::new(Vec3::new(x, y, z)).unwrap()
    }

    #[test]
    fn points_are_normalized_and_bad_vectors_rejected() {
        let p = sp(3.0, 0.0, 4.0);
        assert!((p.vector().length() - 1.0).abs() < 1e-15);
        assert_eq!(
            SpherePoint::new(Vec3::new(0.0, 0.0, 0.0)),
            Err(SphericalError::ZeroVector)
        );
        assert_eq!(
            SpherePoint::new(Vec3::new(f64::NAN, 0.0, 1.0)),
            Err(SphericalError::InvalidVector)
        );
        let tiny = sp(1e-300, 0.0, 0.0);
        assert!((tiny.vector().x - 1.0).abs() < 1e-15);
    }

    #[test]
    fn distance_is_symmetric_bounded_and_exact_on_known_cases() {
        let (x, y) = (sp(1.0, 0.0, 0.0), sp(0.0, 1.0, 0.0));
        assert!((x.distance(y) - FRAC_PI_2).abs() < 1e-15);
        assert_eq!(x.distance(y), y.distance(x));
        assert_eq!(x.distance(x), 0.0);
        assert!((x.distance(x.antipode()) - PI).abs() < 1e-15);
        let (a, b) = (sp(1.0, 2.0, 3.0), sp(-3.0, 1.0, 0.5));
        let d = a.distance(b);
        assert!((0.0..=PI).contains(&d));
    }

    #[test]
    fn tiny_separations_keep_their_precision() {
        let eps = 1e-9;
        let a = sp(1.0, 0.0, 0.0);
        let b = sp(1.0, eps, 0.0);
        assert!((a.distance(b) - eps).abs() < 1e-18);
        let c = sp(-1.0, eps, 0.0);
        assert!((a.distance(c) - (PI - eps)).abs() < 1e-15);
    }

    #[test]
    fn triangle_inequality() {
        let (a, b, c) = (sp(1.0, 0.2, 0.1), sp(-0.3, 1.0, 0.4), sp(0.2, -0.5, 1.0));
        assert!(a.distance(c) <= a.distance(b) + b.distance(c) + 1e-15);
    }

    #[test]
    fn great_circle_contains_both_points() {
        let (a, b) = (sp(1.0, 2.0, 3.0), sp(-1.0, 0.5, 2.0));
        let circle = a.great_circle(b).unwrap();
        assert!(a.lies_on(circle) && b.lies_on(circle));
        assert!((circle.normal().length() - 1.0).abs() < 1e-15);
        assert!(a.midpoint(b).unwrap().lies_on(circle));
    }

    #[test]
    fn coincident_and_antipodal_points_are_explicit() {
        let a = sp(1.0, 2.0, 3.0);
        assert_eq!(a.great_circle(a), Err(SphericalError::Coincident));
        assert_eq!(a.great_circle(a.antipode()), Err(SphericalError::Antipodal));
        assert_eq!(a.midpoint(a.antipode()), Err(SphericalError::Antipodal));
        assert_eq!(a.midpoint(a).unwrap(), a);
    }

    #[test]
    fn midpoint_is_equidistant_and_halves_the_distance() {
        let (a, b) = (sp(1.0, 0.0, 0.0), sp(0.0, 1.0, 1.0));
        let m = a.midpoint(b).unwrap();
        assert!((a.distance(m) - m.distance(b)).abs() < 1e-14);
        assert!((a.distance(m) * 2.0 - a.distance(b)).abs() < 1e-14);
        assert!(a.midpoint(b).unwrap().distance(b.midpoint(a).unwrap()) < 1e-15);
    }

    #[test]
    fn great_circles_meet_in_two_antipodal_points() {
        let c1 = GreatCircle::from_normal(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        let c2 = GreatCircle::from_normal(Vec3::new(1.0, 1.0, 0.3)).unwrap();
        let [p, q] = c1.intersect(c2).unwrap();
        for point in [p, q] {
            assert!(point.lies_on(c1) && point.lies_on(c2));
        }
        assert!((p.distance(q) - PI).abs() < 1e-15);
        assert_eq!(c1.intersect(c1), Err(SphericalError::Coincident));
        let flipped = GreatCircle::from_normal(Vec3::new(0.0, 0.0, -2.0)).unwrap();
        assert_eq!(c1.intersect(flipped), Err(SphericalError::Coincident));
    }

    #[test]
    fn orthographic_projection_marks_the_hidden_hemisphere() {
        let frame = ViewFrame::looking_at(sp(0.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 0.0)).unwrap();
        let ((x, y), visible) = frame.orthographic(sp(0.0, 0.0, 1.0));
        assert!(visible && x.abs() < 1e-15 && y.abs() < 1e-15);
        let (_, visible) = frame.orthographic(sp(0.0, 0.0, -1.0));
        assert!(!visible);
        // The equator projects to the unit circle.
        let ((x, y), visible) = frame.orthographic(sp(0.6, 0.8, 0.0));
        assert!(visible);
        assert!((x.hypot(y) - 1.0).abs() < 1e-15);
    }

    #[test]
    fn stereographic_projection_has_one_singularity() {
        let frame = ViewFrame::looking_at(sp(0.0, 0.0, 1.0), Vec3::new(0.0, 1.0, 0.0)).unwrap();
        assert_eq!(frame.stereographic(sp(0.0, 0.0, -1.0)), None);
        let (x, y) = frame.stereographic(sp(0.0, 0.0, 1.0)).unwrap();
        assert!(x.abs() < 1e-15 && y.abs() < 1e-15);
        // The equator maps to the unit circle; a point near the pole maps far away.
        let (x, y) = frame.stereographic(sp(0.6, 0.8, 0.0)).unwrap();
        assert!((x.hypot(y) - 1.0).abs() < 1e-15);
        let (x, y) = frame.stereographic(sp(1e-3, 0.0, -1.0)).unwrap();
        assert!(x.hypot(y) > 1e2);
    }

    #[test]
    fn view_frame_survives_an_up_hint_parallel_to_the_view() {
        let frame = ViewFrame::looking_at(sp(0.0, 0.0, 1.0), Vec3::new(0.0, 0.0, 5.0)).unwrap();
        let ((x, y), _) = frame.orthographic(sp(1.0, 0.0, 0.0));
        assert!((x.hypot(y) - 1.0).abs() < 1e-15);
    }

    #[test]
    #[ignore = "timing probe; run with --ignored --nocapture"]
    fn timing_probe() {
        for n in [100_usize, 1_000, 10_000, 100_000] {
            let start = std::time::Instant::now();
            let mut sum = 0.0;
            for i in 0..n {
                let t = i as f64;
                sum += sp(t, 1.0, 2.0).distance(sp(1.0, t, -1.0));
            }
            println!("{n} distances: {:?} ({sum:.3})", start.elapsed());
        }
    }
}
