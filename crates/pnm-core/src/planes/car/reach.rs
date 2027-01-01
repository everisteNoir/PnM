//! Where a car can be after a drive of at most some length, however it then stands.
//!
//! Its border is made of the ends of a few kinds of ways. Forwards only these are an arc and a straight stretch, or for what lies
//! inside of a turning circle two arcs, the second more than half a turn (Cockayne and Hall 1975). With reverse there are four
//! kinds (Souères, Fourquet and Laumond 1994), the region is symmetric to both axes of the car, and every ray from the car
//! leaves it once. The car stands at the origin and looks along `x`, and its turning circle is the unit.

use super::ways::{straight, to_left, to_right, turned, Piece, Pose};
use crate::planes::shared::{angle, cross, dot, heading, left};
use crate::{Vec2, PARAMETER_TOLERANCE};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How many pieces a curve of the border is drawn in.
const PIECES: usize = 96;
/// In how many directions the border is looked for in a quarter turn when the car can reverse.
const RAYS: usize = 90;
/// How far beside a curve it is looked whether the region goes on there.
const BESIDE: f64 = 1.0e3 * PARAMETER_TOLERANCE;

fn drive(pieces: &[Piece]) -> Pose {
    pieces.iter().fold(Pose::START, |at, p| at.driven(*p))
}

/// The length of the shortest way to a place for a car that goes forwards only and may stand there as it likes.
pub(super) fn forwards(to: Vec2) -> f64 {
    let to = Vec2::new(to.x, to.y.abs());
    let d = to - Vec2::new(0.0, 1.0);
    let far = d.length();
    if far >= 1.0 {
        let s = (far * far - 1.0).sqrt();
        // The place on the circle from where it is seen straight ahead.
        return turned(angle(d) + FRAC_PI_2 - s.atan2(1.0)) + s;
    }
    // Away from it at first, and then round to it.
    let d = to - Vec2::new(0.0, -1.0);
    let far = d.length().clamp(1.0, 3.0);
    let second = TAU - ((5.0 - far * far) / 4.0).clamp(-1.0, 1.0).acos();
    // The middle of the second circle is 2 away from that of the first, and the place 1 from it.
    let middle = second.sin().atan2(2.0 - second.cos());
    turned(FRAC_PI_2 - angle(d) - middle) + second
}

/// The ends of the ways with reverse that are just `length` long and may be on the border.
fn ends(length: f64) -> Vec<Vec<Vec2>> {
    type Kind = fn(f64, f64) -> [Piece; 4];
    // What the other stretches have together when the first is `t`, and how they share it.
    let kinds: [(f64, f64, Kind); 4] = [
        (0.0, f64::INFINITY, |t, s| {
            [to_left(t), straight(s), straight(0.0), straight(0.0)]
        }),
        (0.0, FRAC_PI_2, |t, s| {
            [to_left(t), to_right(-s), straight(0.0), straight(0.0)]
        }),
        (0.0, PI, |t, s| {
            [
                to_left(t),
                to_right(s / 2.0),
                to_left(-s / 2.0),
                straight(0.0),
            ]
        }),
        (FRAC_PI_2, f64::INFINITY, |t, s| {
            [
                to_left(t),
                to_right(-FRAC_PI_2),
                straight(FRAC_PI_2 - s),
                straight(0.0),
            ]
        }),
    ];
    let mut out = Vec::new();
    for (least, most, kind) in kinds {
        let (from, to) = (least.max(length - TAU), most.min(length));
        if from > to {
            continue;
        }
        let end = |i: usize| {
            let s = from + (to - from) * i as f64 / PIECES as f64;
            drive(&kind(length - s, s)).at
        };
        out.push((0..=PIECES).map(end).collect());
    }
    out
}

/// How far the border is in a direction of the first quarter.
fn far(ends: &[Vec<Vec2>], ray: Vec2) -> f64 {
    let mut out = 0.0f64;
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let ray = Vec2::new(ray.x * x, ray.y * y);
        for run in ends {
            let mut last = (cross(ray, run[0]), run[0]);
            if last.0 == 0.0 {
                out = out.max(dot(run[0], ray));
            }
            for p in &run[1..] {
                let now = (cross(ray, *p), *p);
                if (last.0 >= 0.0) != (now.0 >= 0.0) || now.0 == 0.0 {
                    let t = if now.0 == last.0 {
                        1.0
                    } else {
                        last.0 / (last.0 - now.0)
                    };
                    out = out.max(dot(last.1 + (now.1 - last.1) * t, ray));
                }
                last = now;
            }
        }
    }
    out
}

