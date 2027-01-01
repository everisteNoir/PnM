//! The shortest ways of a car that cannot turn more sharply than on its turning circle.
//!
//! Forwards only they are those of Dubins (1957): at most three stretches, each along a turning circle or straight on. With
//! reverse they are those of Reeds and Shepp (1990), of at most five. Each kind of way has closed formulas for how far its
//! stretches go. All of them are tried, each is driven to see that it arrives, and the shortest is taken: so a formula that does
//! not hold somewhere can only leave a way out, and never give a wrong one.
//!
//! The turning circle is the unit here, so a stretch along it is as long as the angle it turns by.

use crate::planes::shared::{angle, heading, left};
use crate::{Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// A place and the direction one looks in there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pose {
    pub at: Vec2,
    pub heading: f64,
}

/// A stretch: how it is steered and how far it goes, backwards if that is negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Piece {
    /// 1 to the left, -1 to the right and 0 straight on.
    pub steer: f64,
    pub length: f64,
}

pub(super) const fn to_left(length: f64) -> Piece {
    Piece { steer: 1.0, length }
}

pub(super) const fn to_right(length: f64) -> Piece {
    Piece {
        steer: -1.0,
        length,
    }
}

pub(super) const fn straight(length: f64) -> Piece {
    Piece { steer: 0.0, length }
}

/// An angle from 0 to a whole turn. What is a whole turn but for rounding is none.
pub(super) fn turned(angle: f64) -> f64 {
    let angle = angle.rem_euclid(TAU);
    if angle > TAU - PARAMETER_TOLERANCE {
        0.0
    } else {
        angle
    }
}

/// The same angle, at most half a turn to either side.
pub(super) fn bend(angle: f64) -> f64 {
    angle - TAU * (angle / TAU).round()
}

impl Pose {
    pub const START: Self = Self {
        at: Vec2::ZERO,
        heading: 0.0,
    };

    pub fn driven(self, piece: Piece) -> Self {
        let Piece { steer, length } = piece;
        if steer == 0.0 {
            return Self {
                at: self.at + heading(self.heading) * length,
                ..self
            };
        }
        let to = self.heading + steer * length;
        let out = |angle: f64| left(heading(angle)) * steer;
        Self {
            at: self.at + out(self.heading) - out(to),
            heading: to,
        }
    }

    /// How another one looks from here, with the turning circle `radius` as the unit.
    fn sees(self, other: Self, radius: f64) -> Self {
        let (d, ahead) = (other.at - self.at, heading(self.heading));
        let side = left(ahead);
        Self {
            at: Vec2::new(d.x * ahead.x + d.y * ahead.y, d.x * side.x + d.y * side.y)
                * (1.0 / radius),
            heading: bend(other.heading - self.heading),
        }
    }
}

/// The shortest of the ways to `goal` that have been offered.
struct Search {
    goal: Pose,
    best: Option<(f64, Vec<Piece>)>,
}

impl Search {
    fn offer(&mut self, pieces: impl Iterator<Item = Piece> + Clone) {
        let length: f64 = pieces.clone().map(|p| p.length.abs()).sum();
        // Of two that are as long the first stays, whatever rounding makes of it.
        if !length.is_finite()
            || (self.best.as_ref())
                .is_some_and(|(least, _)| length >= least - RELATIVE_TOLERANCE * (1.0 + least))
        {
            return;
        }
        let end = pieces.clone().fold(Pose::START, Pose::driven);
        let near = 4.0 * PARAMETER_TOLERANCE;
        if end.at.distance(self.goal.at) <= near * (1.0 + length)
            && bend(end.heading - self.goal.heading).abs() <= near
        {
            self.best = Some((length, pieces.collect()));
        }
    }

    /// The ways of Dubins that begin to the left of a car that sees its goal at `g`; `side` is -1 when all is seen in a mirror.
    fn forwards(&mut self, g: Pose, side: f64) {
        let mut offer = |t: f64, second: Piece, v: f64, last: f64| {
            let way = [
                to_left(turned(t)),
                second,
                Piece {
                    steer: last,
                    length: turned(v),
                },
            ];
            self.offer(way.into_iter().map(|p| Piece {
                steer: side * p.steer,
                ..p
            }));
        };
        let (same, other) = middles(g);
        let (d, t) = (same.length(), angle(same));
        offer(t, straight(d), g.heading - t, 1.0);
        if let Some(rest) = root(16.0 - d * d) {
            let u = 2.0 * d.atan2(rest);
            let t = t + PI - u / 2.0;
            offer(t, to_right(TAU - u), g.heading - t - u, 1.0);
        }
        let d = other.length();
        if let Some(s) = root(d * d - 4.0) {
            let t = angle(other) + 2.0f64.atan2(s);
            offer(t, straight(s), t - g.heading, -1.0);
        }
    }

