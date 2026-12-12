//! The real projective plane P²(ℝ) in homogeneous coordinates.
//!
//! This is an incidence geometry: points `(x:y:z)` and lines `(a:b:c)` with the
//! incidence `ax + by + cz = 0`. It has no distance, angle or circle of its own and is
//! not a curvature value; see [`crate::geometry`].
//!
//! Every stored triple is *canonical*: scaled to unit Euclidean norm, with the first
//! component whose magnitude exceeds [`CANONICAL_SIGN_THRESHOLD`] positive. Equality up
//! to scale is therefore decided by [`HPoint::same_as`] / [`HLine::same_as`] with a
//! tolerance, never by `==`. Points at infinity (`z ≈ 0`) are ordinary, valid points.

use crate::{Vec2, MAX_ABS_COORDINATE, RELATIVE_TOLERANCE};
use std::error::Error;
use std::fmt;

/// A normalized homogeneous triple whose component is below this is treated as zero when
/// choosing the canonical sign. It is only a representation choice, not a geometric test.
const CANONICAL_SIGN_THRESHOLD: f64 = 1e-3;

/// Smallest `|det M| / ‖M‖_F³` accepted for a projective transformation. For an
/// orthogonal matrix this ratio is about 0.19; a value below the limit means the matrix
/// collapses the plane too much to be inverted reliably.
pub const MATRIX_DETERMINANT_LIMIT: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectiveError {
    /// A coordinate is NaN, infinite or beyond `MAX_ABS_COORDINATE`.
    InvalidCoordinate,
    /// `(0, 0, 0)` is not a projective point or line.
    ZeroVector,
    /// The two points (or lines) are the same, so they do not determine a unique line (point).
    Coincident,
    /// The matrix is singular or too close to singular to be a projective transformation.
    SingularMatrix,
    /// Points that must lie on one line do not.
    NotCollinear,
}

impl fmt::Display for ProjectiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCoordinate => write!(f, "coordinates must be finite and within range"),
            Self::ZeroVector => write!(f, "(0, 0, 0) is not a projective point or line"),
            Self::Coincident => write!(f, "the two objects coincide"),
            Self::SingularMatrix => write!(f, "the matrix is singular or nearly singular"),
            Self::NotCollinear => write!(f, "the points are not on one line"),
        }
    }
}

impl Error for ProjectiveError {}

