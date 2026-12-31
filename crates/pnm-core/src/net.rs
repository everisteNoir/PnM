//! A solid with flat faces, and the net it opens to: cut open along some of its edges, its faces turn stiffly about the
//! others until all of them lie in the plane of the first.
//!
//! * [`hull`] finds the faces of the convex solid that some points span;
//! * [`Net`] tells which edges the faces hang on. The faces are laid out round the first one, each on the neighbour that is
//!   nearest to it. Where two of them would lie on each other, the solid is cut along its steepest edges instead, as seen
//!   from one direction after another (Schlickenrieder's nets of convex solids), and the net with the fewest faces on each
//!   other is taken.

use crate::geometry::PolyhedronKind;
use crate::space::Vec3;
use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};

/// The most points a solid is spanned by.
pub const MAX_HULL: usize = 32;
/// Directions the steepest edges are looked for from.
const DIRECTIONS: usize = 24;

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// `v` turned by `angle` about the unit vector `axis`.
pub(crate) fn turned(v: Vec3, axis: Vec3, angle: f64) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    v.scale(cos)
        .add(axis.cross(v).scale(sin))
        .add(axis.scale(axis.dot(v) * (1.0 - cos)))
}

/// Twice the area of a flat ring, along its normal; the ring goes round it anticlockwise.
fn area(ring: &[Vec3]) -> Vec3 {
    (1..ring.len().saturating_sub(1)).fold(Vec3::new(0.0, 0.0, 0.0), |sum, i| {
        sum.add(ring[i].sub(ring[0]).cross(ring[i + 1].sub(ring[0])))
    })
}

fn size(points: impl Iterator<Item = Vec3> + Clone) -> f64 {
    let first = points.clone().next();
    first.map_or(0.0, |first| {
        points.map(|p| p.sub(first).length()).fold(0.0, f64::max)
    })
}

/// The corners of the outline of points in one plane, anticlockwise.
fn outline(mut places: Vec<(usize, Vec2)>, flat: f64) -> Vec<usize> {
    places.sort_by(|(_, a), (_, b)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut half = |out: &mut Vec<(usize, Vec2)>| {
        let from = out.len();
        for place in &places {
            while out.len() >= from + 2 {
                let (a, b) = (out[out.len() - 2].1, out[out.len() - 1].1);
                let along = place.1 - a;
                if cross(b - a, along) > flat * along.length() {
                    break;
                }
                out.pop();
            }
            if out.len() == from || out[out.len() - 1].1.distance(place.1) > flat {
                out.push(*place);
            }
        }
        out.pop();
        places.reverse();
    };
    let mut out = Vec::new();
    half(&mut out);
    half(&mut out);
    out.into_iter().map(|(i, _)| i).collect()
}

/// The faces of the convex solid spanned by `points`, by the numbers of their corners, anticlockwise as seen from outside;
/// `None` when all of the points lie in one plane.
pub(crate) fn hull(points: &[Vec3]) -> Option<Vec<Vec<usize>>> {
    let flat = PARAMETER_TOLERANCE * size(points.iter().copied());
    let n = points.len();
    let mut planes: Vec<Vec<usize>> = Vec::new();
    let mut faces = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                if (planes.iter()).any(|on| [i, j, k].iter().all(|p| on.binary_search(p).is_ok())) {
                    continue;
                }
                let (along, other) = (points[j].sub(points[i]), points[k].sub(points[i]));
                let across = along.cross(other);
                if across.length() <= flat * along.length().max(other.length()) {
                    continue;
                }
                let Some(normal) = across.normalized() else {
                    continue;
                };
                let height = |p: &Vec3| p.sub(points[i]).dot(normal);
                let (above, below) = points.iter().fold((false, false), |(up, down), p| {
                    (up || height(p) > flat, down || height(p) < -flat)
                });
                if above && below {
                    continue;
                }
                if !above && !below {
                    return None;
                }
                let outside = if above { normal.scale(-1.0) } else { normal };
                let x = along.normalized()?;
                let y = outside.cross(x);
                let on: Vec<usize> = (0..n)
                    .filter(|p| height(&points[*p]).abs() <= flat)
                    .collect();
                let places = on.iter().map(|p| {
                    let at = points[*p].sub(points[i]);
                    (*p, Vec2::new(at.dot(x), at.dot(y)))
                });
                faces.push(outline(places.collect(), flat));
                planes.push(on);
            }
        }
    }
    (faces.len() >= 4).then_some(faces)
}