    /// The ways of Reeds and Shepp that begin forwards and to the left. `side` is as above, and `ahead` -1 when front and back
    /// have changed places. `back` is the goal as it is when the way is driven from its end.
    fn reversing(&mut self, g: Pose, back: Pose, side: f64, ahead: f64) {
        let put = |p: Piece| Piece {
            steer: side * p.steer,
            length: ahead * p.length,
        };
        let (left_by, right_by) = (|a: f64| to_left(bend(a)), |a: f64| to_right(bend(a)));
        let (same, other) = middles(g);
        // All on circles, or with one straight stretch between two of them.
        let (d, t) = (same.length(), angle(same));
        self.offer(
            [left_by(t), straight(d), left_by(g.heading - t)]
                .into_iter()
                .map(put),
        );
        let d = other.length();
        if let Some(s) = root(d * d - 4.0) {
            let t = angle(other) + 2.0f64.atan2(s);
            self.offer(
                [left_by(t), straight(s), right_by(t - g.heading)]
                    .into_iter()
                    .map(put),
            );
        }
        // Two gear changes, or two arcs of the same size in the middle.
        let cos = (2.0 + d) / 4.0;
        if let Some(sin) = root(1.0 - cos * cos) {
            let u = sin.atan2(cos);
            let (t, v) = around(u, -u, other, g.heading);
            self.offer(
                [left_by(t), to_right(u), to_left(-u), right_by(v)]
                    .into_iter()
                    .map(put),
            );
        }
        let cos = (20.0 - d * d) / 16.0;
        if let Some(sin) = root(1.0 - cos * cos) {
            let u = -sin.atan2(cos);
            let (t, v) = around(u, u, other, g.heading);
            self.offer(
                [left_by(t), to_right(u), to_left(u), right_by(v)]
                    .into_iter()
                    .map(put),
            );
        }
        // A straight stretch between two gear changes.
        if let Some(s) = root(d * d - 4.0) {
            let t = angle(other) + s.atan2(-2.0);
            let way = [
                left_by(t),
                to_right(-FRAC_PI_2),
                straight(4.0 - s),
                to_left(-FRAC_PI_2),
                right_by(t - g.heading),
            ];
            self.offer(way.into_iter().map(put));
        }
        // And what can be driven from either end.
        for (g, turned_round) in [(g, false), (back, true)] {
            let mut offer = |way: [Piece; 4]| {
                let way = way.map(put);
                if turned_round {
                    self.offer(way.into_iter().rev());
                } else {
                    self.offer(way.into_iter());
                }
            };
            let (same, other) = middles(g);
            let (d, angle_to) = (same.length(), angle(same));
            if let Some(rest) = root(16.0 - d * d) {
                let u = -2.0 * d.atan2(rest);
                let t = angle_to + u / 2.0 + PI;
                offer([
                    left_by(t),
                    to_right(u),
                    left_by(g.heading - t + u),
                    straight(0.0),
                ]);
            }
            if let Some(r) = root(d * d - 4.0) {
                let t = angle_to + r.atan2(-2.0);
                offer([
                    left_by(t),
                    to_right(-FRAC_PI_2),
                    straight(2.0 - r),
                    left_by(g.heading - FRAC_PI_2 - t),
                ]);
            }
            let d = other.length();
            if root(d * d - 4.0).is_some() {
                let t = angle(Vec2::new(-other.y, other.x));
                offer([
                    left_by(t),
                    to_right(-FRAC_PI_2),
                    straight(2.0 - d),
                    right_by(t + FRAC_PI_2 - g.heading),
                ]);
            }
        }
    }
}

/// The root of a number that may be a little less than 0 by rounding: where two circles touch there is a way too.
fn root(square: f64) -> Option<f64> {
    (square >= -PARAMETER_TOLERANCE).then(|| square.max(0.0).sqrt())
}

/// From the middle of the circle on the left at the start to those on the left and on the right at the goal.
fn middles(g: Pose) -> (Vec2, Vec2) {
    let from = Vec2::new(0.0, 1.0);
    let side = left(heading(g.heading));
    (g.at + side - from, g.at - side - from)
}

/// The first and the last stretch of a way of four arcs, the middle two of which are `u` and `v`.
fn around(u: f64, v: f64, to: Vec2, heading: f64) -> (f64, f64) {
    let d = bend(u - v);
    let (a, b) = (u.sin() - d.sin(), u.cos() - d.cos() - 1.0);
    let t = (to.y * a - to.x * b).atan2(to.x * a + to.y * b);
    let t = if 2.0 * (d.cos() - v.cos() - u.cos()) + 3.0 < 0.0 {
        t + PI
    } else {
        t
    };
    (t, t - u + v - heading)
}

