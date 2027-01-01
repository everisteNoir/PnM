//! The region of places that are nearest to each of some points, and which of the points are neighbours: the diagrams of
//! Voronoi and Delaunay.
//!
//! In every geometry whose lines are the quickest ways, the whole way from a point to a place that is nearest to it is
//! nearest to it as well. So the region of a point is what is seen from it: straight on in each direction until another
//! point is as near. That needs no more than distances, so one way of finding them does for all geometries.

use crate::geometry::GeometryFamily;
use crate::kappa::Kappa;
use crate::nconstruct::Metric;
use crate::style::Style;
use crate::view::ViewMap;
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2, RELATIVE_TOLERANCE};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// The most points one diagram is of.
pub(crate) const MOST_SITES: usize = 64;
/// Regions without an end are drawn this far out in a flat plane.
const REACH: f64 = 1.0e4;
/// So far out in a hyperbolic plane, in its own length, a place is at the rim.
const RIM: f64 = 24.0;
/// How many directions a point looks in, where its neighbours can be told beforehand and where they cannot.
const DIRECTIONS: [usize; 2] = [24, 180];
/// Two drawn places are joined by a straight line when that is no farther off than this part of its length.
const FLAT: f64 = 1.0e-3;
/// How often a stretch is halved at most to be drawn.
const HALVINGS: u8 = 6;

/// The regions of some points, or the lines between neighbours, where they are drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Regions {
    /// Each point, where it is, and the outline of its region; empty for neighbours.
    pub cells: Vec<(ObjectId, Vec2, Vec<Vec2>)>,
    /// What lies between two regions, or the line from one neighbour to the other.
    pub runs: Vec<Vec<Vec2>>,
}

/// How far is measured.
enum Ruler {
    /// A plane of constant curvature, which is drawn `size` times larger than the document keeps it.
    Curved(Kappa, f64),
    Metric(Metric),
}

/// What is at the end of a region in one direction.
#[derive(Debug, Clone, Copy)]
struct Seen {
    angle: f64,
    at: Vec2,
    /// The point whose region begins there.
    by: Option<usize>,
}

struct Sites {
    ruler: Ruler,
    names: Vec<ObjectId>,
    at: Vec<Vec2>,
}

impl Sites {
    /// The way from one point to another in a plane of constant curvature, and the cotangent of half its length.
    fn pull(plane: Kappa, a: Vec2, b: Vec2) -> Option<Vec2> {
        plane
            .way(a, b)
            .map(|(way, length)| way * (1.0 / plane.tn(length / 2.0)))
    }