/// Scales to unit norm without overflow or underflow and fixes the sign.
fn canonical(v: [f64; 3], check_range: bool) -> Result<[f64; 3], ProjectiveError> {
    if v.iter()
        .any(|c| !c.is_finite() || (check_range && c.abs() > MAX_ABS_COORDINATE))
    {
        return Err(ProjectiveError::InvalidCoordinate);
    }
    let largest = v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if largest == 0.0 {
        return Err(ProjectiveError::ZeroVector);
    }
    let scaled = [v[0] / largest, v[1] / largest, v[2] / largest];
    let norm = (scaled[0] * scaled[0] + scaled[1] * scaled[1] + scaled[2] * scaled[2]).sqrt();
    let mut out = [scaled[0] / norm, scaled[1] / norm, scaled[2] / norm];
    if let Some(first) = out.iter().find(|c| c.abs() > CANONICAL_SIGN_THRESHOLD) {
        if *first < 0.0 {
            out = [-out[0], -out[1], -out[2]];
        }
    }
    // Normalize negative zero so equal triples print and serialize identically.
    for c in &mut out {
        if *c == 0.0 {
            *c = 0.0;
        }
    }
    Ok(out)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// Cross product of two canonical triples as a canonical triple, or `Coincident` when the
/// inputs are the same up to scale.
fn cross_canonical(a: [f64; 3], b: [f64; 3]) -> Result<[f64; 3], ProjectiveError> {
    let c = cross(a, b);
    // a and b are unit vectors, so |a × b| = sin(angle between them).
    if norm(c) <= RELATIVE_TOLERANCE {
        return Err(ProjectiveError::Coincident);
    }
    canonical(c, false)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HPoint([f64; 3]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HLine([f64; 3]);

impl HPoint {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, ProjectiveError> {
        canonical([x, y, z], true).map(Self)
    }

    /// The finite point `(x, y)` of the Euclidean plane, as `(x : y : 1)`.
    pub fn from_affine(p: Vec2) -> Result<Self, ProjectiveError> {
        Self::new(p.x, p.y, 1.0)
    }

    /// The point at infinity in direction `(dx, dy)`, i.e. `(dx : dy : 0)`.
    pub fn at_infinity(dx: f64, dy: f64) -> Result<Self, ProjectiveError> {
        Self::new(dx, dy, 0.0)
    }

    /// Canonical components (unit norm).
    pub fn coords(self) -> [f64; 3] {
        self.0
    }

    pub fn is_at_infinity(self) -> bool {
        self.0[2].abs() <= RELATIVE_TOLERANCE
    }

    /// The Euclidean position, or `None` for a point at infinity.
    pub fn to_affine(self) -> Option<Vec2> {
        if self.is_at_infinity() {
            return None;
        }
        let p = Vec2::new(self.0[0] / self.0[2], self.0[1] / self.0[2]);
        p.is_valid().then_some(p)
    }

    /// Whether both triples name the same point (equal up to a nonzero scale).
    pub fn same_as(self, other: Self) -> bool {
        norm(cross(self.0, other.0)) <= RELATIVE_TOLERANCE
    }

    pub fn lies_on(self, line: HLine) -> bool {
        dot(self.0, line.0).abs() <= RELATIVE_TOLERANCE
    }

    /// The line through two distinct points.
    pub fn join(self, other: Self) -> Result<HLine, ProjectiveError> {
        cross_canonical(self.0, other.0).map(HLine)
    }

    /// `(α, β)` with `c = α·self + β·b` for the canonical triples, when `self`, `b` and `c` are
    /// collinear and `self` and `b` differ. The pair depends on the chosen scales of the triples,
    /// but ratios of these pairs do not.
    fn coordinates_of(self, b: Self, c: Self) -> Result<(f64, f64), ProjectiveError> {
        let normal = cross(self.0, b.0);
        let n2 = dot(normal, normal);
        if n2.sqrt() <= RELATIVE_TOLERANCE {
            return Err(ProjectiveError::Coincident);
        }
        // `c` is a unit vector, so this is the sine of its angle to the plane of the other two.
        if dot(c.0, normal).abs() > RELATIVE_TOLERANCE * n2.sqrt() {
            return Err(ProjectiveError::NotCollinear);
        }
        Ok((
            dot(cross(c.0, b.0), normal) / n2,
            dot(cross(self.0, c.0), normal) / n2,
        ))
    }

    /// The harmonic conjugate of `c` with respect to `self` and `b`: the point `d` on their line
    /// with cross-ratio `(self, b; c, d) = -1`. It is the point at infinity when `c` is the midpoint.
    pub fn harmonic_conjugate(self, b: Self, c: Self) -> Result<Self, ProjectiveError> {
        let (alpha, beta) = self.coordinates_of(b, c)?;
        canonical(
            [
                alpha * self.0[0] - beta * b.0[0],
                alpha * self.0[1] - beta * b.0[1],
                alpha * self.0[2] - beta * b.0[2],
            ],
            false,
        )
        .map(Self)
    }

    /// The cross-ratio `(self, b; c, d) = (AC · BD) / (BC · AD)` of four collinear points. It is
    /// undefined (an error) when it would be infinite, that is when `c = b` or `d = self`.
    pub fn cross_ratio(self, b: Self, c: Self, d: Self) -> Result<f64, ProjectiveError> {
        let (alpha, beta) = self.coordinates_of(b, c)?;
        let (gamma, delta) = self.coordinates_of(b, d)?;
        let denominator = alpha * delta;
        // The pairs are components of unit vectors, so this is a test against zero at a scale of one.
        if denominator.abs() <= RELATIVE_TOLERANCE {
            return Err(ProjectiveError::Coincident);
        }
        Ok(beta * gamma / denominator)
    }
}

impl HLine {
    pub fn new(a: f64, b: f64, c: f64) -> Result<Self, ProjectiveError> {
        canonical([a, b, c], true).map(Self)
    }

    /// The line at infinity, `z = 0`.
    pub fn at_infinity() -> Self {
        Self([0.0, 0.0, 1.0])
    }

    pub fn coords(self) -> [f64; 3] {
        self.0
    }

    pub fn is_at_infinity(self) -> bool {
        self.0[0].abs() <= RELATIVE_TOLERANCE && self.0[1].abs() <= RELATIVE_TOLERANCE
    }

    pub fn same_as(self, other: Self) -> bool {
        norm(cross(self.0, other.0)) <= RELATIVE_TOLERANCE
    }

    pub fn contains(self, point: HPoint) -> bool {
        point.lies_on(self)
    }

    /// The point where two distinct lines meet. Parallel Euclidean lines meet at a point
    /// at infinity.
    pub fn meet(self, other: Self) -> Result<HPoint, ProjectiveError> {
        cross_canonical(self.0, other.0).map(HPoint)
    }
}

/// A projective transformation: a nonsingular 3×3 matrix, defined up to nonzero scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3([[f64; 3]; 3]);

impl Matrix3 {
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// Validates finiteness and that the matrix is far enough from singular.
    pub fn new(rows: [[f64; 3]; 3]) -> Result<Self, ProjectiveError> {
        if rows.iter().flatten().any(|c| !c.is_finite()) {
            return Err(ProjectiveError::InvalidCoordinate);
        }
        let largest = rows.iter().flatten().fold(0.0_f64, |m, c| m.max(c.abs()));
        if largest == 0.0 {
            return Err(ProjectiveError::SingularMatrix);
        }
        // Work on a scaled copy so the ratio test cannot overflow.
        let mut scaled = rows;
        for c in scaled.iter_mut().flatten() {
            *c /= largest;
        }
        let m = Self(scaled);
        let frobenius = scaled.iter().flatten().map(|c| c * c).sum::<f64>().sqrt();
        if m.determinant().abs() / frobenius.powi(3) < MATRIX_DETERMINANT_LIMIT {
            return Err(ProjectiveError::SingularMatrix);
        }
        Ok(m)
    }

    pub fn rows(self) -> [[f64; 3]; 3] {
        self.0
    }

    fn determinant(self) -> f64 {
        let m = self.0;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    fn cofactors(self) -> [[f64; 3]; 3] {
        let m = self.0;
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let (r0, r1) = ((i + 1) % 3, (i + 2) % 3);
                let (c0, c1) = ((j + 1) % 3, (j + 2) % 3);
                *cell = m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0];
            }
        }
        out
    }

    /// The transformation that takes the unit points `(1:0:0)`, `(0:1:0)`, `(0:0:1)` and `(1:1:1)`
    /// to four points no three of which are collinear.
    fn from_standard_frame(points: [HPoint; 4]) -> Result<Self, ProjectiveError> {
        let [a, b, c, d] = points.map(HPoint::coords);
        let determinant = dot(a, cross(b, c));
        if determinant.abs() <= RELATIVE_TOLERANCE {
            return Err(ProjectiveError::SingularMatrix);
        }
        // Cramer's rule for d = l0·a + l1·b + l2·c.
        let l0 = dot(d, cross(b, c)) / determinant;
        let l1 = dot(a, cross(d, c)) / determinant;
        let l2 = dot(a, cross(b, d)) / determinant;
        Self::new([
            [l0 * a[0], l1 * b[0], l2 * c[0]],
            [l0 * a[1], l1 * b[1], l2 * c[1]],
            [l0 * a[2], l1 * b[2], l2 * c[2]],
        ])
    }

    /// The one transformation that takes four points (no three collinear) to four others, in order.
    pub fn taking(from: [HPoint; 4], to: [HPoint; 4]) -> Result<Self, ProjectiveError> {
        Self::from_standard_frame(to)?.then_after(Self::from_standard_frame(from)?.inverse()?)
    }

    /// The inverse transformation (the adjugate, which is the inverse up to scale).
    pub fn inverse(self) -> Result<Self, ProjectiveError> {
        let c = self.cofactors();
        let adjugate = [
            [c[0][0], c[1][0], c[2][0]],
            [c[0][1], c[1][1], c[2][1]],
            [c[0][2], c[1][2], c[2][2]],
        ];
        Self::new(adjugate)
    }

    /// `self` applied after `other`.
    pub fn then_after(self, other: Self) -> Result<Self, ProjectiveError> {
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| self.0[i][k] * other.0[k][j]).sum();
            }
        }
        Self::new(out)
    }

    fn mul_vec(self, v: [f64; 3]) -> [f64; 3] {
        [dot(self.0[0], v), dot(self.0[1], v), dot(self.0[2], v)]
    }

    pub fn apply(self, point: HPoint) -> Result<HPoint, ProjectiveError> {
        canonical(self.mul_vec(point.0), false).map(HPoint)
    }

    /// Lines transform by the inverse transpose, so incidence is preserved.
    pub fn apply_line(self, line: HLine) -> Result<HLine, ProjectiveError> {
        let c = self.cofactors();
        canonical(
            [dot(c[0], line.0), dot(c[1], line.0), dot(c[2], line.0)],
            false,
        )
        .map(HLine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64, z: f64) -> HPoint {
        HPoint::new(x, y, z).unwrap()
    }

    #[test]
    fn scale_equivalence_including_negative_factors() {
        let a = p(1.0, 2.0, 3.0);
        for k in [2.0, -2.0, 1e-6, -1e6] {
            assert!(a.same_as(p(k, 2.0 * k, 3.0 * k)));
        }
        assert_eq!(a.coords(), p(-5.0, -10.0, -15.0).coords());
        assert!(!a.same_as(p(1.0, 2.0, 3.1)));
    }

    #[test]
    fn rejects_invalid_coordinates() {
        assert_eq!(HPoint::new(0.0, 0.0, 0.0), Err(ProjectiveError::ZeroVector));
        assert_eq!(
            HPoint::new(f64::NAN, 0.0, 1.0),
            Err(ProjectiveError::InvalidCoordinate)
        );
        assert_eq!(
            HLine::new(f64::INFINITY, 0.0, 1.0),
            Err(ProjectiveError::InvalidCoordinate)
        );
        assert!(HPoint::new(MAX_ABS_COORDINATE * 10.0, 0.0, 1.0).is_err());
    }

    #[test]
    fn huge_and_tiny_components_normalize_without_overflow() {
        let big = p(1e9, 1e9, 1e9);
        let tiny = p(1e-300, 1e-300, 1e-300);
        assert!(big.same_as(tiny));
        assert!((norm(tiny.coords()) - 1.0).abs() < 1e-15);
    }

    #[test]
    fn join_is_incident_with_both_points_and_symmetric() {
        let a = HPoint::from_affine(Vec2::new(1.0, 2.0)).unwrap();
        let b = HPoint::from_affine(Vec2::new(-3.0, 5.0)).unwrap();
        let line = a.join(b).unwrap();
        assert!(a.lies_on(line) && b.lies_on(line));
        assert!(line.same_as(b.join(a).unwrap()));
    }

    #[test]
    fn meet_is_incident_with_both_lines() {
        let l1 = HLine::new(1.0, -1.0, 0.0).unwrap();
        let l2 = HLine::new(1.0, 1.0, -2.0).unwrap();
        let x = l1.meet(l2).unwrap();
        assert!(l1.contains(x) && l2.contains(x));
        let affine = x.to_affine().unwrap();
        assert!((affine.x - 1.0).abs() < 1e-12 && (affine.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn parallel_euclidean_lines_meet_at_infinity() {
        // y = 0 and y = 1: both have direction (1, 0).
        let l1 = HLine::new(0.0, 1.0, 0.0).unwrap();
        let l2 = HLine::new(0.0, 1.0, -1.0).unwrap();
        let x = l1.meet(l2).unwrap();
        assert!(x.is_at_infinity());
        assert_eq!(x.to_affine(), None);
        assert!(x.same_as(HPoint::at_infinity(1.0, 0.0).unwrap()));
        assert!(HLine::at_infinity().contains(x));
    }

    #[test]
    fn duality_of_join_and_meet() {
        // Treating a point's triple as a line (and vice versa) swaps join and meet.
        let a = p(1.0, 2.0, 3.0);
        let b = p(-2.0, 0.5, 1.0);
        let line = a.join(b).unwrap();
        let da = HLine::new(a.coords()[0], a.coords()[1], a.coords()[2]).unwrap();
        let db = HLine::new(b.coords()[0], b.coords()[1], b.coords()[2]).unwrap();
        let dual_point = da.meet(db).unwrap();
        assert_eq!(dual_point.coords(), line.coords());
    }

    #[test]
    fn coincident_points_and_lines_are_reported() {
        let a = p(1.0, 2.0, 3.0);
        assert_eq!(
            a.join(p(-2.0, -4.0, -6.0)),
            Err(ProjectiveError::Coincident)
        );
        let l = HLine::new(1.0, 2.0, 3.0).unwrap();
        assert_eq!(l.meet(l), Err(ProjectiveError::Coincident));
    }

    #[test]
    fn affine_round_trip() {
        let v = Vec2::new(-4.5, 7.25);
        let back = HPoint::from_affine(v).unwrap().to_affine().unwrap();
        assert!((back.x - v.x).abs() < 1e-12 && (back.y - v.y).abs() < 1e-12);
    }

    #[test]
    fn transformations_preserve_incidence() {
        let h = Matrix3::new([[2.0, 1.0, 0.5], [-1.0, 3.0, 0.2], [0.1, 0.3, 1.0]]).unwrap();
        let a = p(1.0, 2.0, 1.0);
        let b = p(-1.0, 4.0, 1.0);
        let c = HPoint::new(0.0, 0.0, 1.0).unwrap();
        let line = a.join(b).unwrap();
        let moved = h.apply_line(line).unwrap();
        assert!(h.apply(a).unwrap().lies_on(moved));
        assert!(h.apply(b).unwrap().lies_on(moved));
        assert_eq!(c.lies_on(line), h.apply(c).unwrap().lies_on(moved));
        // Transforming the join equals joining the transforms.
        let joined = h.apply(a).unwrap().join(h.apply(b).unwrap()).unwrap();
        assert!(joined.same_as(moved));
    }

    #[test]
    fn a_transformation_can_send_a_finite_point_to_infinity() {
        let h = Matrix3::new([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]).unwrap_err();
        assert_eq!(h, ProjectiveError::SingularMatrix);
        // x -> (x : y : x - 1) sends the finite point (1, 3) to infinity.
        let h = Matrix3::new([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, -1.0]]).unwrap();
        let image = h
            .apply(HPoint::from_affine(Vec2::new(1.0, 3.0)).unwrap())
            .unwrap();
        assert!(image.is_at_infinity());
    }

    #[test]
    fn inverse_and_composition_round_trip() {
        let h = Matrix3::new([[2.0, 1.0, 0.5], [-1.0, 3.0, 0.2], [0.1, 0.3, 1.0]]).unwrap();
        let a = p(1.0, 2.0, 1.0);
        let back = h.inverse().unwrap().apply(h.apply(a).unwrap()).unwrap();
        assert!(back.same_as(a));
        let id = h.inverse().unwrap().then_after(h).unwrap();
        assert!(id.apply(a).unwrap().same_as(a));
        assert!(Matrix3::IDENTITY.apply(a).unwrap().same_as(a));
    }

    #[test]
    fn singular_and_nearly_singular_matrices_are_rejected() {
        assert_eq!(
            Matrix3::new([[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 1.0, 1.0]]),
            Err(ProjectiveError::SingularMatrix)
        );
        assert_eq!(
            Matrix3::new([[0.0; 3]; 3]),
            Err(ProjectiveError::SingularMatrix)
        );
        assert_eq!(
            Matrix3::new([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1e-12]]),
            Err(ProjectiveError::SingularMatrix)
        );
        assert_eq!(
            Matrix3::new([[f64::NAN, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            Err(ProjectiveError::InvalidCoordinate)
        );
        // A huge but well-conditioned matrix is fine (scale does not matter).
        assert!(Matrix3::new([[1e200, 0.0, 0.0], [0.0, 1e200, 0.0], [0.0, 0.0, 1e200]]).is_ok());
    }

    fn affine(x: f64, y: f64) -> HPoint {
        HPoint::from_affine(Vec2::new(x, y)).unwrap()
    }

    #[test]
    fn the_harmonic_conjugate_of_a_midpoint_is_at_infinity() {
        let d = affine(0.0, 0.0)
            .harmonic_conjugate(affine(2.0, 0.0), affine(1.0, 0.0))
            .unwrap();
        assert!(d.is_at_infinity());
        assert!(d.same_as(HPoint::at_infinity(1.0, 0.0).unwrap()));
    }

    #[test]
    fn harmonic_conjugates_have_cross_ratio_minus_one_and_come_back() {
        let (a, b) = (affine(-1.0, 1.0), affine(3.0, 2.0));
        // c is 0.3 of the way from a to b on their line.
        let c = affine(-1.0 + 0.3 * 4.0, 1.0 + 0.3);
        let d = a.harmonic_conjugate(b, c).unwrap();
        assert!((a.cross_ratio(b, c, d).unwrap() + 1.0).abs() < 1e-10);
        // Taking the conjugate twice returns the point, and a and b swap freely.
        assert!(a.harmonic_conjugate(b, d).unwrap().same_as(c));
        assert!(b.harmonic_conjugate(a, c).unwrap().same_as(d));
    }

    #[test]
    fn the_cross_ratio_matches_the_affine_formula() {
        // (A, B; C, D) = (c - a)(d - b) / ((c - b)(d - a)) for coordinates on the line.
        let at = |t: f64| affine(t, 2.0 * t + 1.0);
        let (a, b, c, d) = (0.0, 1.0, 2.0, 3.0);
        let expected = (c - a) * (d - b) / ((c - b) * (d - a));
        let got = at(a).cross_ratio(at(b), at(c), at(d)).unwrap();
        assert!((got - expected).abs() < 1e-10, "{got} vs {expected}");
        // A point at infinity works the same: (0, 1; 2, ∞) = (c - a) / (c - b) = 2.
        let infinity = HPoint::at_infinity(1.0, 2.0).unwrap();
        let got = at(a).cross_ratio(at(b), at(c), infinity).unwrap();
        assert!((got - (c - a) / (c - b)).abs() < 1e-10);
    }

    #[test]
    fn collinearity_and_degeneracy_are_reported() {
        let (a, b) = (affine(0.0, 0.0), affine(1.0, 0.0));
        assert_eq!(
            a.harmonic_conjugate(b, affine(0.5, 0.1)),
            Err(ProjectiveError::NotCollinear)
        );
        assert_eq!(
            a.harmonic_conjugate(a, affine(0.5, 0.0)),
            Err(ProjectiveError::Coincident)
        );
        // (A, B; B, D) is zero and (A, B; C, A) is infinite: the second has no value.
        assert_eq!(
            a.cross_ratio(b, affine(2.0, 0.0), a),
            Err(ProjectiveError::Coincident)
        );
    }

    #[test]
    fn the_cross_ratio_is_kept_by_a_transformation() {
        let h = Matrix3::new([[2.0, 1.0, 0.5], [-1.0, 3.0, 0.2], [0.1, 0.3, 1.0]]).unwrap();
        let at = |t: f64| affine(-2.0 + t, 1.0 + 0.5 * t);
        let ps = [at(0.0), at(1.0), at(2.5), at(4.0)];
        let before = ps[0].cross_ratio(ps[1], ps[2], ps[3]).unwrap();
        let q = ps.map(|p| h.apply(p).unwrap());
        let after = q[0].cross_ratio(q[1], q[2], q[3]).unwrap();
        assert!((before - after).abs() < 1e-9, "{before} vs {after}");
    }

    #[test]
    fn four_point_pairs_determine_the_transformation() {
        let from = [
            affine(0.0, 0.0),
            affine(1.0, 0.0),
            affine(1.0, 1.0),
            affine(0.0, 1.0),
        ];
        let to = [
            affine(0.0, 0.0),
            affine(2.0, 0.0),
            affine(3.0, 2.0),
            affine(0.0, 1.0),
        ];
        let h = Matrix3::taking(from, to).unwrap();
        for (p, q) in from.iter().zip(to.iter()) {
            assert!(h.apply(*p).unwrap().same_as(*q));
        }
        // It keeps lines, and the centre of the square goes where the diagonals meet.
        let centre = affine(0.0, 0.0)
            .join(affine(1.0, 1.0))
            .unwrap()
            .meet(affine(1.0, 0.0).join(affine(0.0, 1.0)).unwrap())
            .unwrap();
        let image_centre = to[0]
            .join(to[2])
            .unwrap()
            .meet(to[1].join(to[3]).unwrap())
            .unwrap();
        assert!(h.apply(centre).unwrap().same_as(image_centre));
    }

    #[test]
    fn a_transformation_needs_four_points_in_general_position() {
        let from = [
            affine(0.0, 0.0),
            affine(1.0, 0.0),
            affine(2.0, 0.0),
            affine(0.0, 1.0),
        ];
        let to = [
            affine(0.0, 0.0),
            affine(1.0, 0.0),
            affine(1.0, 1.0),
            affine(0.0, 1.0),
        ];
        assert_eq!(
            Matrix3::taking(from, to),
            Err(ProjectiveError::SingularMatrix)
        );
        assert_eq!(
            Matrix3::taking(to, from),
            Err(ProjectiveError::SingularMatrix)
        );
    }

    #[test]
    #[ignore = "timing probe; run with --ignored --nocapture"]
    fn timing_probe() {
        for n in [100_usize, 1_000, 10_000, 100_000] {
            let start = std::time::Instant::now();
            let mut hits = 0usize;
            for i in 0..n {
                let t = i as f64;
                let a = p(t, 1.0, 1.0);
                let b = p(-t, 2.0, 1.0);
                let l = a.join(b).unwrap();
                hits += usize::from(a.lies_on(l));
            }
            println!("{n} join+incident: {:?} ({hits})", start.elapsed());
        }
    }
}