/// How long a drive must be at least to come to a place, however the car then stands.
pub(super) fn least(to: Vec2, reverse: bool) -> f64 {
    let most = forwards(to).min(forwards(Vec2::new(-to.x, to.y)));
    if !reverse {
        return forwards(to);
    }
    let d = to.length();
    if d == 0.0 {
        return 0.0;
    }
    let ray = Vec2::new(to.x.abs() / d, to.y.abs() / d);
    let (mut lo, mut hi) = (d, most);
    while hi - lo > PARAMETER_TOLERANCE * (1.0 + hi) {
        let middle = (lo + hi) / 2.0;
        if far(&ends(middle), ray) >= d {
            hi = middle;
        } else {
            lo = middle;
        }
    }
    hi
}

/// The border of what can be reached within `length`, as rings: what is inside of an odd number of them is in the region.
pub(super) fn rings(length: f64, reverse: bool) -> Vec<Vec<Vec2>> {
    if length <= 0.0 {
        return Vec::new();
    }
    if reverse {
        let ends = ends(length);
        // A short drive gets hardly to the side, so most of the directions are those near to ahead.
        let flat = length.min(1.0);
        let quarter: Vec<Vec2> = (0..=RAYS)
            .map(|i| {
                let (sin, cos) = (FRAC_PI_2 * i as f64 / RAYS as f64).sin_cos();
                let ray = heading((flat * sin).atan2(cos));
                ray * far(&ends, ray)
            })
            .collect();
        let back = quarter.iter().rev().skip(1);
        let upper = quarter
            .iter()
            .copied()
            .chain(back.map(|p| Vec2::new(-p.x, p.y)));
        let upper: Vec<Vec2> = upper.collect();
        let lower = upper.iter().rev().skip(1).map(|p| Vec2::new(p.x, -p.y));
        return vec![upper.iter().copied().chain(lower).collect()];
    }
    let part = |from: f64, to: f64, i: f64| from + (to - from) * i / PIECES as f64;
    // Along the turning circle, with its inside on the other side of the border, and the two fronts.
    let arc = |i: f64| {
        let pose = drive(&[to_left(part(0.0, length.min(TAU), i))]);
        (pose.at, left(heading(pose.heading)))
    };
    let front = |i: f64| {
        let t = part(0.0, length.min(TAU), i);
        let pose = drive(&[to_left(t), straight(length - t)]);
        (pose.at, heading(pose.heading))
    };
    let inner = |i: f64| {
        let t = part((length - TAU).max(0.0), length - PI, i);
        let pose = drive(&[to_right(t), to_left(length - t)]);
        (pose.at, heading(pose.heading))
    };
    let mut runs = Vec::new();
    cut(&arc, length, &mut runs);
    cut(&front, length, &mut runs);
    if length > PI {
        cut(&inner, length, &mut runs);
    }
    let mirrored: Vec<Vec<Vec2>> = runs
        .iter()
        .map(|run| run.iter().map(|p| Vec2::new(p.x, -p.y)).collect())
        .collect();
    runs.extend(mirrored);
    joined(runs)
}

/// The parts of a curve beside which, on the side it tells of, nothing can be reached.
fn cut(curve: &dyn Fn(f64) -> (Vec2, Vec2), length: f64, out: &mut Vec<Vec<Vec2>>) {
    let border = |i: f64| {
        let (at, outwards) = curve(i);
        // What lies beyond the axis is the matter of the other side.
        at.y >= -PARAMETER_TOLERANCE && forwards(at + outwards * BESIDE) > length
    };
    let change = |mut a: f64, mut b: f64| {
        let first = border(a);
        while b - a > PARAMETER_TOLERANCE {
            let middle = (a + b) / 2.0;
            if border(middle) == first {
                a = middle;
            } else {
                b = middle;
            }
        }
        curve(if first { a } else { b }).0
    };
    let (mut run, mut was) = (Vec::new(), false);
    for i in 0..=PIECES {
        let (now, on) = (i as f64, border(i as f64));
        if i > 0 && on != was {
            run.push(change(now - 1.0, now));
        }
        if on {
            run.push(curve(now).0);
        } else if !run.is_empty() {
            out.push(std::mem::take(&mut run));
        }
        was = on;
    }
    out.push(run);
    out.retain(|run| run.len() > 1);
}

/// Runs that end where others begin, as rings.
fn joined(mut runs: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let mut out = Vec::new();
    while let Some(mut ring) = runs.pop() {
        loop {
            let end = ring[ring.len() - 1];
            let closes = end.distance(ring[0]);
            let ends = runs.iter().enumerate().flat_map(|(i, run)| {
                [(run[0], false), (run[run.len() - 1], true)]
                    .map(|(at, turned)| (end.distance(at), i, turned))
            });
            let Some((near, i, turned)) = ends.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                break;
            };
            if closes <= near {
                break;
            }
            let mut next = runs.swap_remove(i);
            if turned {
                next.reverse();
            }
            ring.extend(next);
        }
        ring.push(ring[0]);
        // Where two curves touch a piece of one can be left that encloses nothing.
        let twice: f64 = ring.windows(2).map(|p| cross(p[0], p[1])).sum();
        if twice.abs() > BESIDE {
            out.push(ring);
        }
    }
    out
}