    /// What the point `i` sees of its region's end in a direction. `pulls` are those of the other points on it.
    fn look(&self, i: usize, pulls: &[(usize, Vec2)], angle: f64) -> Seen {
        let (from, way) = (self.at[i], Vec2::new(angle.cos(), angle.sin()));
        match &self.ruler {
            Ruler::Curved(plane, _) => {
                // The triangle of the point, the middle of the way to another and the end has a right angle there, so the
                // cotangent of the way to the end is that of half the way times the cosine between the two.
                let (by, cot) = pulls
                    .iter()
                    .map(|(k, p)| (Some(*k), p.x * way.x + p.y * way.y))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or((None, f64::NEG_INFINITY));
                let root = plane.root();
                let (length, by) = if plane.0 > 0.0 {
                    (root.atan2(cot) / root, by)
                } else if cot > root {
                    (plane.atn(1.0 / cot), by)
                } else {
                    let far = if plane.0 < 0.0 { RIM / root } else { REACH };
                    (far, None)
                };
                let (length, by) = if plane.0 == 0.0 && length > REACH {
                    (REACH, None)
                } else {
                    (length, by)
                };
                let at = plane.along(from, way, length);
                Seen { angle, at, by }
            }
            Ruler::Metric(metric) => {
                let end = match metric {
                    Metric::Norm(_) => REACH,
                    Metric::Hilbert { domain, .. } => {
                        domain.exits(from, way).map_or(0.0, |(_, ahead)| ahead)
                    }
                };
                let other = |t: f64| {
                    let p = from + way * t;
                    let own = metric.distance(from, p)?;
                    let others = self.at.iter().enumerate().filter(|(k, _)| *k != i);
                    others
                        .filter_map(|(k, q)| Some((k, metric.distance(*q, p)?)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .filter(|(_, d)| *d < own)
                        .map(|(k, _)| k)
                };
                let (mut near, mut far) = (0.0, end);
                let mut by = None;
                for _ in 0..44 {
                    let middle = (near + far) * 0.5;
                    if let Some(k) = other(middle) {
                        (far, by) = (middle, Some(k));
                    } else {
                        near = middle;
                    }
                }
                Seen {
                    angle,
                    at: from + way * far,
                    by,
                }
            }
        }
    }

    /// Places between two that are seen one after the other, so that the line through all of them looks as it is.
    fn between(
        &self,
        i: usize,
        pulls: &[(usize, Vec2)],
        ends: [Seen; 2],
        halvings: u8,
        out: &mut Vec<Seen>,
    ) {
        let [a, b] = ends;
        let middle = self.look(i, pulls, (a.angle + b.angle) * 0.5);
        let (along, to) = (b.at - a.at, middle.at - a.at);
        let (length, aside) = (along.length(), along.x * to.y - along.y * to.x);
        if halvings == 0 || middle.by != a.by || aside.abs() <= FLAT * length * length {
            return;
        }
        self.between(i, pulls, [a, middle], halvings - 1, out);
        out.push(middle);
        self.between(i, pulls, [middle, b], halvings - 1, out);
    }

    /// The end of the region of the point `i`, all the way round.
    fn round(&self, i: usize) -> Vec<Seen> {
        let mut pulls = Vec::new();
        let mut angles = Vec::new();
        let mut count = DIRECTIONS[1];
        if let Ruler::Curved(plane, _) = self.ruler {
            let others = self.at.iter().enumerate().filter(|(k, _)| *k != i);
            pulls = others
                .filter_map(|(k, p)| Some((k, Self::pull(plane, self.at[i], *p)?)))
                .collect();
            angles = middles(pulls.iter().map(|(_, p)| *p).collect());
            count = DIRECTIONS[0];
        }
        // Not straight up nor to the side, where points often are in line.
        angles.extend((0..count).map(|k| TAU * (k as f64 + 0.377) / count as f64));
        angles.sort_by(f64::total_cmp);
        angles.push(angles[0] + TAU);
        let look = |angle| self.look(i, &pulls, angle);
        let mut out = Vec::new();
        let mut a = look(angles[0]);
        for angle in &angles[1..] {
            let b = look(*angle);
            for _ in 0..HALVINGS {
                if a.by == b.by {
                    break;
                }
                // The corner where the neighbour changes.
                let (mut before, mut after) = (a, b);
                for _ in 0..36 {
                    let middle = look((before.angle + after.angle) * 0.5);
                    if middle.by == a.by {
                        before = middle;
                    } else {
                        after = middle;
                    }
                }
                out.push(a);
                self.between(i, &pulls, [a, before], HALVINGS, &mut out);
                out.push(before);
                a = after;
            }
            out.push(a);
            self.between(i, &pulls, [a, b], HALVINGS, &mut out);
            a = b;
        }
        out
    }

    /// The line from one point to another.
    fn line(&self, a: usize, b: usize) -> Vec<Vec2> {
        let (a, b) = (self.at[a], self.at[b]);
        match self.ruler {
            Ruler::Curved(plane, _) if plane.0 != 0.0 => match plane.way(a, b) {
                Some((way, length)) => (0..=32)
                    .map(|k| plane.along(a, way, length * f64::from(k) / 32.0))
                    .collect(),
                None => Vec::new(),
            },
            _ => vec![a, b],
        }
    }

    fn regions(&self, links: bool) -> Regions {
        let mut rounds: Vec<Vec<Seen>> = (0..self.at.len()).map(|i| self.round(i)).collect();
        // What each sees of every other, from one corner to the next.
        let mut stretches = Vec::new();
        for (i, round) in rounds.iter_mut().enumerate() {
            let n = round.len();
            if let Some(cut) = (0..n).find(|j| round[*j].by != round[(*j + n - 1) % n].by) {
                round.rotate_left(cut);
            }
            for stretch in round.chunk_by(|a, b| a.by == b.by) {
                let length: f64 = stretch.windows(2).map(|w| w[0].at.distance(w[1].at)).sum();
                let away = stretch[0].at.distance(self.at[i]);
                if let (Some(k), true) = (stretch[0].by, length > 1.0e3 * RELATIVE_TOLERANCE * away)
                {
                    let run: Vec<Vec2> = stretch.iter().map(|s| s.at).collect();
                    stretches.push((i, k, run));
                }
            }
        }
        let seen: BTreeSet<(usize, usize)> = stretches.iter().map(|s| (s.0, s.1)).collect();
        if links {
            let pairs: BTreeSet<_> = seen.iter().map(|(i, k)| (*i.min(k), *i.max(k))).collect();
            return Regions {
                cells: Vec::new(),
                runs: pairs.into_iter().map(|(a, b)| self.line(a, b)).collect(),
            };
        }
        let places = self.names.iter().zip(&self.at);
        Regions {
            cells: places
                .zip(&rounds)
                .map(|((id, at), round)| (*id, *at, round.iter().map(|s| s.at).collect()))
                .collect(),
            // Both sides of it see it; where one has looked past it the other one has it.
            runs: stretches
                .into_iter()
                .filter(|(i, k, _)| i < k || !seen.contains(&(*k, *i)))
                .map(|(.., run)| run)
                .collect(),
        }
    }
}

/// For each corner of the smallest convex polygon round some points the middle one of the directions in which none of them
/// is farther out.
fn middles(mut points: Vec<Vec2>) -> Vec<f64> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let mut hull: Vec<Vec2> = Vec::new();
    for _ in 0..2 {
        let start = hull.len();
        for p in &points {
            while hull.len() >= start + 2 {
                let [a, b] = [hull[hull.len() - 2], hull[hull.len() - 1]];
                let (u, v) = (b - a, *p - b);
                if u.x * v.y - u.y * v.x > RELATIVE_TOLERANCE * u.length() * v.length() {
                    break;
                }
                hull.pop();
            }
            hull.push(*p);
        }
        // The next half starts where this one ends.
        hull.pop();
        points.reverse();
    }
    let n = hull.len();
    let heading = |k: usize| {
        let way = hull[(k + 1) % n] - hull[k % n];
        way.y.atan2(way.x)
    };
    (0..if n < 2 { 0 } else { n })
        .map(|k| {
            let (before, after) = (heading(k + n - 1), heading(k));
            let middle = before + (after - before).rem_euclid(TAU) / 2.0;
            (middle - TAU / 4.0).rem_euclid(TAU)
        })
        .collect()
}

/// A region that goes on past the far side of the sphere is what is outside of its outline on a flat drawing of it: one
/// outline round all of it, cut open to the one inside.
fn turned_out(ring: Vec<Vec2>) -> Vec<Vec2> {
    let next = ring.iter().cycle().skip(1);
    let area: f64 = ring
        .iter()
        .zip(next)
        .map(|(a, b)| a.x * b.y - a.y * b.x)
        .sum();
    if area >= 0.0 {
        return ring;
    }
    let first = ring[0];
    let far = [
        (1.0, 1.0),
        (-1.0, 1.0),
        (-1.0, -1.0),
        (1.0, -1.0),
        (1.0, 1.0),
    ];
    let far = far.map(|(x, y)| Vec2::new(x * REACH, y * REACH));
    far.into_iter().chain(ring).chain([first]).collect()
}

/// An outline as a model shows it. Where it leaves the picture it goes round far outside of it, to where it comes back.
fn pictured(mut ring: Vec<Vec2>, map: ViewMap) -> Vec<Vec2> {
    let shown = |p: &Vec2| map.is_plain() || map.drawable(*p);
    let n = ring.len();
    let Some(back) = (0..n).find(|k| shown(&ring[*k]) && !shown(&ring[(k + n - 1) % n])) else {
        ring.retain(shown);
        return ring.into_iter().map(|p| map.point(p)).collect();
    };
    ring.rotate_left(back);
    let mut out = Vec::new();
    for piece in ring
        .chunk_by(|a, b| shown(a) == shown(b))
        .filter(|piece| shown(&piece[0]))
    {
        out.push(piece.iter().map(|p| map.point(*p)).collect::<Vec<_>>());
    }
    let count = out.len();
    (0..count)
        .flat_map(|k| {
            let (from, to) = (out[k][out[k].len() - 1], out[(k + 1) % count][0]);
            let (start, far) = (from.y.atan2(from.x), from.length().max(to.length()));
            let turn = (to.y.atan2(to.x) - start).rem_euclid(TAU);
            let bridge = (0..=12).map(move |s| {
                let angle = start + turn * f64::from(s) / 12.0;
                Vec2::new(angle.cos(), angle.sin()) * far
            });
            out[k].iter().copied().chain(bridge).collect::<Vec<_>>()
        })
        .collect()
}

impl Construction {
    /// Whether there are regions of nearest places in this geometry.
    pub(crate) fn has_regions(&self) -> bool {
        matches!(
            self.geometry.family,
            GeometryFamily::Euclidean
                | GeometryFamily::Hyperbolic
                | GeometryFamily::Spherical
                | GeometryFamily::Curvature
                | GeometryFamily::Normed
                | GeometryFamily::Hilbert
        )
    }

