//! Shaping a plane by hand: the places of a unit circle (see `norm`) or of a domain (see `hilbert`) that can be taken hold
//! of, and what becomes of the shape when one of them is dragged.
//!
//! A drag is a function of the shape it began with and of where the pointer is, not of the way there. Everything that keeps
//! a shape convex, large enough to work in and near the others is a condition linear in the place of the one corner that
//! moves, so the places it may have make a convex region, and a pointer outside is answered by the nearest place in it: the
//! corner stops at the limit and slides along it.

use crate::geometry::{Corners, DomainConfig, DomainKind, GaugeConfig, GaugeKind};
use crate::hilbert::Domain;
use crate::norm::{polygon_area, Gauge, MAX_CORNERS};
use crate::{Construction, Vec2, PARAMETER_TOLERANCE};
use serde::Serialize;

/// How far a corner stays from the line on which it, or the corner beside it, would be none.
const FLATTEST: f64 = 0.01;
/// The least area of a shape, and how far from the origin its corners go along either axis; the unit disk has the area π.
const LEAST_AREA: f64 = 0.4;
const FARTHEST: f64 = 4.0;
/// How near `1/p` of a known norm the handle of an ℓp circle takes that norm.
const DETENT: f64 = 0.012;
/// How weak a wind is none.
const CALM: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HandleKind {
    Corner,
    /// The middle of a side, which becomes a corner when it is pulled out.
    Side,
    /// The place of an ℓp circle on the diagonal, which says what `p` is.
    Exponent,
    /// The middle of a unit circle. The wind carries it off from the place the circle is about.
    Wind,
}

/// A place that can be taken hold of: of the domain itself, or of the unit circle about the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    pub at: Vec2,
    pub kind: HandleKind,
}

/// The places on the left of a line, or on it: those `p` with `normal · p >= least`; `normal` is of length 1.
#[derive(Clone, Copy)]
struct Side {
    normal: Vec2,
    least: f64,
}

impl Side {
    /// To the left of the way from `a` to `b`.
    fn left_of(a: Vec2, b: Vec2) -> Option<Self> {
        let d = b - a;
        let length = d.length();
        let normal = Vec2::new(-d.y, d.x) * (1.0 / length);
        (length > 0.0).then(|| Self {
            normal,
            least: dot(normal, a),
        })
    }

    fn over(&self, p: Vec2) -> f64 {
        dot(self.normal, p) - self.least
    }

    /// The place on the line itself that is nearest to `p`.
    fn foot(&self, p: Vec2) -> Vec2 {
        p - self.normal * self.over(p)
    }
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The place nearest to `p` that keeps to every one of the sides; `None` when there is none.
fn nearest(sides: &[Side], p: Vec2) -> Option<Vec2> {
    let holds = |q: Vec2| sides.iter().all(|s| s.over(q) >= -PARAMETER_TOLERANCE);
    if holds(p) {
        return Some(p);
    }
    // It is on the border: at the foot on one of the lines, or where two of them meet.
    let feet = sides.iter().map(|s| s.foot(p));
    let corners = sides.iter().enumerate().flat_map(|(i, a)| {
        sides[..i].iter().filter_map(|b| {
            let turn = cross(a.normal, b.normal);
            let at = Vec2::new(
                a.least * b.normal.y - b.least * a.normal.y,
                b.least * a.normal.x - a.least * b.normal.x,
            ) * (1.0 / turn);
            at.is_finite().then_some(at)
        })
    });
    feet.chain(corners)
        .filter(|q| holds(*q))
        .min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length()))
}

