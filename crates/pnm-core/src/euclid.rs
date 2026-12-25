//! Constructions of the Euclidean plane that need their own formulas: inversion in a circle, the
//! classical centres of a triangle, and pole and polar with respect to a circle or a conic.

use serde::{Deserialize, Serialize};

use crate::{Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// Which centre of a triangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CentreKind {
    /// Where the medians meet.
    Centroid,
    /// Centre of the circle through the corners.
    Circumcentre,
    /// Centre of the circle touching the sides.
    Incentre,
    /// Where the altitudes meet.
    Orthocentre,
}

impl CentreKind {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "centroid" => Self::Centroid,
            "circumcentre" => Self::Circumcentre,
            "incentre" => Self::Incentre,
            "orthocentre" => Self::Orthocentre,
            _ => return None,
        })
    }
}

impl Construction {
    /// Every angle as `(id, vertex, first arm, anticlockwise sweep)`, in radians.
    pub(crate) fn flat_angles(&self) -> Vec<(ObjectId, Vec2, f64, f64)> {
        if !(self.objects.iter()).any(|o| {
            matches!(
                o.kind,
                ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. }
            )
        }) {
            return Vec::new();
        }
        let positions = self.positions();
        let straights = self.straight_geometries();
        let heading = |d: Vec2| d.y.atan2(d.x);
        self.objects
            .iter()
            .filter_map(|object| {
                let (vertex, from, to) = match &object.kind {
                    ObjectKind::Angle { a, vertex, b, .. } => {
                        let v = *positions.get(vertex)?;
                        (v, *positions.get(a)? - v, *positions.get(b)? - v)
                    }
                    ObjectKind::LineAngle { first, second } => {
                        let (f, g) = (straights.get(first)?, straights.get(second)?);
                        let det = f.direction.x * g.direction.y - f.direction.y * g.direction.x;
                        // Parallel lines have no vertex to draw at.
                        let t = ((g.origin.x - f.origin.x) * g.direction.y
                            - (g.origin.y - f.origin.y) * g.direction.x)
                            / det;
                        if !t.is_finite() {
                            return None;
                        }
                        (f.origin + f.direction * t, f.direction, g.direction)
                    }
                    _ => return None,
                };
                let (first, sweep) = object.kind.arc(heading(from), heading(to));
                Some((object.id, vertex, first, sweep))
            })
            .collect()
    }
}

/// The image of `p` under inversion in the circle: on the ray from the centre through `p`, at the
/// distance whose product with `p`'s is the radius squared. The centre itself has no image.
pub(crate) fn invert(p: Vec2, center: Vec2, radius: f64) -> Option<Vec2> {
    let d = p - center;
    let length = d.length();
    if length <= radius * PARAMETER_TOLERANCE {
        return None;
    }
    let image = center + d * (radius / length * (radius / length));
    image.is_finite().then_some(image)
}

/// A centre of the triangle `abc`; `None` when the corners are in line.
pub(crate) fn centre(kind: CentreKind, a: Vec2, b: Vec2, c: Vec2) -> Option<Vec2> {
    let (ab, ac) = (b - a, c - a);
    let doubled_area = ab.x * ac.y - ab.y * ac.x;
    if doubled_area.abs() <= RELATIVE_TOLERANCE * ab.length() * ac.length() {
        return None;
    }
    let centroid = (a + b + c) * (1.0 / 3.0);
    let circumcentre = || {
        // Relative to `a`, so large coordinates do not cancel.
        let (b2, c2) = (ab.x * ab.x + ab.y * ab.y, ac.x * ac.x + ac.y * ac.y);
        a + Vec2::new(ac.y * b2 - ab.y * c2, ab.x * c2 - ac.x * b2) * (0.5 / doubled_area)
    };
    let centre = match kind {
        CentreKind::Centroid => centroid,
        CentreKind::Circumcentre => circumcentre(),
        // Euler line: H = 3G − 2O.
        CentreKind::Orthocentre => centroid * 3.0 - circumcentre() * 2.0,
        CentreKind::Incentre => {
            let (la, lb, lc) = (b.distance(c), c.distance(a), a.distance(b));
            (a * la + b * lb + c * lc) * (1.0 / (la + lb + lc))
        }
    };
    centre.is_finite().then_some(centre)
}

/// A circle or conic as the symmetric matrix `M` of its equation `xᵀ M x = 0` in homogeneous
/// coordinates.
pub(crate) type Quadric = [[f64; 3]; 3];

/// The circle's matrix, taken about `origin` (the caller passes points relative to it).
pub(crate) fn circle_quadric(radius: f64) -> Quadric {
    [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -radius * radius],
    ]
}