/// The edge a face hangs on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hinge {
    pub parent: usize,
    /// The edge, as a side of the one and of the other.
    pub side: usize,
    pub own: usize,
}

/// A side of a face: what lies over it, and how far that is turned out of the plane of the face.
#[derive(Debug, Clone, Copy)]
struct Over {
    face: usize,
    side: usize,
    turn: f64,
}

/// A solid cut open.
#[derive(Debug, Clone)]
pub(crate) struct Net {
    /// The faces as they are on the closed solid, all of them anticlockwise as seen from the same side of its surface.
    faces: Vec<Vec<Vec3>>,
    over: Vec<Vec<Over>>,
    /// None for the first face, which stays where it is.
    hinges: Vec<Option<Hinge>>,
}

impl Net {
    /// `None` when the faces do not close up to a surface.
    pub fn of(faces: &[Vec<Vec3>]) -> Option<Self> {
        let mut faces = faces.to_vec();
        let same = RELATIVE_TOLERANCE * size(faces.iter().flatten().copied());
        let count = faces.len();
        let mut over: Vec<Vec<Over>> = vec![Vec::new(); count];
        let mut met = vec![false; count];
        *met.first_mut()? = true;
        let mut open = vec![0];
        while let Some(face) = open.pop() {
            let n = faces[face].len();
            for i in 0..n {
                let (a, b) = (faces[face][i], faces[face][(i + 1) % n]);
                let near = |p: Vec3, q: Vec3| p.sub(q).length() <= same;
                let (other, side, turned) = (0..count).filter(|o| *o != face).find_map(|o| {
                    let (ring, m) = (&faces[o], faces[o].len());
                    (0..m).find_map(|j| {
                        let (c, d) = (ring[j], ring[(j + 1) % m]);
                        if near(c, b) && near(d, a) {
                            Some((o, j, false))
                        } else {
                            (near(c, a) && near(d, b)).then_some((o, j, true))
                        }
                    })
                })?;
                let m = faces[other].len();
                let side = if turned {
                    if met[other] {
                        return None;
                    }
                    faces[other].reverse();
                    (2 * m - 2 - side) % m
                } else {
                    side
                };
                if !met[other] {
                    met[other] = true;
                    open.push(other);
                }
                let axis = b.sub(a).normalized()?;
                let (here, there) = (area(&faces[face]), area(&faces[other]));
                over[face].push(Over {
                    face: other,
                    side,
                    turn: axis.dot(here.cross(there)).atan2(here.dot(there)),
                });
            }
        }
        if met.contains(&false) {
            return None;
        }
        let mut net = Self {
            hinges: vec![None; count],
            faces,
            over,
        };
        let mut best = (usize::MAX, net.hinges.clone());
        for from in 0..=DIRECTIONS {
            let Some(hinges) = net.hung(from) else {
                continue;
            };
            net.hinges = hinges;
            let covered = net.covered();
            if covered < best.0 {
                best = (covered, net.hinges.clone());
            }
            if covered == 0 {
                break;
            }
        }
        net.hinges = best.1;
        Some(net)
    }

    /// The faces hung on each other from the first one on: over any edge, or, looked at from the direction `from` > 0, over
    /// any that is not the steepest at a corner.
    fn hung(&self, from: usize) -> Option<Vec<Option<Hinge>>> {
        let cut = if from == 0 {
            Vec::new()
        } else {
            // Directions spread evenly over the sphere.
            let z = 1.0 - (2 * from - 1) as f64 / DIRECTIONS as f64;
            let round = from as f64 * std::f64::consts::PI * (3.0 - 5f64.sqrt());
            let out = (1.0 - z * z).sqrt();
            self.steepest(Vec3::new(out * round.cos(), out * round.sin(), z))
        };
        let mut hinges = vec![None; self.faces.len()];
        let mut queue = vec![0];
        let mut next = 0;
        while let Some(face) = queue.get(next).copied() {
            next += 1;
            for (side, over) in self.over[face].iter().enumerate() {
                if over.face == 0 || hinges[over.face].is_some() || cut.contains(&(face, side)) {
                    continue;
                }
                hinges[over.face] = Some(Hinge {
                    parent: face,
                    side,
                    own: over.side,
                });
                queue.push(over.face);
            }
        }
        (queue.len() == self.faces.len()).then_some(hinges)
    }