/// A way in the plane.
#[derive(Debug, Clone)]
pub(super) struct Way {
    from: Pose,
    /// How long the unit of its stretches is.
    unit: f64,
    pub pieces: Vec<Piece>,
    /// How long it is in that unit.
    whole: f64,
}

impl Way {
    /// The shortest way from one car to another. A car with no turning circle turns where it stands and goes straight there.
    pub fn between(from: Pose, to: Pose, radius: f64, reverse: bool) -> Option<Self> {
        let d = to.at - from.at;
        if radius == 0.0 {
            return Some(Self {
                from: Pose {
                    heading: if d == Vec2::ZERO {
                        from.heading
                    } else {
                        angle(d)
                    },
                    ..from
                },
                unit: 1.0,
                pieces: vec![straight(d.length())],
                whole: d.length(),
            });
        }
        let goal = from.sees(to, radius);
        let mut search = Search { goal, best: None };
        let mirrored = |g: Pose| Pose {
            at: Vec2::new(g.at.x, -g.at.y),
            heading: -g.heading,
        };
        let turned_round = |g: Pose| Pose {
            at: Vec2::new(-g.at.x, g.at.y),
            heading: -g.heading,
        };
        let back = Pose {
            at: Vec2::new(
                goal.at.x * goal.heading.cos() + goal.at.y * goal.heading.sin(),
                goal.at.x * goal.heading.sin() - goal.at.y * goal.heading.cos(),
            ),
            heading: goal.heading,
        };
        for (side, g, b) in [(1.0, goal, back), (-1.0, mirrored(goal), mirrored(back))] {
            search.forwards(g, side);
            if reverse {
                search.reversing(g, b, side, 1.0);
                search.reversing(turned_round(g), turned_round(b), side, -1.0);
            }
        }
        let (whole, pieces) = search.best?;
        Some(Self {
            from,
            unit: radius,
            pieces,
            whole,
        })
    }

    pub fn length(&self) -> f64 {
        self.whole * self.unit
    }

    fn place(&self, from: Pose, piece: Piece) -> Pose {
        let d = Pose {
            at: Vec2::ZERO,
            ..from
        }
        .driven(piece);
        Pose {
            at: from.at + d.at * self.unit,
            ..d
        }
    }

    /// Where one is after this part of it, from 0 to 1.
    pub fn at(&self, part: f64) -> Pose {
        let (mut left, mut pose) = (part.clamp(0.0, 1.0) * self.whole, self.from);
        for piece in &self.pieces {
            let gone = left.min(piece.length.abs());
            let length = gone.copysign(piece.length);
            pose = self.place(pose, Piece { length, ..*piece });
            left -= gone;
        }
        pose
    }

    /// Which part of it comes nearest to a place.
    pub fn nearest(&self, near: Vec2) -> f64 {
        let (mut pose, mut before) = (self.from, 0.0);
        let mut best = (pose.at.distance(near), 0.0);
        for piece in &self.pieces {
            let long = piece.length.abs();
            let ahead = heading(pose.heading) * piece.length.signum();
            let gone = if piece.steer == 0.0 {
                let d = near - pose.at;
                ((d.x * ahead.x + d.y * ahead.y) / self.unit).clamp(0.0, long)
            } else {
                let out = left(heading(pose.heading)) * piece.steer;
                let middle = pose.at + out * self.unit;
                turned(
                    (angle(near - middle) - angle(out * -1.0))
                        * piece.steer
                        * piece.length.signum(),
                )
                .min(long)
            };
            for gone in [gone, long] {
                let length = gone.copysign(piece.length);
                let far = self
                    .place(pose, Piece { length, ..*piece })
                    .at
                    .distance(near);
                if far < best.0 {
                    best = (far, before + gone);
                }
            }
            pose = self.place(pose, *piece);
            before += long;
        }
        if self.whole > 0.0 {
            best.1 / self.whole
        } else {
            0.0
        }
    }

    /// The places along it, near enough to each other that it looks `tolerance` units smooth.
    pub fn drawn(&self, tolerance: f64) -> Vec<Pose> {
        let (mut pose, mut out) = (self.from, vec![self.from]);
        let step = 2.0 * (1.0 - (tolerance / self.unit).min(1.0)).acos();
        for piece in self.pieces.iter().filter(|p| p.length != 0.0) {
            let steps = if piece.steer == 0.0 {
                1
            } else {
                (piece.length.abs() / step.clamp(0.02, 0.3)).ceil() as usize
            };
            for i in 1..=steps {
                let length = piece.length * i as f64 / steps as f64;
                out.push(self.place(pose, Piece { length, ..*piece }));
            }
            pose = self.place(pose, *piece);
        }
        out
    }
}
