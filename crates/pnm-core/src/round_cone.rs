//! A round cone of two nappes in Euclidean space, the curve a plane cuts from it and the spheres of Dandelin, which
//! touch the cone along a circle and the plane at a focus of that curve.
//!
//! Every straight line through the apex on the cone (a generator) meets the plane at most once, so a place on the
//! curve is told by its generator. A curve that turns from an ellipse through a parabola into a hyperbola then keeps
//! each of its points on its own line, and none of them jumps from one branch to the other.

use crate::space::Vec3;
use crate::{PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Cone {
    pub apex: Vec3,
    /// The unit vector along the axis, into the first nappe.
    pub axis: Vec3,
    /// The angle between the axis and a generator, in radians, inside `(0, π/2)`.
    pub half: f64,
    /// How far along the axis each nappe is drawn.
    pub height: f64,
}

/// Two directions at right angles to the unit vector `a` and to each other. They turn along with `a`, without a jump
/// on the way unless it goes through the x axis. A plane that leans to the first shows its upper side to the 3D view as
/// it opens.
pub(crate) fn around(a: Vec3) -> (Vec3, Vec3) {
    let u = Vec3::new(1.0, 0.0, 0.0)
        .cross(a)
        .normalized()
        .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    (u, a.cross(u))
}

impl Cone {
    pub fn new(apex: Vec3, toward: Vec3, degrees: f64) -> Option<Self> {
        let along = toward.sub(apex);
        (degrees > 0.0 && degrees < 90.0).then_some(Self {
            apex,
            axis: along.normalized()?,
            half: degrees.to_radians(),
            height: along.length(),
        })
    }

    /// The radius of the circles the two nappes end in.
    pub fn rim(&self) -> f64 {
        self.height * self.half.tan()
    }

    /// The unit vector along the generator over the radial unit vector `out`.
    fn generator(&self, out: Vec3) -> Vec3 {
        let (sin, cos) = self.half.sin_cos();
        self.axis.scale(cos).add(out.scale(sin))
    }

    /// The generators at `count` equal steps round the axis.
    fn generators(&self, count: usize) -> Vec<Vec3> {
        let (u, v) = around(self.axis);
        (0..count)
            .map(|i| {
                let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
                self.generator(u.scale(cos).add(v.scale(sin)))
            })
            .collect()
    }

    /// How long a generator is from the apex to a rim.
    fn slant(&self) -> f64 {
        self.height / self.half.cos()
    }

    /// The surface as flat pieces, in `bands` between the apex and each rim.
    pub fn faces(&self, sides: usize, bands: usize) -> Vec<Vec<Vec3>> {
        let lines = self.generators(sides);
        let mut faces = Vec::with_capacity(2 * sides * bands);
        for nappe in [1.0, -1.0] {
            let at = |line: usize, band: usize| {
                let along = nappe * self.slant() * band as f64 / bands as f64;
                self.apex.add(lines[line % sides].scale(along))
            };
            for i in 0..sides {
                faces.push(vec![self.apex, at(i, 1), at(i + 1, 1)]);
                for band in 1..bands {
                    faces.push(vec![
                        at(i, band),
                        at(i, band + 1),
                        at(i + 1, band + 1),
                        at(i + 1, band),
                    ]);
                }
            }
        }
        faces
    }

    /// `count` of its generators, from rim to rim.
    pub fn lines(&self, count: usize) -> Vec<Vec<Vec3>> {
        let long = self.slant();
        self.generators(count)
            .into_iter()
            .map(|d| vec![self.apex.sub(d.scale(long)), self.apex.add(d.scale(long))])
            .collect()
    }

    /// The circle along which the sphere touches the cone from inside, as centre and radius; `None` for a sphere that
    /// does not.
    pub fn contact(&self, center: Vec3, radius: f64) -> Option<(Vec3, f64)> {
        let (sin, cos) = self.half.sin_cos();
        let off = center.sub(self.apex);
        let along = off.dot(self.axis);
        let slack = PARAMETER_TOLERANCE * radius.max(1.0);
        let touches = off.sub(self.axis.scale(along)).length() <= slack
            && (along.abs() * sin - radius).abs() <= slack;
        touches.then(|| {
            (
                self.apex.add(self.axis.scale(along * cos * cos)),
                radius * cos,
            )
        })
    }
}

/// The unit normal of a plane turned by `tilt` radians from standing across the axis of `cone`, always about the same
/// line.
pub(crate) fn tilted_normal(cone: &Cone, tilt: f64) -> Vec3 {
    let (sin, cos) = tilt.sin_cos();
    cone.axis.scale(cos).add(around(cone.axis).0.scale(sin))
}

/// The four corners of the piece that is drawn of such a plane through `through`: what lies between the rims of the
/// cone, and a little more.
pub(crate) fn tilted_ring(cone: &Cone, through: Vec3, normal: Vec3) -> Vec<Vec3> {
    let (u, v) = around(cone.axis);
    let (sin, cos) = (normal.dot(u), normal.dot(cone.axis));
    // Up the slope, and level across it.
    let slope = u.scale(cos).sub(cone.axis.scale(sin));
    let off = through.sub(cone.apex);
    let rim = cone.rim();
    // Where the slope leaves the cylinder round the two nappes, counted from `through`.
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    for (at, step, limit) in [
        (off.dot(u), cos, rim),
        (off.dot(cone.axis), -sin, cone.height),
    ] {
        if step.abs() > RELATIVE_TOLERANCE {
            let (a, b) = ((-limit - at) / step, (limit - at) / step);
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        }
    }
    if low > high {
        (low, high) = (0.0, 0.0); // the plane goes past the cylinder
    }
    let (level, margin) = (off.dot(v), 0.15 * rim);
    let (low, high) = (low.min(0.0) - margin, high.max(0.0) + margin);
    let (left, right) = (
        (-rim - level).min(0.0) - margin,
        (rim - level).max(0.0) + margin,
    );
    let corner = |s: f64, t: f64| through.add(slope.scale(s)).add(v.scale(t));
    vec![
        corner(low, left),
        corner(high, left),
        corner(high, right),
        corner(low, right),
    ]
}

/// What a plane cuts from a cone.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Section {
    cone: Cone,
    normal: Vec3,
    /// How far the apex is above the plane, along `normal`; exactly 0 when the plane goes through it.
    gap: f64,
    /// The axis and the plane: the cosine and the sine of the angle between the axis and `normal`.
    cos: f64,
    sin: f64,
    /// The radial direction the plane leans to, and the one across it.
    lean: Vec3,
    across: Vec3,
}