/// What the corner `i` of the convex polygon `shape` becomes when it is dragged to `to`, and where it is then. A corner that
/// is pushed onto the line between its neighbours, or over it, is gone. `mirrored`: the corner opposite moves with it, as in
/// a unit circle. `new`: it lies on a side still. `None` when it can be nowhere, which happens to new ones alone: between
/// two corners that are nearly flat there is no room for a third.
fn dragged(
    shape: &[Vec2],
    i: usize,
    to: Vec2,
    mirrored: bool,
    new: bool,
) -> Option<(Vec<Vec2>, Vec2)> {
    let n = shape.len();
    let half = n / 2;
    let at = |k: usize| shape[(i + n + k) % n];
    let (before, after) = (at(n - 1), at(1));
    // Where it is now it may stay, however near a limit that is.
    let kept = |limit: Side, off: f64| Side {
        least: limit.least
            + if new {
                off
            } else {
                off.min(limit.over(shape[i]))
            },
        ..limit
    };
    let mut limits: Vec<Side> = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .map(|(x, y)| {
            let normal = Vec2::new(x, y);
            Side {
                normal,
                least: (-FARTHEST).min(dot(normal, shape[i])),
            }
        })
        .to_vec();
    // With four corners the ones beside its neighbours are its own mirror image, which gives way.
    if n > 4 || !mirrored {
        limits.push(kept(Side::left_of(at(n - 2), before)?, FLATTEST));
        limits.push(kept(Side::left_of(after, at(2))?, FLATTEST));
    }
    let rest: Vec<Vec2> = (0..n)
        .filter(|k| *k != i && !(mirrored && *k == (i + half) % n))
        .map(|k| shape[k])
        .collect();
    // The area grows by half the chord for every unit the corner goes out, on both sides when it is mirrored.
    let chord = (after - before).length() * if mirrored { 1.0 } else { 0.5 };
    let flat = polygon_area(&rest);
    let least = LEAST_AREA.min(polygon_area(shape));
    let out = Side::left_of(after, before)?;
    let edge = kept(out, FLATTEST);
    if rest.len() >= if mirrored { 4 } else { 3 } && flat >= least && edge.over(to) < 0.0 {
        let foot = out.foot(to);
        let along = (after - before) * (1.0 / (after - before).length());
        let share = dot(foot - before, along).clamp(0.0, (after - before).length());
        return Some((rest, before + along * share));
    }
    limits.push(Side {
        least: edge.least.max(out.least + (least - flat) / chord),
        ..out
    });
    let p = nearest(&limits, to)?;
    let mut moved = shape.to_vec();
    moved[i] = p;
    if mirrored {
        moved[(i + half) % n] = p * -1.0;
    }
    Some((moved, p))
}

/// What `shape` becomes when the middle of its side `i` is dragged to `to`, and where that is then: a new corner once it is
/// pulled out. The side opposite gets one too when the shape is `mirrored`.
fn pulled(shape: &[Vec2], i: usize, to: Vec2, mirrored: bool) -> Option<(Vec<Vec2>, Vec2)> {
    let n = shape.len();
    let middle = (shape[i] + shape[(i + 1) % n]) * 0.5;
    let mut with = shape.to_vec();
    if !mirrored {
        with.insert(i + 1, middle);
        return dragged(&with, i + 1, to, false, true);
    }
    // The later one first, so that the other keeps its place.
    let other = (i + n / 2) % n;
    let new = |k: usize| middle * if k == i { 1.0 } else { -1.0 };
    with.insert(i.max(other) + 1, new(i.max(other)));
    with.insert(i.min(other) + 1, new(i.min(other)));
    dragged(&with, i + if i < other { 1 } else { 2 }, to, true, true)
}

/// The sides of a polygon that can be pulled out: none when it has as many corners as it may, and not one between two
/// corners that are nearly flat.
fn sides_of(shape: &[Vec2], mirrored: bool) -> Vec<usize> {
    let n = shape.len();
    let more = n + if mirrored { 2 } else { 1 } <= MAX_CORNERS;
    (0..if more { n } else { 0 })
        .filter(|i| {
            let (a, b) = (shape[*i], shape[(i + 1) % n]);
            let outward = Vec2::new(b.y - a.y, a.x - b.x);
            pulled(shape, *i, b + outward, mirrored).is_some()
        })
        .collect()
}