    /// The steepest edge up from every corner but the highest, as sides of both of its faces.
    fn steepest(&self, up: Vec3) -> Vec<(usize, usize)> {
        let same = RELATIVE_TOLERANCE * size(self.faces.iter().flatten().copied());
        let mut best: Vec<(Vec3, f64, (usize, usize))> = Vec::new();
        for (f, ring) in self.faces.iter().enumerate() {
            for (i, from) in ring.iter().enumerate() {
                // Every edge begins at each of its ends in one of its two faces.
                let way = ring[(i + 1) % ring.len()].sub(*from);
                let steep = way.dot(up) / way.length();
                match best
                    .iter_mut()
                    .find(|(at, ..)| at.sub(*from).length() <= same)
                {
                    Some(found) if found.1 >= steep => {}
                    Some(found) => (found.1, found.2) = (steep, (f, i)),
                    None => best.push((*from, steep, (f, i))),
                }
            }
        }
        best.into_iter()
            .filter(|(_, steep, _)| *steep > 0.0)
            .flat_map(|(_, _, (f, i))| [(f, i), (self.over[f][i].face, self.over[f][i].side)])
            .collect()
    }

    /// How far the face over side `side` of a face is turned out of the plane of that face.
    pub fn turn(&self, face: usize, side: usize) -> f64 {
        self.over[face][side].turn
    }

    /// The faces after `share` of the way from the closed solid, 0, to the net, 1.
    pub fn at(&self, share: f64) -> Vec<Vec<Vec3>> {
        let lay = |face: usize, p: &Vec3| {
            let (mut p, mut face) = (*p, face);
            // Every hinge turns all that hangs on it, the farthest first.
            while let Some(hinge) = self.hinges[face] {
                let ring = &self.faces[hinge.parent];
                let a = ring[hinge.side];
                let along = ring[(hinge.side + 1) % ring.len()].sub(a);
                if let Some(axis) = along.normalized() {
                    let turn = -self.turn(hinge.parent, hinge.side) * share;
                    p = a.add(turned(p.sub(a), axis, turn));
                }
                face = hinge.parent;
            }
            p
        };
        (self.faces.iter().enumerate())
            .map(|(f, ring)| ring.iter().map(|p| lay(f, p)).collect())
            .collect()
    }

    /// The edges to draw of faces that [`Self::at`] has given, those they hang on once.
    pub fn edges(&self, faces: &[Vec<Vec3>]) -> Vec<Vec<Vec3>> {
        let mut out = Vec::new();
        for (ring, hinge) in faces.iter().zip(&self.hinges) {
            for i in (0..ring.len()).filter(|i| hinge.is_none_or(|h| h.own != *i)) {
                out.push(vec![ring[i], ring[(i + 1) % ring.len()]]);
            }
        }
        out
    }

    /// The faces of the net in its plane: the first with its middle at the origin and its first side level, as seen from
    /// where they are anticlockwise.
    pub fn flat(&self) -> Vec<Vec<Vec2>> {
        let faces = self.at(1.0);
        let first = &faces[0];
        let zero = Vec3::new(0.0, 0.0, 0.0);
        let x = first[1].sub(first[0]).normalized().unwrap_or(zero);
        let y = (area(first).normalized()).map_or(zero, |up| up.cross(x));
        let middle = (first.iter())
            .fold(zero, |sum, p| sum.add(*p))
            .scale(1.0 / first.len() as f64);
        let lay = |p: &Vec3| Vec2::new(p.sub(middle).dot(x), p.sub(middle).dot(y));
        (faces.iter())
            .map(|ring| ring.iter().map(lay).collect())
            .collect()
    }

    /// How many pairs of faces lie on each other in the net.
    fn covered(&self) -> usize {
        let flat = self.flat();
        let slack = PARAMETER_TOLERANCE * size(self.faces.iter().flatten().copied());
        (0..flat.len())
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .filter(|(i, j)| meet(&flat[*i], &flat[*j], slack))
            .count()
    }
}