    /// The regions of places nearest to some points, or with `links` lines between those whose regions touch.
    pub fn add_nearest(
        &mut self,
        points: Vec<ObjectId>,
        links: bool,
    ) -> Result<ObjectId, GeometryError> {
        self.check_nearest(&points)?;
        self.push_object(ObjectKind::Nearest { points, links })
    }

    pub(crate) fn check_nearest(&self, points: &[ObjectId]) -> Result<(), GeometryError> {
        let different = points.iter().collect::<BTreeSet<_>>().len();
        let wrong = if !self.has_regions() {
            "there are no regions of nearest places in this geometry"
        } else if different != points.len() || !(2..=MOST_SITES).contains(&points.len()) {
            "regions of nearest places are of 2 to 64 different points"
        } else {
            return Ok(());
        };
        Err(GeometryError::InvalidProject(wrong.into()))
    }

    /// The points of such a diagram that are somewhere, in the drawing its ruler measures in.
    fn sites(&self, id: ObjectId) -> Option<(Sites, bool)> {
        let ObjectKind::Nearest { points, links } = &self.get(id)?.kind else {
            return None;
        };
        // The disk and the sphere are drawn at half the size of the plane of constant curvature.
        let ruler = match self.geometry.family {
            GeometryFamily::Euclidean => Ruler::Curved(Kappa(0.0), 1.0),
            GeometryFamily::Hyperbolic => Ruler::Curved(Kappa(-1.0), 2.0),
            GeometryFamily::Spherical => Ruler::Curved(Kappa(1.0), 2.0),
            GeometryFamily::Curvature => Ruler::Curved(self.kappa(), 1.0),
            _ => Ruler::Metric(self.metric()?),
        };
        let positions = self.positions();
        let there = |p: Vec2| match &ruler {
            Ruler::Curved(plane, size) => Some(p * *size).filter(|p| plane.inside(*p)),
            Ruler::Metric(metric) => Some(p).filter(|p| metric.inside(*p)),
        };
        let (names, at): (Vec<_>, Vec<_>) = points
            .iter()
            .filter_map(|p| Some((*p, there(*positions.get(p)?)?)))
            .unzip();
        (at.len() >= 2).then_some((Sites { ruler, names, at }, *links))
    }