impl Section {
    /// `normal` is a unit vector and `on` any point of the plane.
    pub fn new(cone: Cone, on: Vec3, normal: Vec3) -> Self {
        let gap = normal.dot(cone.apex.sub(on));
        let size = cone.apex.length() + on.length() + cone.height;
        let cos = normal.dot(cone.axis);
        let lean = normal
            .sub(cone.axis.scale(cos))
            .normalized()
            .unwrap_or_else(|| around(cone.axis).0);
        Self {
            cone,
            normal,
            gap: if gap.abs() <= RELATIVE_TOLERANCE * size {
                0.0
            } else {
                gap
            },
            cos,
            sin: normal.cross(cone.axis).length(),
            lean,
            across: cone.axis.cross(lean),
        }
    }

    pub fn through_apex(&self) -> bool {
        self.gap == 0.0
    }

    /// The generator at the angle `turn` from the way the plane leans.
    fn generator(&self, turn: f64) -> Vec3 {
        let (sin, cos) = turn.sin_cos();
        self.cone
            .generator(self.lean.scale(cos).add(self.across.scale(sin)))
    }

    /// Where the plane meets the generator along the unit vector `d`; `None` when it does not, or beyond the rims.
    fn meet(&self, d: Vec3) -> Option<Vec3> {
        let along = self.normal.dot(d);
        if along.abs() <= RELATIVE_TOLERANCE {
            return None;
        }
        let far = -self.gap / along;
        (far.abs() <= self.cone.slant() * (1.0 + PARAMETER_TOLERANCE))
            .then(|| self.cone.apex.add(d.scale(far)))
    }

    /// The turns of the generators that meet the plane between the rims, as intervals; one of a whole turn is a closed
    /// curve. Empty when the plane goes through the apex.
    fn spans(&self) -> Vec<(f64, f64)> {
        let (sin, cos) = self.cone.half.sin_cos();
        // The plane is `|gap| / |level + swing cos turn|` away along a generator, which is as long as the cone is drawn.
        let (level, swing) = (self.cos * cos, self.sin * sin);
        let least = self.gap.abs() * cos / self.cone.height;
        let mut spans = Vec::new();
        if self.through_apex() {
            return spans;
        }
        if swing <= RELATIVE_TOLERANCE {
            if level.abs() >= least {
                spans.push((-PI, PI));
            }
            return spans;
        }
        let near = (least - level) / swing;
        if near <= -1.0 {
            spans.push((-PI, PI));
        } else if near < 1.0 {
            spans.push((-near.acos(), near.acos()));
        }
        let far = (-least - level) / swing;
        if far >= 1.0 {
            spans.push((-PI, PI));
        } else if far > -1.0 {
            spans.push((far.acos(), TAU - far.acos()));
        }
        spans
    }