/// Whether two polygons have more in common than a border `slack` wide.
fn meet(a: &[Vec2], b: &[Vec2], slack: f64) -> bool {
    let sides = |ring: &[Vec2]| -> Vec<(Vec2, Vec2)> {
        (0..ring.len())
            .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
            .collect()
    };
    // How far left of the line through a side a place is.
    let left = |(p, q): (Vec2, Vec2), at: Vec2| cross(q - p, at - p) / p.distance(q);
    let (of_a, of_b) = (sides(a), sides(b));
    let crossed = |s: (Vec2, Vec2), t: (Vec2, Vec2)| {
        let apart = |s: (Vec2, Vec2), t: (Vec2, Vec2)| {
            let (one, other) = (left(s, t.0), left(s, t.1));
            one.min(other) < -slack && one.max(other) > slack
        };
        apart(s, t) && apart(t, s)
    };
    if of_a.iter().any(|s| of_b.iter().any(|t| crossed(*s, *t))) {
        return true;
    }
    let inside = |p: Vec2, sides: &[(Vec2, Vec2)]| {
        let near = |(a, b): &(Vec2, Vec2)| {
            let along = *b - *a;
            let share = ((p - *a).x * along.x + (p - *a).y * along.y) / along.length().powi(2);
            p.distance(*a + along * share.clamp(0.0, 1.0)) <= slack
        };
        let over = |(a, b): &&(Vec2, Vec2)| {
            (a.y > p.y) != (b.y > p.y) && (left((*a, *b), p) > 0.0) == (b.y > a.y)
        };
        !sides.iter().any(near) && sides.iter().filter(over).count() % 2 == 1
    };
    let middle = |ring: &[Vec2]| {
        let sum = ring.iter().fold(Vec2::ZERO, |sum, p| sum + *p);
        sum * (1.0 / ring.len() as f64)
    };
    let within = |ring: &[Vec2], sides: &[(Vec2, Vec2)]| {
        ring.iter().any(|p| inside(*p, sides)) || inside(middle(ring), sides)
    };
    within(a, &of_b) || within(b, &of_a)
}

