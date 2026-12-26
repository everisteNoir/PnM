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

    /// The line `x X + y Y + z Z = 0` for the point `(x : y : z)`: on the sphere, the great circle at right angles to it.
    pub fn dual(self) -> HLine {
        HLine(self.0)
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

    /// The image of this point under the involution (harmonic homology) with centre `o` and axis `axis`:
    /// `(l·o) p − 2 (l·p) o`. The centre may not lie on the axis.
    pub fn involution(self, o: Self, axis: HLine) -> Result<Self, ProjectiveError> {
        let (p, o, l) = (self.coords(), o.coords(), axis.coords());
        let dot = |a: [f64; 3]| a[0] * l[0] + a[1] * l[1] + a[2] * l[2];
        let (lo, lp) = (dot(o), dot(p));
        if lo.abs() <= RELATIVE_TOLERANCE {
            return Err(ProjectiveError::SingularMatrix);
        }
        Self::new(
            lo * p[0] - 2.0 * lp * o[0],
            lo * p[1] - 2.0 * lp * o[1],
            lo * p[2] - 2.0 * lp * o[2],
        )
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

    /// The point whose dual this line is.
    pub fn dual(self) -> HPoint {
        HPoint(self.0)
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

/// Determinant of a small square matrix by elimination with partial pivoting.
fn determinant_of(mut m: Vec<Vec<f64>>) -> f64 {
    let n = m.len();
    let mut det = 1.0;
    for col in 0..n {
        let pivot = (col..n).fold(col, |best, row| {
            if m[row][col].abs() > m[best][col].abs() {
                row
            } else {
                best
            }
        });
        if m[pivot][col] == 0.0 {
            return 0.0;
        }
        if pivot != col {
            m.swap(pivot, col);
            det = -det;
        }
        det *= m[col][col];
        for row in col + 1..n {
            let factor = m[row][col] / m[col][col];
            for k in col..n {
                m[row][k] -= factor * m[col][k];
            }
        }
    }
    det
}

/// Eigenvalues and eigenvectors (as columns) of a symmetric 3×3 matrix, by Jacobi rotations.
pub(crate) fn symmetric_eigen(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..64 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off <= f64::EPSILON * (a[0][0].abs() + a[1][1].abs() + a[2][2].abs()).max(1.0) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q] == 0.0 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for row in a.iter_mut() {
                let (akp, akq) = (row[p], row[q]);
                row[p] = c * akp - s * akq;
                row[q] = s * akp + c * akq;
            }
            for k in 0..3 {
                let (apk, aqk) = (a[p][k], a[q][k]);
                a[p][k] = c * apk - s * aqk;
                a[q][k] = s * apk + c * aqk;
            }
            for row in v.iter_mut() {
                let (vkp, vkq) = (row[p], row[q]);
                row[p] = c * vkp - s * vkq;
                row[q] = s * vkp + c * vkq;
            }
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

/// A non-degenerate conic of the projective plane: the points `p` with `pᵀ M p = 0` for a symmetric 3×3
/// matrix `M`. Ellipses, parabolas and hyperbolas are all the same curve here, told apart only by how
/// they meet the line at infinity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HConic([[f64; 3]; 3]);

impl HConic {
    /// The conic through five points, no three of them collinear (and so no two equal).
    pub fn through(points: [HPoint; 5]) -> Result<Self, ProjectiveError> {
        let rows: Vec<[f64; 6]> = points
            .iter()
            .map(|p| {
                let [x, y, z] = p.coords();
                [x * x, x * y, y * y, x * z, y * z, z * z]
            })
            .collect();
        // The coefficients are the signed 5×5 minors of the 5×6 system (its null vector).
        let mut q = [0.0; 6];
        for (skip, value) in q.iter_mut().enumerate() {
            let minor = determinant_of(
                rows.iter()
                    .map(|row| (0..6).filter(|c| *c != skip).map(|c| row[c]).collect())
                    .collect(),
            );
            *value = if skip % 2 == 0 { minor } else { -minor };
        }
        let largest = q.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
        if largest == 0.0 {
            return Err(ProjectiveError::SingularMatrix);
        }
        let q = q.map(|c| c / largest);
        // A conic through five points is degenerate (a pair of lines) when three of them are collinear.
        Matrix3::new([
            [q[0], q[1] / 2.0, q[3] / 2.0],
            [q[1] / 2.0, q[2], q[4] / 2.0],
            [q[3] / 2.0, q[4] / 2.0, q[5]],
        ])
        .map(|m| Self(m.rows()))
    }

    /// The conic that touches five lines, no three of them through one point. By duality the lines are five
    /// points of the dual plane; the conic through those has the inverse matrix.
    pub fn touching(lines: [HLine; 5]) -> Result<Self, ProjectiveError> {
        Self::through(lines.map(HLine::dual))?.dual()
    }

    fn matrix(self) -> Matrix3 {
        Matrix3(self.0)
    }

    /// The symmetric matrix, scaled so that its largest entry is 1 in size.
    pub(crate) fn rows(self) -> [[f64; 3]; 3] {
        self.0
    }

    /// The bilinear form `pᵀ M q`; zero for two points that are conjugate, and `form(p, p) = 0` on the conic.
    pub fn form(self, p: HPoint, q: HPoint) -> f64 {
        let mq = self.matrix().mul_vec(q.0);
        p.0[0] * mq[0] + p.0[1] * mq[1] + p.0[2] * mq[2]
    }

    /// Where the line through the points `p0` and `p1` meets the conic, as weights `(s, t)` of those two
    /// points (the meet is `s p0 + t p1`): none for a line that misses the conic, one repeated for a tangent.
    pub fn meet_weights(self, p0: HPoint, p1: HPoint) -> Option<[(f64, f64); 2]> {
        let (a, b, c) = (self.form(p0, p0), self.form(p0, p1), self.form(p1, p1));
        let scale = a.abs().max(b.abs()).max(c.abs());
        if scale == 0.0 {
            return None;
        }
        let (a, b, c) = (a / scale, b / scale, c / scale);
        let mut disc = b * b - a * c;
        // A discriminant that is zero up to rounding is a tangent: one double root, not two close ones.
        if disc.abs() <= RELATIVE_TOLERANCE * (b * b + (a * c).abs()) {
            disc = 0.0;
        } else if disc < 0.0 {
            return None;
        }
        let q = -(b + if b < 0.0 { -1.0 } else { 1.0 } * disc.sqrt());
        if q == 0.0 {
            // b = 0 and a double root at one end of the line.
            let root = if a == 0.0 { (1.0, 0.0) } else { (0.0, 1.0) };
            return Some([root, root]);
        }
        Some([(q, a), (c, q)])
    }

    /// The common points of this conic and `other`, at most four, in the order met going round this conic
    /// from the tangent at `anchor`, a point on it: every line through the anchor meets the conic once more,
    /// and the direction of that line is the parameter. Empty when the two are one conic.
    pub fn meet_conic(self, other: Self, anchor: HPoint) -> Vec<HPoint> {
        const STEPS: usize = 1440;
        let pi = std::f64::consts::PI;
        let at = |theta: f64| -> Option<HPoint> {
            // The line through the anchor and the point at infinity in the direction `theta`.
            let l = HPoint::new(theta.cos(), theta.sin(), 0.0).ok()?;
            let (a, b) = (self.form(l, l), self.form(anchor, l));
            let (p, q) = (anchor.coords(), l.coords());
            HPoint::new(
                a * p[0] - 2.0 * b * q[0],
                a * p[1] - 2.0 * b * q[1],
                a * p[2] - 2.0 * b * q[2],
            )
            .ok()
        };
        let value = |theta: f64| at(theta).map_or(0.0, |p| other.form(p, p));
        let size = other.0.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
        let step = pi / STEPS as f64;
        let samples: Vec<f64> = (0..STEPS).map(|i| value(i as f64 * step)).collect();
        let touching = size * RELATIVE_TOLERANCE;
        if samples.iter().all(|v| v.abs() <= touching) {
            return Vec::new();
        }
        let mut roots = Vec::new();
        for i in 0..STEPS {
            let (here, next) = (samples[i], samples[(i + 1) % STEPS]);
            let before = samples[(i + STEPS - 1) % STEPS];
            let theta = i as f64 * step;
            if here == 0.0 {
                roots.push(theta);
            } else if here * next < 0.0 {
                let (mut lo, mut hi) = (theta, theta + step);
                for _ in 0..60 {
                    let mid = (lo + hi) / 2.0;
                    if (value(mid) < 0.0) == (here < 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                roots.push((lo + hi) / 2.0);
            } else if here.abs() < before.abs() && here.abs() <= next.abs() && here * before > 0.0 {
                // The two may touch without crossing: close in on the least value and see if it is zero.
                let (mut lo, mut hi) = (theta - step, theta + step);
                for _ in 0..80 {
                    let third = (hi - lo) / 3.0;
                    if value(lo + third).abs() < value(hi - third).abs() {
                        hi -= third;
                    } else {
                        lo += third;
                    }
                }
                if value((lo + hi) / 2.0).abs() <= touching {
                    roots.push((lo + hi) / 2.0);
                }
            }
        }
        // Count from the tangent at the anchor, which moves with the conic and not with the screen.
        let tangent = self.polar(anchor).ok().map_or(0.0, |line| {
            let [a, b, _] = line.coords();
            (-a).atan2(b)
        });
        let key = |theta: f64| {
            let turned = (theta - tangent).rem_euclid(pi);
            if turned > pi - 1e-6 {
                0.0
            } else {
                turned
            }
        };
        roots.sort_by(|a, b| key(*a).total_cmp(&key(*b)));
        roots.into_iter().filter_map(at).take(4).collect()
    }

    /// The conic on the unit sphere `x² + y² + z² = 1`, one nappe of the cone `pᵀ M p = 0` as `steps` points of a
    /// closed curve (the other nappe is the same points negated). In the eigenbasis of `M` the cone is
    /// `a x² + b y² = c z²` with `a, b, c > 0`, which is parametrized directly, so a branch that runs off to
    /// infinity in the chart is as round here as an ellipse.
    pub fn on_sphere(self, steps: usize) -> Option<Vec<[f64; 3]>> {
        let (values, vectors) = symmetric_eigen(self.0);
        // The eigenvalue whose sign differs from the other two belongs to the axis of the cone.
        let positives = values.iter().filter(|v| **v > 0.0).count();
        let odd_sign = if positives == 1 { 1.0 } else { -1.0 };
        let axis = (0..3).find(|i| values[*i] * odd_sign > 0.0)?;
        if positives == 0 || positives == 3 {
            return None;
        }
        let [i, j] = match axis {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        };
        let (a, b, c) = (values[i].abs(), values[j].abs(), values[axis].abs());
        if a == 0.0 || b == 0.0 || c == 0.0 {
            return None;
        }
        let column = |k: usize| [vectors[0][k], vectors[1][k], vectors[2][k]];
        let (e1, e2, e3) = (column(i), column(j), column(axis));
        Some(
            (0..steps)
                .map(|k| {
                    let t = std::f64::consts::TAU * k as f64 / steps as f64;
                    let (x, y, z) = (t.cos() / a.sqrt(), t.sin() / b.sqrt(), 1.0 / c.sqrt());
                    let length = (x * x + y * y + z * z).sqrt();
                    std::array::from_fn(|n| (x * e1[n] + y * e2[n] + z * e3[n]) / length)
                })
                .collect(),
        )
    }

    /// The polar line of a point: for a point on the conic it is the tangent there.
    pub fn polar(self, point: HPoint) -> Result<HLine, ProjectiveError> {
        canonical(self.matrix().mul_vec(point.0), false).map(HLine)
    }

    /// The conic of the points that stand for the lines touching this one, when `(a : b : c)` stands for `a x + b y + c z = 0`.
    pub fn dual(self) -> Result<Self, ProjectiveError> {
        self.matrix().inverse().map(|m| Self(m.rows()))
    }

    /// The pole of a line: the point whose polar it is.
    pub fn pole(self, line: HLine) -> Result<HPoint, ProjectiveError> {
        canonical(self.matrix().inverse()?.mul_vec(line.0), false).map(HPoint)
    }

    /// `[A, B, C, D, E, F]` of `A x² + B xy + C y² + D x + E y + F = 0` in the affine chart `z = 1`.
    pub fn chart_coefficients(self) -> [f64; 6] {
        let m = self.0;
        [
            m[0][0],
            2.0 * m[0][1],
            m[1][1],
            2.0 * m[0][2],
            2.0 * m[1][2],
            m[2][2],
        ]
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
    pub(crate) fn from_standard_frame(points: [HPoint; 4]) -> Result<Self, ProjectiveError> {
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
    fn the_conic_through_five_points_is_the_one_they_lie_on() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let circle = HConic::through([
            affine(1.0, 0.0),
            affine(0.0, 1.0),
            affine(-1.0, 0.0),
            affine(0.0, -1.0),
            affine(s, s),
        ])
        .unwrap();
        let [a, b, c, d, e, f] = circle.chart_coefficients();
        // x² + y² - 1 up to a scale.
        let k = a;
        assert!((c / k - 1.0).abs() < 1e-9 && (f / k + 1.0).abs() < 1e-9);
        assert!(b.abs() < 1e-9 && d.abs() < 1e-9 && e.abs() < 1e-9);
        // Collinear triples make it degenerate.
        assert!(HConic::through([
            affine(0.0, 0.0),
            affine(1.0, 0.0),
            affine(2.0, 0.0),
            affine(0.0, 1.0),
            affine(1.0, 1.0)
        ])
        .is_err());
    }

    #[test]
    fn the_conic_touching_five_lines_has_each_of_them_as_a_tangent() {
        // Tangents of x²/4 + y² = 1, and of the parabola y = x² with the line at infinity as one of them.
        let ellipse = |t: f64| HLine::new(t.cos() / 2.0, t.sin(), -1.0).unwrap();
        let parabola = |t: f64| HLine::new(2.0 * t, -1.0, -t * t).unwrap();
        let families: [[HLine; 5]; 2] = [
            [0.2, 1.1, 2.4, 3.6, 5.0].map(ellipse),
            [
                HLine::at_infinity(),
                parabola(-1.0),
                parabola(0.0),
                parabola(0.5),
                parabola(2.0),
            ],
        ];
        for lines in families {
            let conic = HConic::touching(lines).unwrap();
            for line in lines {
                let touch = conic.pole(line).unwrap();
                assert!(conic.form(touch, touch).abs() < 1e-9);
                assert!(touch.lies_on(line));
            }
        }
        let conic = HConic::touching(families[0]).unwrap();
        for (x, y) in [(2.0, 0.0), (0.0, 1.0), (-2.0, 0.0), (0.0, -1.0)] {
            assert!(conic.form(affine(x, y), affine(x, y)).abs() < 1e-9);
        }
        // Three of the lines through one point leave no conic.
        let mut pencil = families[0];
        pencil[1] = HLine::new(1.0, 0.0, 0.0).unwrap();
        pencil[2] = HLine::new(0.0, 1.0, 0.0).unwrap();
        pencil[3] = HLine::new(1.0, 1.0, 0.0).unwrap();
        assert!(HConic::touching(pencil).is_err());
    }

    #[test]
    fn a_conic_lies_on_the_sphere_as_a_closed_curve_for_every_kind() {
        // Ellipse, parabola and hyperbola alike: every sphere point of the curve satisfies pᵀ M p = 0.
        let sets: [[HPoint; 5]; 3] = [
            [
                affine(2.0, 0.0),
                affine(0.0, 1.0),
                affine(-2.0, 0.0),
                affine(0.0, -1.0),
                affine(1.0, 0.5_f64.sqrt() * 0.75_f64.sqrt() * 2.0_f64.sqrt()),
            ],
            [
                affine(0.0, 0.0),
                affine(1.0, 1.0),
                affine(-1.0, 1.0),
                affine(2.0, 4.0),
                HPoint::at_infinity(0.0, 1.0).unwrap(),
            ],
            [
                affine(1.0, 1.0),
                affine(2.0, 0.5),
                affine(0.5, 2.0),
                HPoint::at_infinity(1.0, 0.0).unwrap(),
                HPoint::at_infinity(0.0, 1.0).unwrap(),
            ],
        ];
        for points in sets {
            let conic = HConic::through(points).unwrap();
            let curve = conic.on_sphere(90).unwrap();
            for p in &curve {
                let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                assert!((length - 1.0).abs() < 1e-9);
                let at = HPoint::new(p[0], p[1], p[2]).unwrap();
                assert!(conic.form(at, at).abs() < 1e-9, "{}", conic.form(at, at));
            }
        }
    }

    #[test]
    fn a_conic_may_pass_through_points_at_infinity() {
        // xy = 1 meets the line at infinity at (1:0:0) and (0:1:0).
        let hyperbola = HConic::through([
            affine(1.0, 1.0),
            affine(2.0, 0.5),
            affine(0.5, 2.0),
            HPoint::at_infinity(1.0, 0.0).unwrap(),
            HPoint::at_infinity(0.0, 1.0).unwrap(),
        ])
        .unwrap();
        let [a, b, c, d, e, f] = hyperbola.chart_coefficients();
        assert!((b / f + 1.0).abs() < 1e-9, "{b} {f}");
        assert!(a.abs() < 1e-9 && c.abs() < 1e-9 && d.abs() < 1e-9 && e.abs() < 1e-9);
    }

    #[test]
    fn polar_and_pole_are_inverse_and_the_polar_of_a_conic_point_is_its_tangent() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let circle = HConic::through([
            affine(1.0, 0.0),
            affine(0.0, 1.0),
            affine(-1.0, 0.0),
            affine(0.0, -1.0),
            affine(s, s),
        ])
        .unwrap();
        let outside = affine(2.0, 0.0);
        let polar = circle.polar(outside).unwrap();
        assert!(polar.same_as(HLine::new(2.0, 0.0, -1.0).unwrap()));
        assert!(circle.pole(polar).unwrap().same_as(outside));
        // On the conic the polar passes through the point itself (the tangent).
        let on = affine(s, s);
        assert!(on.lies_on(circle.polar(on).unwrap()));
        // La Hire: if c lies on the polar of d, then d lies on the polar of c (x = 2 and x = 0.5 are conjugate).
        let (c, d) = (affine(2.0, 0.0), affine(0.5, 0.0));
        assert!(c.lies_on(circle.polar(d).unwrap()));
        assert!(d.lies_on(circle.polar(c).unwrap()));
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