    /// The regions of such a diagram as the document keeps places.
    pub(crate) fn regions_of(&self, id: ObjectId) -> Option<Regions> {
        let (sites, links) = self.sites(id)?;
        let mut regions = sites.regions(links);
        if let Ruler::Curved(_, size) = sites.ruler {
            let kept = |p: &mut Vec2| *p = *p * (1.0 / size);
            for (_, site, ring) in &mut regions.cells {
                kept(site);
                ring.iter_mut().for_each(kept);
            }
            regions.runs.iter_mut().flatten().for_each(kept);
        }
        Some(regions)
    }

    /// The lines of every diagram that is shown, for a picture on a surface, with the diagram and its colour and strength.
    pub(crate) fn nearest_lines(&self) -> impl Iterator<Item = (ObjectId, Style, Regions)> + '_ {
        let shown = self.objects().iter().filter(|o| !o.hidden);
        shown.filter_map(|o| {
            let style = o.style.clone().unwrap_or_default();
            Some((o.id, style, self.regions_of(o.id)?))
        })
    }

    /// The regions of nearest places and the neighbours, as the model shows them.
    pub fn nearest_regions(&self, map: ViewMap) -> Vec<(ObjectId, Regions)> {
        let diagrams = self
            .objects()
            .iter()
            .filter(|o| matches!(o.kind, ObjectKind::Nearest { .. }));
        diagrams
            .filter_map(|o| {
                let regions = self.regions_of(o.id)?;
                let shown = |p: &Vec2| map.is_plain() || map.drawable(*p);
                let cells = regions.cells.into_iter().map(|(id, site, ring)| {
                    let ring = pictured(ring, map);
                    let out = self.geometry.family == GeometryFamily::Spherical && !ring.is_empty();
                    let ring = if out { turned_out(ring) } else { ring };
                    (id, map.point(site), ring)
                });
                let pieces = regions.runs.iter().flat_map(|run| {
                    run.chunk_by(|a, b| shown(a) == shown(b))
                        .filter(|piece| shown(&piece[0]) && piece.len() > 1)
                        .map(|piece| piece.iter().map(|p| map.point(*p)).collect())
                });
                let (cells, runs) = (cells.collect(), pieces.collect());
                Some((o.id, Regions { cells, runs }))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{DomainConfig, DomainKind, GaugeConfig, GeometryModel};
    use std::f64::consts::PI;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn with(mut c: Construction, at: &[(f64, f64)], links: bool) -> (Construction, ObjectId) {
        let points = at.iter().map(|(x, y)| c.add_point(v(*x, *y)).unwrap());
        let points: Vec<ObjectId> = points.collect();
        let id = c.add_nearest(points, links).unwrap();
        (c, id)
    }

    fn area(ring: &[Vec2]) -> f64 {
        let next = ring.iter().cycle().skip(1);
        let twice: f64 = ring
            .iter()
            .zip(next)
            .map(|(a, b)| a.x * b.y - a.y * b.x)
            .sum();
        twice / 2.0
    }

    const FIVE: [(f64, f64); 5] = [
        (0.0, 0.0),
        (0.5, 0.1),
        (-0.1, 0.45),
        (-0.5, -0.05),
        (0.05, -0.4),
    ];

    fn every_geometry() -> Vec<Construction> {
        vec![
            Construction::new(),
            Construction::new_hyperbolic(),
            Construction::new_spherical(),
            Construction::new_curvature(0.6).unwrap(),
            Construction::new_curvature(-0.6).unwrap(),
            Construction::new_normed(GaugeConfig::lp(0.25)).unwrap(),
            Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle)).unwrap(),
        ]
    }

    #[test]
    fn what_lies_between_two_regions_is_as_far_from_both_points_and_no_nearer_to_another() {
        for geometry in every_geometry() {
            let name = geometry.geometry.family;
            let (c, id) = with(geometry, &FIVE, false);
            let (sites, _) = c.sites(id).unwrap();
            let distance = |a: Vec2, b: Vec2| match &sites.ruler {
                Ruler::Curved(plane, _) => plane.distance(a, b),
                Ruler::Metric(m) => m.distance(a, b).unwrap_or(f64::INFINITY),
            };
            let regions = sites.regions(false);
            assert_eq!(regions.cells.len(), 5, "{name:?}");
            assert!(regions.runs.len() >= 6, "{name:?} {}", regions.runs.len());
            for p in regions.runs.iter().flatten() {
                // Far out two distances are two large numbers.
                let mut all: Vec<f64> = sites.at.iter().map(|q| distance(*q, *p)).collect();
                all.sort_by(f64::total_cmp);
                if all[0] < 8.0 {
                    assert!((all[1] - all[0]).abs() < 1e-6, "{name:?} {p:?} {all:?}");
                }
            }
        }
    }

    #[test]
    fn four_points_round_a_fifth_leave_it_a_square() {
        let at = [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (-2.0, 0.0), (0.0, -2.0)];
        let (c, id) = with(Construction::new(), &at, false);
        let regions = c.regions_of(id).unwrap();
        assert!((area(&regions.cells[0].2) - 4.0).abs() < 1e-9);
        // Its four sides, and a ray out of each corner.
        assert_eq!(regions.runs.len(), 8);
        let (c, id) = with(Construction::new(), &at, true);
        let links = c.regions_of(id).unwrap();
        assert!(links.cells.is_empty());
        assert_eq!(links.runs.len(), 8);
        assert!(links.runs.iter().all(|run| run.len() == 2));
    }

    #[test]
    fn neighbours_are_the_triangles_with_nothing_inside_their_circle() {
        // Points that are on no line and on no circle with each other: 3n - 3 - h lines, for h of them on the outside.
        let at = [
            (0.0, 0.0),
            (3.0, 0.2),
            (1.1, 2.9),
            (4.2, 3.3),
            (2.3, 1.2),
            (1.4, 1.6),
            (3.1, 2.1),
        ];
        let (c, id) = with(Construction::new(), &at, true);
        let links = c.regions_of(id).unwrap().runs;
        assert_eq!(links.len(), 3 * 7 - 3 - 4);
        let of = |p: Vec2| at.iter().position(|(x, y)| v(*x, *y) == p).unwrap();
        let pairs: BTreeSet<_> = links.iter().map(|l| (of(l[0]), of(l[1]))).collect();
        let edge = |a: usize, b: usize| pairs.contains(&(a.min(b), a.max(b)));
        for (a, b, c) in
            (0..7).flat_map(|a| (0..7).flat_map(move |b| (0..7).map(move |c| (a, b, c))))
        {
            if !(a < b && b < c) {
                continue;
            }
            let [p, q, r] = [a, b, c].map(|k| v(at[k].0, at[k].1));
            let empty = (0..7).filter(|k| ![a, b, c].contains(k)).all(|k| {
                let s = v(at[k].0, at[k].1);
                let row = |p: Vec2| (p - s, (p - s).x.powi(2) + (p - s).y.powi(2));
                let [(p, pp), (q, qq), (r, rr)] = [row(p), row(q), row(r)];
                let inside = pp * (q.x * r.y - q.y * r.x) - qq * (p.x * r.y - p.y * r.x)
                    + rr * (p.x * q.y - p.y * q.x);
                inside * area(&[p, q, r]) < 0.0
            });
            if empty {
                assert!(edge(a, b) && edge(b, c) && edge(a, c), "{a} {b} {c}");
            }
        }
    }

    #[test]
    fn points_on_one_circle_have_no_line_across() {
        let at = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        let (c, id) = with(Construction::new(), &at, true);
        assert_eq!(c.regions_of(id).unwrap().runs.len(), 4);
    }

    #[test]
    fn regions_of_the_sphere_fill_it() {
        let (c, id) = with(Construction::new_spherical(), &FIVE, false);
        let regions = c.regions_of(id).unwrap();
        // The area on the sphere is the integral of r dθ over the boundary, with each region on the left of it.
        let share = |ring: &[Vec2]| -> f64 {
            let next = ring.iter().cycle().skip(1);
            let parts = ring.iter().zip(next).map(|(a, b)| {
                let (m, d) = ((*a + *b) * 0.5, *b - *a);
                2.0 * (m.x * d.y - m.y * d.x) / (1.0 + m.x * m.x + m.y * m.y)
            });
            parts.sum::<f64>().rem_euclid(4.0 * PI)
        };
        let all: f64 = regions.cells.iter().map(|(.., ring)| share(ring)).sum();
        assert!((all - 4.0 * PI).abs() < 1e-2, "{all}");
        // The one that has the far pole in it is drawn with all that is outside.
        let drawn = c.nearest_regions(c.view_map());
        assert!(drawn[0].1.cells.iter().all(|(.., ring)| area(ring) > 0.0));
    }

    #[test]
    fn every_model_shows_them() {
        for (start, models) in [
            (
                Construction::new_hyperbolic(),
                [GeometryModel::KleinDisk, GeometryModel::UpperHalfPlane],
            ),
            (
                Construction::new_spherical(),
                [GeometryModel::Sphere, GeometryModel::Gnomonic],
            ),
        ] {
            for model in models {
                let (mut c, _) = with(start.clone(), &FIVE, false);
                c.set_model(model).unwrap();
                let drawn = c.nearest_regions(c.view_map());
                let (cells, runs) = (&drawn[0].1.cells, &drawn[0].1.runs);
                assert!(runs.len() >= 6, "{model:?}");
                for (_, site, ring) in cells {
                    assert!(
                        site.is_finite() && ring.iter().all(|p| p.is_finite()),
                        "{model:?}"
                    );
                    assert!(area(ring) > 0.0, "{model:?}");
                }
            }
        }
    }

    #[test]
    fn a_diagram_is_an_object_of_the_document() {
        let (mut c, id) = with(Construction::new(), &FIVE, false);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.regions_of(id), c.regions_of(id));
        let points = c.get(id).unwrap().kind.dependencies();
        assert!(c.add_nearest(points[..1].to_vec(), true).is_err());
        assert!(c.add_nearest(vec![points[0], points[0]], true).is_err());
        c.remove_object(points[0]).unwrap();
        assert!(c.get(id).is_none());
        let mut plane = Construction::new_projective();
        let p = [(0.0, 0.0), (1.0, 0.0)].map(|(x, y)| plane.add_point(v(x, y)).unwrap());
        assert!(plane.add_nearest(p.to_vec(), false).is_err());
    }
}
