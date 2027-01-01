//! How a tropical curve looks on its way from an ordinary one.
//!
//! Seen through logarithms with a large base, a sum of positive numbers is nearly the largest of them, so an ordinary line
//! or conic is nearly a tropical one. Where one term of an equation is larger than all the others together there is no point
//! of the curve, whatever the signs or angles of its numbers. What is left is a band round the tropical curve that closes on
//! it as the base grows. The three sides of the band of a line are the images of the lines `±x ±y = 1` themselves.

use super::poly::Poly;
use super::REACH;
use crate::Vec2;

/// So many times `base` beyond its last corner a side of the band is straight, as far as a number can tell.
const STRAIGHT: f64 = 40.0;
/// Where a side of the band is looked at near a corner of the tropical curve, in the same measure.
const NEAR: [f64; 4] = [0.5, 1.5, 4.0, 10.0];
/// How often a piece of the side is halved while it is not straight enough.
const HALVINGS: u32 = 10;
/// How often an approximation is repeated at most; each time about doubles the digits that are right.
const STEPS: usize = 40;

fn length_squared(v: Vec2) -> f64 {
    v.x * v.x + v.y * v.y
}

/// A place in the middle of where term `i` is larger than all others together, from a place where it is the largest; `None`
/// where it nowhere is.
fn middle(poly: &Poly, i: usize, base: f64, from: Vec2) -> Option<Vec2> {
    let mut at = from;
    let (mut excess, mut slope, mut bend) = poly.excess(i, base, at);
    for _ in 0..STEPS {
        if excess < -base {
            return Some(at);
        }
        // Newton's way to the least, kept from going far where the ground is level.
        let level = 1e-3 / base;
        let [a, b, c] = [bend[0] + level, bend[1], bend[2] + level];
        let over = a * c - b * b;
        let step = Vec2::new(
            (b * slope.y - c * slope.x) / over,
            (b * slope.x - a * slope.y) / over,
        );
        let mut share = 1.0;
        let next = loop {
            let there = at + step * share;
            let found = poly.excess(i, base, there);
            if found.0 <= excess {
                break Some((there, found));
            }
            share *= 0.5;
            if share < 1e-3 {
                break None;
            }
        };
        let Some((there, found)) = next else {
            break;
        };
        let moved = length_squared(there - at);
        at = there;
        (excess, slope, bend) = found;
        if moved <= (1e-6 * base).powi(2) {
            break;
        }
    }
    (excess < 0.0).then_some(at)
}

/// The sides of the band of a curve, for the base `e^(1/base)`, each as one run of places no farther than `tolerance` from it.
pub(super) fn sides(poly: &Poly, base: f64, tolerance: f64) -> Vec<Vec<Vec2>> {
    let vertices = poly.vertices();
    let Some((first, _)) = vertices.first() else {
        return Vec::new();
    };
    let (mut min, mut max) = (*first, *first);
    for (p, _) in &vertices {
        min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
        max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
    }
    let margin = STRAIGHT * base + (max.x - min.x).max(max.y - min.y);
    let margin = Vec2::new(margin, margin);
    (0..poly.numbers().len())
        .filter_map(|i| side(poly, i, base, tolerance, (min - margin, max + margin)))
        .collect()
}

/// The side of the band towards the region of term `i`.
fn side(
    poly: &Poly,
    i: usize,
    base: f64,
    tolerance: f64,
    (min, max): (Vec2, Vec2),
) -> Option<Vec<Vec2>> {
    let mut region = poly.region(i, min, max);
    let count = region.len();
    if count == 0 {
        return None;
    }
    let sum = region.iter().fold(Vec2::ZERO, |sum, (p, _)| sum + *p);
    let centre = middle(poly, i, base, sum * (1.0 / count as f64))?;
    // A region without an end begins with the side that comes in from the edge of the box.
    let open =
        (0..count).find(|n| region[*n].1.is_some() && region[(n + count - 1) % count].1.is_none());
    region.rotate_left(open.unwrap_or(0));
    // The places of the tropical curve round the region from which the side is looked for, straight towards the centre.
    let mut around: Vec<Vec2> = Vec::new();
    for (n, (a, other)) in region.iter().enumerate() {
        if other.is_none() {
            break;
        }
        let b = region[(n + 1) % count].0;
        let long = a.distance(b);
        let way = (b - *a) * (1.0 / long);
        let near = NEAR.iter().map(|d| d * base).filter(|d| *d < long / 2.0);
        around.push(*a);
        around.extend(near.clone().map(|d| *a + way * d));
        around.push(*a + way * (long / 2.0));
        around.extend(near.rev().map(|d| b - way * d));
        around.push(b);
    }
    // A corner belongs to both sides that meet there.
    around.dedup();
    let find = |from: Vec2| rim(poly, i, base, from, centre, tolerance);
    let mut out = vec![find(*around.first()?)];
    for pair in around.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let to = find(b);
        let from = *out.last()?;
        halve(&find, (a, from), (b, to), tolerance, HALVINGS, &mut out);
        out.push(to);
    }
    if open.is_some() {
        // Beyond the box both ends go on along the rays beside them.
        let out_of = |outer: Vec2, inner: Vec2| {
            (outer - inner) * (REACH / outer.distance(inner).max(f64::MIN_POSITIVE))
        };
        let last = around.len() - 1;
        out.insert(0, out[0] + out_of(around[0], around[1]));
        out.push(out[out.len() - 1] + out_of(around[last], around[last - 1]));
    }
    Some(out)
}

/// Puts the places between two of a side to `out`, as many as it takes to be as close to it as `tolerance`.
fn halve(
    find: &dyn Fn(Vec2) -> Vec2,
    (a, from): (Vec2, Vec2),
    (b, to): (Vec2, Vec2),
    tolerance: f64,
    left: u32,
    out: &mut Vec<Vec2>,
) {
    let between = (a + b) * 0.5;
    let middle = find(between);
    let (way, off) = (to - from, middle - from);
    let along = (way.x * off.x + way.y * off.y) / length_squared(way);
    let away = middle.distance(from + way * along.clamp(0.0, 1.0));
    // Two places that are one: there is nothing between them.
    if left == 0 || away.is_nan() || away <= tolerance {
        return;
    }
    halve(find, (a, from), (between, middle), tolerance, left - 1, out);
    out.push(middle);
    halve(find, (between, middle), (b, to), tolerance, left - 1, out);
}

/// The place of a side of the band on the way from a place of the tropical curve to the centre of a region. What the others
/// have more there bends only one way, so that going on along its slope never leads past it.
fn rim(poly: &Poly, i: usize, base: f64, from: Vec2, centre: Vec2, tolerance: f64) -> Vec2 {
    let way = centre - from;
    let mut share = 0.0;
    for _ in 0..STEPS {
        let (excess, slope, _) = poly.excess(i, base, from + way * share);
        let falls = slope.x * way.x + slope.y * way.y;
        if excess <= 0.0 || falls >= 0.0 {
            break;
        }
        let step = -excess / falls;
        share += step;
        if step * length_squared(way).sqrt() <= 1e-3 * tolerance {
            break;
        }
    }
    from + way * share.min(1.0)
}