/// The corners of a solid all of whose edges are 1 long.
pub(crate) fn corners(kind: PolyhedronKind) -> Vec<Vec3> {
    let golden = (1.0 + 5f64.sqrt()) / 2.0;
    // Every place with these distances from the three planes, in the orders wanted.
    let spread = |lists: &[[f64; 3]], scale: f64| -> Vec<Vec3> {
        let mut out: Vec<Vec3> = Vec::new();
        for [x, y, z] in lists {
            for signs in 0..8u8 {
                let sign = |bit: u8, v: f64| if signs >> bit & 1 == 1 { -v } else { v };
                let p = Vec3::new(sign(0, *x), sign(1, *y), sign(2, *z)).scale(scale);
                if out.iter().all(|q| q.sub(p).length() > PARAMETER_TOLERANCE) {
                    out.push(p);
                }
            }
        }
        out
    };
    let around = |[x, y, z]: [f64; 3]| [[x, y, z], [z, x, y], [y, z, x]];
    match kind {
        PolyhedronKind::Box => spread(&[[0.5; 3]], 1.0),
        PolyhedronKind::Tetrahedron => [
            [1.0, 1.0, 1.0],
            [1.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
        ]
        .map(|[x, y, z]| Vec3::new(x, y, z).scale(8f64.sqrt().recip()))
        .to_vec(),
        PolyhedronKind::Octahedron => spread(&around([1.0, 0.0, 0.0]), 0.5f64.sqrt()),
        PolyhedronKind::Dodecahedron => {
            let [a, b, c] = around([0.0, 1.0 / golden, golden]);
            spread(&[[1.0; 3], a, b, c], golden / 2.0)
        }
        PolyhedronKind::Icosahedron => spread(&around([0.0, 1.0, golden]), 0.5),
        PolyhedronKind::Cuboctahedron => spread(&around([1.0, 1.0, 0.0]), 0.5f64.sqrt()),
        PolyhedronKind::TruncatedOctahedron => {
            let ([a, b, c], [d, e, f]) = (around([0.0, 1.0, 2.0]), around([0.0, 2.0, 1.0]));
            spread(&[a, b, c, d, e, f], 0.5f64.sqrt())
        }
        // A square and four triangles on it.
        PolyhedronKind::Pyramid => {
            let mut out = spread(&[[0.5, 0.5, 0.0]], 1.0);
            out.push(Vec3::new(0.0, 0.0, 0.5f64.sqrt()));
            out
        }
        // Two triangles with squares between them.
        PolyhedronKind::Prism => [0.0, 1.0]
            .into_iter()
            .flat_map(|z| {
                (0..3).map(move |k| {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 3.0).sin_cos();
                    let out = 3f64.sqrt().recip();
                    Vec3::new(out * cos, out * sin, z)
                })
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [(PolyhedronKind, usize, usize); 9] = [
        (PolyhedronKind::Box, 8, 6),
        (PolyhedronKind::Tetrahedron, 4, 4),
        (PolyhedronKind::Octahedron, 6, 8),
        (PolyhedronKind::Dodecahedron, 20, 12),
        (PolyhedronKind::Icosahedron, 12, 20),
        (PolyhedronKind::Cuboctahedron, 12, 14),
        (PolyhedronKind::TruncatedOctahedron, 24, 14),
        (PolyhedronKind::Pyramid, 5, 5),
        (PolyhedronKind::Prism, 6, 5),
    ];

    fn faces(points: &[Vec3]) -> Vec<Vec<Vec3>> {
        let hull = hull(points).unwrap();
        (hull.iter())
            .map(|ring| ring.iter().map(|i| points[*i]).collect())
            .collect()
    }

    #[test]
    fn solids_with_equal_edges_have_the_faces_they_are_known_for() {
        for (shape, corners_there, faces_there) in ALL {
            let points = corners(shape);
            let faces = faces(&points);
            assert_eq!(
                (points.len(), faces.len()),
                (corners_there, faces_there),
                "{shape:?}"
            );
            // Euler: every edge is a side of two faces.
            let sides: usize = faces.iter().map(Vec::len).sum();
            assert_eq!(corners_there + faces_there, sides / 2 + 2, "{shape:?}");
            for ring in &faces {
                for i in 0..ring.len() {
                    let edge = ring[i].sub(ring[(i + 1) % ring.len()]).length();
                    assert!((edge - 1.0).abs() < 1e-12, "{shape:?}: {edge}");
                }
                // Anticlockwise from outside, and the middle of all of these solids is inside of every face.
                let middle = points
                    .iter()
                    .fold(Vec3::new(0.0, 0.0, 0.0), |s, p| s.add(*p));
                let middle = middle.scale(1.0 / points.len() as f64);
                assert!(area(ring).dot(ring[0].sub(middle)) > 0.0, "{shape:?}");
            }
        }
    }

    #[test]
    fn a_net_is_flat_has_no_face_on_another_and_closes_to_the_solid() {
        for (shape, ..) in ALL {
            let faces = faces(&corners(shape));
            let net = Net::of(&faces).unwrap();
            assert_eq!(net.covered(), 0, "{shape:?}");
            let same = |a: &[Vec<Vec3>], b: &[Vec<Vec3>]| {
                (a.iter().flatten().zip(b.iter().flatten()))
                    .all(|(p, q)| p.sub(*q).length() < 1e-12)
            };
            assert!(same(&net.at(0.0), &faces), "{shape:?}");
            let up = area(&faces[0]).normalized().unwrap();
            for share in [0.3, 1.0] {
                for (ring, was) in net.at(share).iter().zip(&faces) {
                    for i in 0..ring.len() {
                        for j in 0..i {
                            let (now, then) = (ring[i].sub(ring[j]), was[i].sub(was[j]));
                            assert!((now.length() - then.length()).abs() < 1e-12, "{shape:?}");
                        }
                        let height = ring[i].sub(faces[0][0]).dot(up);
                        assert!(share < 1.0 || height.abs() < 1e-12, "{shape:?}: {height}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_hull_leaves_out_what_is_inside_and_needs_more_than_a_plane() {
        let mut points = corners(PolyhedronKind::Octahedron);
        points.push(Vec3::new(0.1, 0.0, 0.0));
        // On an edge, in a face, and a corner once more.
        points.push(points[0].add(points[2]).scale(0.5));
        points.push(points[0].add(points[2]).add(points[4]).scale(1.0 / 3.0));
        points.push(points[0]);
        let faces = faces(&points);
        assert_eq!(faces.len(), 8);
        assert!(faces.iter().all(|ring| ring.len() == 3));
        assert_eq!(Net::of(&faces).unwrap().covered(), 0);
        let flat: Vec<Vec3> = (0..6)
            .map(|i| Vec3::new(f64::from(i), f64::from(i * i), 1.0))
            .collect();
        assert_eq!(hull(&flat), None);
        assert_eq!(hull(&flat[..2]), None);
    }

    #[test]
    fn any_solid_that_points_span_unfolds_without_a_face_on_another() {
        // Points spread over a ball without any order.
        let mut seed = 7u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as f64 / (1u64 << 31) as f64 * 2.0 - 1.0
        };
        for round in 0..200 {
            let count = 4 + round % (MAX_HULL - 3);
            let points: Vec<Vec3> = (0..count)
                .map(|_| Vec3::new(next(), next(), 0.4 * next()))
                .collect();
            let faces = faces(&points);
            let net = Net::of(&faces).unwrap();
            assert_eq!(net.covered(), 0, "{round}: {points:?}");
        }
    }

    #[test]
    fn faces_that_do_not_close_have_no_net() {
        let mut faces = faces(&corners(PolyhedronKind::Octahedron));
        faces.pop();
        assert!(Net::of(&faces).is_none());
        assert!(Net::of(&[]).is_none());
    }
}
