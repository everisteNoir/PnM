//! The inside of a polygon on the glued octagon.
//!
//! Its sides are unfolded one after another into the plane. When they close up there and the corner of the octagon is not
//! among them, the polygon has an inside, which is then taken back into the octagon piece by piece.

use super::super::shared::dot;
use super::octagon::{opposite, Motion, Octagon, Piece, Straight, SAME};
use crate::elliptic::{PEN_DOWN, PEN_UP, RING};
use crate::Vec2;
use std::f64::consts::PI;

/// More pieces than this are not taken back.
const MOST_PIECES: usize = 400;
/// How exactly the pieces have to make up the whole.
const WHOLE: f64 = 1.0e-6;

/// A corner of a piece in coordinates in which straight ways are straight, and the side of the octagon that the edge from
/// there on was cut off by, if it is not one of the polygon.
type Cut = (Vec2, Option<usize>);

pub(super) struct Region {
    /// The pieces, each a closed ring of corners.
    rings: Vec<Vec<(Vec2, bool)>>,
    pub area: f64,
    /// A place inside, for what is written there.
    pub middle: Vec2,
}

impl Octagon {
    /// A place in coordinates in which straight ways are straight.
    fn straightened(&self, p: Vec2) -> Vec2 {
        let [x, y, z] = self.plane.lift(p);
        Vec2::new(x / z, y / z)
    }

    fn bent(&self, k: Vec2) -> Vec2 {
        let size = 1.0 / (1.0 + self.plane.0 * dot(k, k)).sqrt();
        k * (2.0 * size / (1.0 + size))
    }

    /// The area in a ring of places, positive when it goes round anticlockwise.
    fn area(&self, ring: &[Vec2]) -> f64 {
        let pairs = ring.windows(2).skip(1);
        pairs
            .map(|p| self.plane.triangle(ring[0], p[0], p[1]))
            .sum()
    }

    /// What of a ring is inside the octagon.
    fn clipped(&self, ring: &[Vec2]) -> Vec<Cut> {
        let mut ring: Vec<Cut> = ring.iter().map(|k| (*k, None)).collect();
        for side in 0..8 {
            let mut kept: Vec<Cut> = Vec::new();
            for i in 0..ring.len() {
                let ((a, cut), (b, _)) = (ring[i], ring[(i + 1) % ring.len()]);
                let (da, db) = (self.straight_depth(side, a), self.straight_depth(side, b));
                let crossing = || a + (b - a) * (da / (da - db));
                if da >= 0.0 {
                    kept.push((a, cut));
                    if db < 0.0 {
                        kept.push((crossing(), Some(side)));
                    }
                } else if db > 0.0 {
                    kept.push((crossing(), cut));
                }
            }
            ring = kept;
        }
        let edge = |i: usize| ring[i].0.distance(ring[(i + 1) % ring.len()].0);
        let long = (0..ring.len()).filter(|i| edge(*i) > SAME);
        long.map(|i| ring[i]).collect()
    }

    /// The inside of a closed chain of ways, when it has one.
    pub fn region(&self, sides: &[Straight]) -> Option<Region> {
        if self.pointed() && sides.iter().any(|side| side.bent) {
            return None;
        }
        let first = sides[0].pieces[0].at;
        let stay = Motion::stay(self.plane);
        let mut deck = stay;
        let mut corners = Vec::new();
        for (i, side) in sides.iter().enumerate() {
            corners.push(deck.at(side.pieces[0].at));
            let last = side.pieces[side.pieces.len() - 1];
            let next = sides.get(i + 1).map_or(first, |next| next.pieces[0].at);
            // The way on may begin over the side the last one ended at.
            let about = self.round_about(last.to);
            if self.pointed() && about.len() > 2 {
                return None;
            }
            let (over, _) = about
                .into_iter()
                .find(|(_, at)| at.distance(next) <= 2.0 * SAME)?;
            deck = deck.after(last.deck).after(over);
        }
        if !deck.is(stay) {
            return None;
        }
        let area = self.area(&corners);
        let mut waiting: Vec<Motion> = (self.round_about(first).iter())
            .map(|(over, _)| *over)
            .collect();
        let (mut seen, mut pieces): (Vec<Motion>, Vec<(f64, Vec<Cut>)>) = (Vec::new(), Vec::new());
        while let Some(deck) = waiting.pop() {
            if seen.iter().any(|other| other.is(deck)) {
                continue;
            }
            seen.push(deck);
            if seen.len() > MOST_PIECES {
                return None;
            }
            let ring: Vec<Vec2> = corners
                .iter()
                .map(|p| self.straightened(deck.back().at(*p)))
                .collect();
            if self.pointed() {
                let round = |c: &Vec2| winding(&ring, self.straightened(*c)) != 0;
                if self.corners.iter().any(round) {
                    return None;
                }
            }
            let piece = self.clipped(&ring);
            if piece.len() < 3 {
                continue;
            }
            for (_, side) in &piece {
                waiting.extend(side.map(|k| deck.after(self.sides[opposite(k)])));
            }
            let bent: Vec<Vec2> = piece.iter().map(|(k, _)| self.bent(*k)).collect();
            pieces.push((self.area(&bent), piece));
        }
        let sum: f64 = pieces.iter().map(|(area, _)| area).sum();
        if (sum - area).abs() > WHOLE * area.abs().max(1.0) || pieces.is_empty() {
            return None;
        }
        let (_, largest) = (pieces.iter()).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))?;
        let middle = largest.iter().fold(Vec2::ZERO, |sum, (k, _)| sum + *k);
        Some(Region {
            middle: self.bent(middle * (1.0 / largest.len() as f64)),
            area: area.abs(),
            rings: pieces
                .iter()
                .map(|(_, ring)| {
                    ring.iter()
                        .map(|(k, c)| (self.bent(*k), c.is_none()))
                        .collect()
                })
                .collect(),
        })
    }
}

/// How often a ring goes round a place.
fn winding(ring: &[Vec2], p: Vec2) -> i32 {
    let way = |k: Vec2| (k.y - p.y).atan2(k.x - p.x);
    let turned: f64 = (0..ring.len())
        .map(|i| {
            let turn = way(ring[(i + 1) % ring.len()]) - way(ring[i]);
            (turn + PI).rem_euclid(2.0 * PI) - PI
        })
        .sum();
    (turned / (2.0 * PI)).round() as i32
}

impl Region {
    /// The rings as they are drawn, with marks round the edges that are not sides of the polygon.
    pub fn drawn(&self, octagon: &Octagon, run: &dyn Fn(&Piece) -> Vec<Vec2>) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for ring in &self.rings {
            if !out.is_empty() {
                out.extend([f64::NAN, RING]);
            }
            for i in 0..ring.len() {
                let ((a, side), (b, _)) = (ring[i], ring[(i + 1) % ring.len()]);
                let Some((way, length)) = octagon.plane.way(a, b) else {
                    continue;
                };
                let piece = Piece {
                    to: b,
                    length,
                    ..octagon.seed(a, way)
                };
                let places = run(&piece);
                if i == 0 {
                    out.extend([places[0].x, places[0].y]);
                }
                if !side {
                    out.extend([f64::NAN, PEN_UP]);
                }
                out.extend(places.iter().skip(1).flat_map(|p| [p.x, p.y]));
                if !side {
                    out.extend([f64::NAN, PEN_DOWN]);
                }
            }
        }
        out
    }
}