fn times(m: &Quadric, v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

/// The polar line of `p` as a point on it and its direction; `None` when the polar is the line at
/// infinity (`p` is the centre).
pub(crate) fn polar(m: &Quadric, p: Vec2) -> Option<(Vec2, Vec2)> {
    let [a, b, c] = times(m, [p.x, p.y, 1.0]);
    let norm = a.hypot(b);
    let scale = m.iter().flatten().fold(0.0f64, |s, v| s.max(v.abs()));
    if norm <= RELATIVE_TOLERANCE * scale * (1.0 + p.length()) {
        return None;
    }
    let (a, b, c) = (a / norm, b / norm, c / norm);
    let origin = Vec2::new(-a * c, -b * c);
    origin.is_finite().then_some((origin, Vec2::new(-b, a)))
}

/// The pole of the line through `origin` along `direction`; `None` when it is at infinity (the line
/// runs through the centre).
pub(crate) fn pole(m: &Quadric, origin: Vec2, direction: Vec2) -> Option<Vec2> {
    let line = [
        -direction.y,
        direction.x,
        direction.y * origin.x - direction.x * origin.y,
    ];
    // The adjugate of a symmetric matrix solves M x = line up to scale.
    let cofactor = |i: usize, j: usize| {
        let (r0, r1) = ((i + 1) % 3, (i + 2) % 3);
        let (c0, c1) = ((j + 1) % 3, (j + 2) % 3);
        m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
    };
    let x = [0, 1, 2]
        .map(|i| cofactor(0, i) * line[0] + cofactor(1, i) * line[1] + cofactor(2, i) * line[2]);
    let size = x.iter().fold(0.0f64, |s, v| s.max(v.abs()));
    if x[2].abs() <= RELATIVE_TOLERANCE * size || size == 0.0 {
        return None;
    }
    let pole = Vec2::new(x[0] / x[2], x[1] / x[2]);
    pole.is_finite().then_some(pole)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Construction;

    fn triangle() -> (Construction, [crate::ObjectId; 3]) {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(6.0, 0.0)).unwrap();
        let d = c.add_point(Vec2::new(0.0, 8.0)).unwrap();
        (c, [a, b, d])
    }

    fn near(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-9
    }

    #[test]
    fn centres_of_a_right_triangle_follow_a_dragged_corner() {
        let (mut c, [a, b, d]) = triangle();
        let at = |c: &mut Construction, kind| c.add_triangle_centre(a, b, d, kind).unwrap();
        let g = at(&mut c, CentreKind::Centroid);
        let o = at(&mut c, CentreKind::Circumcentre);
        let i = at(&mut c, CentreKind::Incentre);
        let h = at(&mut c, CentreKind::Orthocentre);
        let p = c.positions();
        assert!(near(p[&g], Vec2::new(2.0, 8.0 / 3.0)));
        assert!(near(p[&o], Vec2::new(3.0, 4.0)));
        assert!(near(p[&i], Vec2::new(2.0, 2.0)));
        assert!(near(p[&h], Vec2::new(0.0, 0.0)));
        // A flat triangle has no centres.
        c.move_point(d, Vec2::new(3.0, 0.0)).unwrap();
        assert!(!c.positions().contains_key(&o));
    }

    #[test]
    fn inversion_multiplies_distances_to_the_radius_squared() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        let r = c.add_point(Vec2::new(3.0, 1.0)).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        let p = c.add_point(Vec2::new(5.0, 4.0)).unwrap();
        let image = c.add_inversion(p, circle).unwrap();
        let q = c.positions()[&image];
        assert!((q.distance(Vec2::new(1.0, 1.0)) * 5.0 - 4.0).abs() < 1e-12);
        let back = c.add_inversion(image, circle).unwrap();
        assert!(near(c.positions()[&back], Vec2::new(5.0, 4.0)));
        // The centre goes to infinity.
        c.move_point(p, Vec2::new(1.0, 1.0)).unwrap();
        assert!(!c.positions().contains_key(&image));
        let json = c.to_json().unwrap();
        assert_eq!(Construction::from_json(&json).unwrap().objects, c.objects);
    }

    #[test]
    fn pole_and_polar_are_inverse_for_circles_and_conics() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let r = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let circle = c.add_circle(o, r).unwrap();
        let p = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let line = c.add_conic_polar(p, circle).unwrap();
        // The polar of (4, 0) for the circle of radius 2 is x = 1.
        let g = c.straight_geometries()[&line];
        assert!((g.origin.x - 1.0).abs() < 1e-12 && g.direction.x.abs() < 1e-12);
        let back = c.add_conic_pole(line, circle).unwrap();
        assert!(near(c.positions()[&back], Vec2::new(4.0, 0.0)));

        let f1 = c.add_point(Vec2::new(-3.0, 1.0)).unwrap();
        let f2 = c.add_point(Vec2::new(3.0, 1.0)).unwrap();
        let top = c.add_point(Vec2::new(0.0, 5.0)).unwrap();
        for conic in [
            c.add_ellipse(f1, f2, top).unwrap(),
            c.add_hyperbola(f1, f2, r).unwrap(),
        ] {
            let polar = c.add_conic_polar(p, conic).unwrap();
            let pole = c.add_conic_pole(polar, conic).unwrap();
            assert!(near(c.positions()[&pole], Vec2::new(4.0, 0.0)), "{conic}");
        }
    }
}