    /// The generators that lie in a plane through the apex: none, one or two.
    fn lying(&self) -> Vec<Vec3> {
        let (sin, cos) = self.cone.half.sin_cos();
        let (level, swing) = (self.cos * cos, self.sin * sin);
        if level.abs() > swing * (1.0 + RELATIVE_TOLERANCE) {
            return Vec::new();
        }
        let turn = -level / swing;
        if turn.abs() >= 1.0 - RELATIVE_TOLERANCE {
            return vec![self.generator(if turn < 0.0 { PI } else { 0.0 })];
        }
        vec![self.generator(turn.acos()), self.generator(-turn.acos())]
    }

    /// The part of the curve between the rims, as polylines. A plane through the apex gives one or two generators, or the
    /// apex alone as a run of one point.
    pub fn runs(&self) -> Vec<Vec<Vec3>> {
        let apex = self.cone.apex;
        if self.through_apex() {
            let lines = self.lying();
            if lines.is_empty() {
                return vec![vec![apex]];
            }
            let long = self.cone.slant();
            return lines
                .into_iter()
                .map(|d| vec![apex.sub(d.scale(long)), apex.add(d.scale(long))])
                .collect();
        }
        const DENSE: usize = 720;
        /// How far a drawn piece may be from the curve, as a part of the height of the cone.
        const FLAT: f64 = 5e-4;
        self.spans()
            .into_iter()
            .map(|(from, to)| {
                let all: Vec<Vec3> = (0..=DENSE)
                    .filter_map(|i| {
                        self.meet(self.generator(from + (to - from) * i as f64 / DENSE as f64))
                    })
                    .collect();
                // The turns are even round the axis and not along the curve, so only the points it needs are kept.
                let mut run: Vec<Vec3> = all.first().copied().into_iter().collect();
                let mut last = 0;
                for i in 1..all.len() {
                    let middle = all[(last + i) / 2].sub(all[last]);
                    let bent = all[i]
                        .sub(all[last])
                        .normalized()
                        .map_or(0.0, |d| middle.cross(d).length());
                    if i + 1 == all.len() {
                        run.push(all[i]);
                    } else if bent > FLAT * self.cone.height {
                        last = (i - 1).max(last + 1);
                        run.push(all[last]);
                    }
                }
                run
            })
            .filter(|run| run.len() > 1)
            .collect()
    }

    /// The point of the curve on the generator along `toward`, which need not point along the cone exactly.
    pub fn held(&self, toward: Vec3) -> Option<Vec3> {
        let axis = self.cone.axis;
        let along = toward.dot(axis);
        // The two ways along one line through the apex.
        let toward = if along < 0.0 {
            toward.scale(-1.0)
        } else {
            toward
        };
        let out = toward.sub(axis.scale(along.abs())).normalized()?;
        self.meet(self.cone.generator(out))
    }

    /// The generator of the place on the drawn curve that a viewing ray passes closest to.
    pub fn attach(&self, eye: Vec3, look: Vec3) -> Option<Vec3> {
        const STEPS: usize = 180;
        let off = |turn: f64| {
            self.meet(self.generator(turn)).map_or(f64::INFINITY, |p| {
                let p = p.sub(eye);
                p.sub(look.scale(p.dot(look))).length()
            })
        };
        let mut best = (f64::INFINITY, 0.0, 0.0);
        for (from, to) in self.spans() {
            let step = (to - from) / STEPS as f64;
            for i in 0..=STEPS {
                let turn = from + step * i as f64;
                let far = off(turn);
                if far < best.0 {
                    best = (far, turn, step);
                }
            }
        }
        if best.0.is_infinite() {
            return None;
        }
        // Between its two neighbours the distance has one lowest place, unless the curve ends there.
        let (mut low, mut high) = (best.1 - best.2, best.1 + best.2);
        for _ in 0..60 {
            let third = (high - low) / 3.0;
            if off(low + third) <= off(high - third) {
                high -= third;
            } else {
                low += third;
            }
        }
        let turn = (low + high) / 2.0;
        let turn = if off(turn) <= best.0 { turn } else { best.1 };
        Some(self.generator(turn))
    }

    /// The sphere of Dandelin `index`: 1 always lies between the apex and the plane; 0 is beyond the plane, goes off to
    /// infinity as the curve becomes a parabola and comes back in the other nappe for a hyperbola. `None` for a plane
    /// through the apex, and for a sphere that touches the cone beyond where it is drawn.
    pub fn dandelin(&self, index: u8) -> Option<(Vec3, f64)> {
        let (sin, cos) = self.cone.half.sin_cos();
        let slant = if index == 0 {
            self.cos - sin
        } else {
            self.cos + sin
        };
        if self.through_apex() || slant.abs() <= RELATIVE_TOLERANCE {
            return None;
        }
        let along = -self.gap / slant;
        (along.abs() * cos * cos <= self.cone.height * (1.0 + PARAMETER_TOLERANCE)).then(|| {
            (
                self.cone.apex.add(self.cone.axis.scale(along)),
                along.abs() * sin,
            )
        })
    }
}