impl Construction {
    /// The unit circle, as it is without a wind, or the domain as a polygon, when it is one.
    fn shape(&self) -> Option<Vec<Vec2>> {
        let gauge = self.geometry.gauge.and_then(|g| g.still());
        let domain = self.geometry.domain.and_then(|d| d.domain());
        match (gauge, domain) {
            (Some(Gauge::Polygon(c)), _) | (_, Some(Domain::Polygon(c))) => Some(c),
            _ => None,
        }
    }

    /// Where the shape of a normed plane or of a Hilbert geometry can be taken hold of: on the unit circle about the origin,
    /// or on the edge of the domain. Nowhere while it is still changing.
    pub fn shape_handles(&self) -> Vec<Handle> {
        if self.geometry.passing.is_some() {
            return Vec::new();
        }
        let mut handles = match (self.geometry.gauge.and_then(|g| g.still()), self.shape()) {
            (Some(Gauge::Lp(q)), _) => vec![Handle {
                at: Vec2::new(1.0, 1.0) * 2f64.powf(-q),
                kind: HandleKind::Exponent,
            }],
            (_, Some(shape)) => {
                let n = shape.len();
                let middle = |i: usize| (shape[i] + shape[(i + 1) % n]) * 0.5;
                let corners = shape.iter().map(|c| (*c, HandleKind::Corner));
                let sides = sides_of(&shape, self.is_normed())
                    .into_iter()
                    .map(|i| (middle(i), HandleKind::Side));
                corners
                    .chain(sides)
                    .map(|(at, kind)| Handle { at, kind })
                    .collect()
            }
            _ => Vec::new(),
        };
        if let Some(gauge) = self.geometry.gauge {
            for handle in &mut handles {
                handle.at = handle.at + gauge.wind;
            }
            handles.push(Handle {
                at: gauge.wind,
                kind: HandleKind::Wind,
            });
        }
        handles
    }

    /// This plane with the handle `index` of its shape dragged to `to`, every point where it was; and where the handle is
    /// then. `None` when there is no such handle.
    pub fn shaped(&self, index: usize, to: Vec2) -> Option<(Self, Vec2)> {
        if !to.is_valid() {
            return None;
        }
        let mut out = self.clone();
        out.geometry.passing = None;
        if let Some(gauge) = self.geometry.gauge {
            let (gauge, at) = shaped_gauge(gauge, out.shape_handles().get(index)?.kind, index, to)?;
            out.set_gauge(gauge).ok()?;
            return Some((out, at + gauge.wind));
        }
        let domain = self.geometry.domain?;
        let (corners, at) = moved(&self.shape()?, index, to, false)?;
        if let Some(corners) = corners {
            out.set_domain(DomainConfig {
                kind: DomainKind::Polygon,
                corners,
                ..domain
            })
            .ok()?;
        }
        Some((out, at))
    }
}

/// The corners of `shape` when its handle `index`, a corner or a side, is dragged to `to`, `None` when they are what they
/// were; and where the handle is then.
fn moved(
    shape: &[Vec2],
    index: usize,
    to: Vec2,
    mirrored: bool,
) -> Option<(Option<Corners>, Vec2)> {
    let (corners, at) = if index < shape.len() {
        dragged(shape, index, to, mirrored, false)?
    } else {
        let side = *sides_of(shape, mirrored).get(index - shape.len())?;
        pulled(shape, side, to, mirrored)?
    };
    if corners == shape {
        return Some((None, at));
    }
    Some((Some(Corners::new(&corners)?), at))
}

/// The norm `gauge` with a handle of its unit circle dragged to `to`, and where the handle is then, seen from the middle of
/// that circle. The wind stays while the circle keeps room for it, and else the circle takes its middle along.
fn shaped_gauge(
    gauge: GaugeConfig,
    kind: HandleKind,
    index: usize,
    to: Vec2,
) -> Option<(GaugeConfig, Vec2)> {
    let still = gauge.still()?;
    let about = to - gauge.wind;
    let (shaped, at) = match (kind, &still) {
        (HandleKind::Wind, _) => {
            let wind = if still.norm(to) <= CALM {
                Vec2::ZERO
            } else {
                to
            };
            return Some((gauge.in_wind(wind), Vec2::ZERO));
        }
        (HandleKind::Exponent, _) => {
            let along = 0.5 * (about.x + about.y);
            let q = if along > 0.0 {
                (-along.log2()).clamp(0.0, 1.0)
            } else {
                1.0
            };
            // Taxicab, Euclid and Chebyshev hold it when it comes near.
            let q = [0.0, 0.5, 1.0]
                .into_iter()
                .find(|known| (q - known).abs() <= DETENT)
                .unwrap_or(q);
            (GaugeConfig::lp(q), Vec2::new(1.0, 1.0) * 2f64.powf(-q))
        }
        (_, Gauge::Polygon(shape)) => {
            let (corners, at) = moved(shape, index, about, true)?;
            let polygon = |corners| GaugeConfig {
                kind: GaugeKind::Polygon,
                corners,
                ..GaugeConfig::lp(0.0)
            };
            (corners.map_or(gauge, polygon), at)
        }
        _ => return None,
    };
    Some((shaped.in_wind(gauge.wind), at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convex(c: &[Vec2]) -> bool {
        let n = c.len();
        (0..n).all(|i| cross(c[(i + 1) % n] - c[i], c[(i + 2) % n] - c[(i + 1) % n]) > 0.0)
    }

    /// A number from 0 to 1 that seems to follow no rule.
    fn chance(seed: &mut u64) -> f64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    }

    fn planes() -> Vec<Construction> {
        let mut out: Vec<Construction> = [
            DomainKind::Triangle,
            DomainKind::Square,
            DomainKind::Hexagon,
        ]
        .map(|kind| Construction::new_hilbert(DomainConfig::of(kind)).unwrap())
        .to_vec();
        let hexagon = GaugeConfig {
            kind: GaugeKind::Hexagon,
            ..GaugeConfig::lp(0.0)
        };
        let windy = hexagon.in_wind(Vec2::new(0.3, 0.5));
        out.extend([windy, hexagon].map(|gauge| Construction::new_normed(gauge).unwrap()));
        out
    }

    #[test]
    fn whatever_is_dragged_wherever_the_shape_stays_convex_and_a_unit_circle_symmetric() {
        let mut seed = 7;
        for (which, began) in planes().into_iter().enumerate() {
            let mut c = began;
            let (mut fewest, mut most) = (usize::MAX, 0);
            for _ in 0..4000 {
                let handles = c.shape_handles();
                let index = (chance(&mut seed) * handles.len() as f64) as usize;
                let far = if chance(&mut seed) < 0.2 { 20.0 } else { 3.0 };
                let to = Vec2::new(chance(&mut seed) - 0.5, chance(&mut seed) - 0.5) * far;
                let (next, at) = c.shaped(index, to).unwrap();
                next.validate().unwrap();
                let shape = next.shape().unwrap();
                assert!(convex(&shape), "{which}: {shape:?}");
                assert!(polygon_area(&shape) >= LEAST_AREA * (1.0 - 1e-9));
                assert!(shape
                    .iter()
                    .all(|p| p.x.abs().max(p.y.abs()) <= FARTHEST * (1.0 + 1e-9)));
                let own = at - next.geometry.gauge.map_or(Vec2::ZERO, |g| g.wind);
                assert!(own.x.abs().max(own.y.abs()) <= FARTHEST * (1.0 + 1e-9));
                if next.is_normed() {
                    let half = shape.len() / 2;
                    assert!(
                        (0..half).all(|i| (shape[i] + shape[i + half]).length() <= 1e-12),
                        "{shape:?}"
                    );
                }
                (fewest, most) = (fewest.min(shape.len()), most.max(shape.len()));
                c = next;
            }
            assert!(
                fewest <= 5 && (8..=MAX_CORNERS).contains(&most),
                "{fewest} to {most}"
            );
        }
    }

    #[test]
    fn a_corner_goes_where_it_is_dragged_and_slides_along_what_stops_it() {
        let square = Construction::new_hilbert(DomainConfig::of(DomainKind::Square)).unwrap();
        // The corners are at the top, the left, the foot and the right.
        let (free, at) = square.shaped(0, Vec2::new(0.2, 1.7)).unwrap();
        assert_eq!(at, Vec2::new(0.2, 1.7));
        assert_eq!(free.shape().unwrap()[0], at);
        assert_eq!(free.geometry.domain.unwrap().kind, DomainKind::Polygon);
        // Too far to the side the corner on the left would be flat: it stays beside the line through the two next to it.
        let (_, first) = square.shaped(0, Vec2::new(-3.0, 1.0)).unwrap();
        let (_, second) = square.shaped(0, Vec2::new(-3.0, 1.5)).unwrap();
        let along = Side::left_of(Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)).unwrap();
        assert!((along.over(first).abs() - FLATTEST).abs() < 1e-9);
        assert!((along.over(second).abs() - FLATTEST).abs() < 1e-9);
        assert!((first - second).length() > 0.1);
        // The place that answers a pointer moves no further than the pointer.
        let step = Vec2::new(0.003, -0.002);
        let mut p = Vec2::new(-5.0, 4.0);
        for _ in 0..2000 {
            let (a, b) = (
                square.shaped(1, p).unwrap().1,
                square.shaped(1, p + step).unwrap().1,
            );
            assert!((a - b).length() <= step.length() + 2.0 * FLATTEST);
            p = p + step;
        }
    }

    #[test]
    fn a_side_pulled_out_is_a_corner_and_a_corner_pushed_in_is_none() {
        let triangle = Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle)).unwrap();
        let handles = triangle.shape_handles();
        assert_eq!(handles.len(), 6);
        let side = handles[4];
        assert_eq!(side.kind, HandleKind::Side);
        let (four, at) = triangle.shaped(4, side.at * 1.6).unwrap();
        assert_eq!(four.shape().unwrap().len(), 4);
        assert_eq!(at, side.at * 1.6);
        // Not pulled out it leaves the domain what it was, by name too.
        let (same, _) = triangle.shaped(4, side.at * 0.5).unwrap();
        assert_eq!(same, triangle);
        // Back over the line between its neighbours the new corner goes, and the old corners are where they were.
        let new = four.shape().unwrap().iter().position(|c| *c == at).unwrap();
        let (back, _) = four.shaped(new, side.at * 0.5).unwrap();
        assert_eq!(back.shape(), triangle.shape());
        // A triangle keeps its three corners and some room.
        let (thin, _) = triangle.shaped(0, Vec2::new(0.0, -3.0)).unwrap();
        assert!((polygon_area(&thin.shape().unwrap()) - LEAST_AREA).abs() < 1e-9);
        // A domain with as many corners as it may have offers no more.
        let full: Vec<Vec2> = (0..MAX_CORNERS)
            .map(|i| std::f64::consts::TAU * i as f64 / MAX_CORNERS as f64)
            .map(|a| Vec2::new(a.cos(), a.sin()))
            .collect();
        assert!(sides_of(&full, false).is_empty() && sides_of(&full, true).is_empty());
        assert_eq!(
            sides_of(&full[..MAX_CORNERS - 1], false).len(),
            MAX_CORNERS - 1
        );
    }

    #[test]
    fn a_wind_is_raised_by_the_middle_of_the_unit_circle() {
        let hexagon = planes().pop().unwrap();
        let round = Construction::new_normed(GaugeConfig::lp(0.5)).unwrap();
        for still in [hexagon, round] {
            let middle = still.shape_handles().len() - 1;
            assert_eq!(still.shape_handles()[middle].kind, HandleKind::Wind);
            assert_eq!(still.shape_handles()[middle].at, Vec2::ZERO);
            let wind = Vec2::new(0.3, -0.4);
            let (windy, at) = still.shaped(middle, wind).unwrap();
            assert_eq!((at, windy.geometry.gauge.unwrap().wind), (wind, wind));
            // The whole circle is carried off, and every other handle of it is dragged as it would be without a wind.
            for (i, handle) in still.shape_handles().into_iter().enumerate() {
                assert_eq!(windy.shape_handles()[i].at, handle.at + wind);
                if i < middle {
                    let to = handle.at * 1.1;
                    let (a, at) = still.shaped(i, to).unwrap();
                    let (b, there) = windy.shaped(i, to + wind).unwrap();
                    assert!((there - at - wind).length() < 1e-12);
                    let (a, b) = (a.geometry.gauge.unwrap(), b.geometry.gauge.unwrap());
                    assert_eq!((a.kind, b.wind), (b.kind, wind));
                    assert!((a.q - b.q).abs() < 1e-12);
                }
            }
            // Against the strongest wind one still gets on, and next to none is none.
            let (storm, at) = still.shaped(middle, Vec2::new(-3.0, 1.0)).unwrap();
            let gauge = storm.geometry.gauge.unwrap();
            assert!((gauge.still().unwrap().norm(at) - crate::norm::STRONGEST_WIND).abs() < 1e-12);
            assert!(gauge.gauge().unwrap().norm(at * -1.0).is_finite());
            assert_eq!(
                windy.shaped(middle, Vec2::new(0.02, 0.01)).unwrap().0,
                still
            );
            // A circle that has no more room for the wind takes its middle along, so what one started from stays in it.
            let (small, _) = storm.shaped(0, at + Vec2::new(0.1, 0.1)).unwrap();
            let less = small.geometry.gauge.unwrap();
            assert!(less.gauge().is_some());
            assert!(less.wind.length() <= at.length());
        }
    }

    #[test]
    fn the_unit_circle_is_shaped_on_both_sides_at_once() {
        let hexagon = planes().pop().unwrap();
        let (c, at) = hexagon.shaped(0, Vec2::new(1.5, 0.2)).unwrap();
        let shape = c.shape().unwrap();
        assert_eq!((shape[0], shape[3]), (at, at * -1.0));
        assert_eq!(at, Vec2::new(1.5, 0.2));
        // The distance to a corner is one, whatever it is.
        assert!((c.geometry.gauge.unwrap().gauge().unwrap().norm(at) - 1.0).abs() < 1e-12);
        // Any side can be pulled out, and the one across from it follows.
        for side in 6..12 {
            let from = hexagon.shape_handles()[side].at;
            let (more, at) = hexagon.shaped(side, from * 1.1).unwrap();
            let shape = more.shape().unwrap();
            assert_eq!(shape.len(), 8);
            assert_eq!(at, from * 1.1);
            assert!(shape.contains(&at) && shape.contains(&(at * -1.0)));
        }
        // Two corners go together, down to four, which stay.
        let (four, _) = hexagon.shaped(1, Vec2::ZERO).unwrap();
        assert_eq!(four.shape().unwrap().len(), 4);
        assert_eq!(
            four.shaped(0, Vec2::ZERO).unwrap().0.shape().unwrap().len(),
            4
        );
    }

    #[test]
    fn the_exponent_is_read_off_the_diagonal() {
        let c = Construction::new_normed(GaugeConfig::lp(0.5)).unwrap();
        let q = |c: &Construction| c.geometry.gauge.unwrap().q;
        let at = c.shape_handles()[0].at;
        assert!((at.length() - 1.0).abs() < 1e-12);
        for p in [1.0f64, 1.3, 2.0, 5.0] {
            let wanted = Vec2::new(1.0, 1.0) * 2f64.powf(-1.0 / p);
            // Beside the diagonal counts as the nearest place on it.
            let (there, at) = c.shaped(0, wanted + Vec2::new(0.1, -0.1)).unwrap();
            assert!((q(&there) - 1.0 / p).abs() < 1e-12);
            assert!((at - wanted).length() < 1e-12);
        }
        assert_eq!(q(&c.shaped(0, Vec2::new(4.0, 4.0)).unwrap().0), 0.0);
        assert_eq!(q(&c.shaped(0, Vec2::new(-1.0, 0.0)).unwrap().0), 1.0);
        assert!(c.shaped(2, Vec2::ZERO).is_none());
    }
}
