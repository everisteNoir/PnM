//! Round solids: a cylinder, a cone with its base, a frustum of a cone, and what the stretch of a graph `y = f(x)` between
//! two places and the axis Ox makes as it turns about that axis.
//!
//! All of them are one outline turned about an axis, so they are measured, drawn and touched in one way. The outline is
//! a list of stations, straight between them: two for a frustum, which is exact, and as many as a graph needs. The
//! lines that are drawn of a solid depend on where it is seen from: its rims, and where the lines of sight graze it. Each
//! is cut where the solid itself begins to hide it.

use crate::derivative;
use crate::expr::{Env, Expr, Program};
use crate::integral::integrate;
use crate::round_cone::around;
use crate::space::Vec3;
use crate::{MAX_ABS_COORDINATE, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// What the formula of a graph may use: the sliders, and the functions of the document that have a name.
#[derive(Debug, Default, Clone)]
pub(crate) struct Given {
    pub numbers: HashMap<String, f64>,
    pub functions: Rc<Vec<(String, Expr)>>,
}

impl Given {
    pub fn env(&self) -> Env<'_> {
        Env {
            params: self.numbers.iter().map(|(k, v)| (k.as_str(), *v)).collect(),
            functions: self
                .functions
                .iter()
                .map(|(name, body)| (name.as_str(), body))
                .collect(),
            ..Default::default()
        }
    }
}

/// How far the drawn outline may be from the graph, as a part of the size of the solid; and that of the coarser outline
/// of which its faces are made, and of the one that decides what is hidden.
const FLAT: f64 = 1e-4;
const FLAT_FACES: f64 = 4e-3;
const FLAT_COVER: f64 = 4e-4;
/// Cells the graph is first looked at in, how often each may be halved, and most stations there are.
const CELLS: usize = 48;
const MAX_HALVINGS: u32 = 18;
const MAX_STATIONS: usize = 3_000;
/// The turn of the graph within a short piece that is looked at as a possible corner, and that of a corner, in radians.
const BEND: f64 = 0.15;
const CORNER: f64 = 0.05;
/// Faces round the axis, and pieces of a drawn circle.
const SIDES: usize = 60;
const CIRCLE_STEPS: usize = 96;
/// A graph that rises by more than this part of the size of the solid, this steeply, is looked at for a break.
const RISE: f64 = 1e-2;
const SHEER: f64 = 50.0;
/// A slope steeper than this stands upright.
const STEEP: f64 = 1e9;

/// A place of the outline.
#[derive(Debug, Clone, Copy)]
struct Station {
    /// How far along the axis.
    along: f64,
    /// How far from the axis; negative where the graph is below it.
    out: f64,
    /// The slope of the outline before this place and after it.
    before: f64,
    after: f64,
}

impl Station {
    fn is_corner(&self) -> bool {
        (self.after.atan() - self.before.atan()).abs() > CORNER
    }
}

/// The graph that is turned, for what needs its exact value.
#[derive(Debug, Clone)]
struct Graph {
    formula: Expr,
    given: Given,
    /// How far beside a place without a value it is asked for one.
    beside: f64,
}

impl Graph {
    fn program(&self) -> Program {
        self.formula.program(&self.given.env())
    }

    /// The value at `x`; a single place without one, such as 0 of `sin(x)/x`, has the value it runs to.
    fn at(&self, x: f64, graph: &dyn Fn(f64) -> f64) -> f64 {
        let y = graph(x);
        if y.is_finite() {
            return y;
        }
        let [low, high] = [-1.0, 1.0].map(|way| graph(x + way * self.beside));
        let near = (low - high).abs() <= PARAMETER_TOLERANCE.sqrt() * low.abs().max(1.0);
        if near {
            0.5 * (low + high)
        } else {
            f64::NAN
        }
    }
}

/// A place in terms of the solid: along its axis, away from it, and round it.
#[derive(Clone, Copy)]
struct Local {
    along: f64,
    y: f64,
    z: f64,
}

/// A line that is drawn of a solid, and whether the solid itself hides it.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeRun {
    pub hidden: bool,
    pub points: Vec<Vec3>,
}

#[derive(Debug, Clone)]
pub(crate) struct Turned {
    origin: Vec3,
    axis: Vec3,
    /// Where a turn starts and where it is after a quarter, at right angles to the axis.
    u: Vec3,
    v: Vec3,
    outline: Vec<Station>,
    /// Stations of the outline that its faces go through, and those that decide what is hidden.
    faces: Vec<usize>,
    cover: Vec<usize>,
    /// How far it is turned, in radians: `TAU` for a whole turn.
    sweep: f64,
    /// How deep a line of sight has to go into the solid for the solid to hide what is behind.
    slack: f64,
    graph: Option<Graph>,
}

impl Turned {
    /// The solid between a circle of the radius `first` about `from` and one of the radius `second` about `to`.
    pub fn frustum(from: Vec3, to: Vec3, first: f64, second: f64) -> Result<Self, String> {
        let along = to.sub(from);
        let Some(axis) = along.normalized() else {
            return Err("the axis needs two different points".into());
        };
        let bad = |r: f64| !(0.0..=MAX_ABS_COORDINATE).contains(&r);
        if bad(first) || bad(second) || first + second <= 0.0 {
            return Err("a radius has to be a positive number".into());
        }
        let height = along.length();
        let slope = (second - first) / height;
        let (u, v) = around(axis);
        let at = |along: f64, out: f64| Station {
            along,
            out,
            before: slope,
            after: slope,
        };
        Ok(Self {
            origin: from,
            axis,
            u,
            v,
            outline: vec![at(0.0, first), at(height, second)],
            faces: vec![0, 1],
            cover: vec![0, 1],
            sweep: TAU,
            slack: PARAMETER_TOLERANCE * height.max(first).max(second),
            graph: None,
        })
    }

    /// What the graph of `formula` between `from` and `to` makes as it turns by `degrees` about Ox. The error says why there
    /// is no such solid.
    pub fn graph(
        formula: Expr,
        given: &Given,
        from: f64,
        to: f64,
        degrees: f64,
    ) -> Result<Self, String> {
        let (from, to) = (from.min(to), from.max(to));
        let long = to - from;
        if !(long > 0.0 && from.abs() <= MAX_ABS_COORDINATE && to.abs() <= MAX_ABS_COORDINATE) {
            return Err("it needs two different ends".into());
        }
        if !(0.0..=360.0).contains(&degrees) {
            return Err("it turns by 0° to 360°".into());
        }
        let graph = Graph {
            formula,
            given: given.clone(),
            beside: PARAMETER_TOLERANCE * long.max(from.abs()).max(to.abs()),
        };
        let outline = stations(&graph, from, to)?;
        let wide = outline.iter().map(|s| s.out.abs()).fold(0.0, f64::max);
        if wide <= RELATIVE_TOLERANCE * long {
            return Err("the graph lies on the axis there".into());
        }
        let size = long.max(wide);
        Ok(Self {
            origin: Vec3::new(0.0, 0.0, 0.0),
            axis: Vec3::new(1.0, 0.0, 0.0),
            u: Vec3::new(0.0, 1.0, 0.0),
            v: Vec3::new(0.0, 0.0, 1.0),
            faces: thinned(&outline, FLAT_FACES * size),
            cover: thinned(&outline, FLAT_COVER * size),
            outline,
            sweep: if degrees >= 360.0 {
                TAU
            } else {
                degrees.to_radians()
            },
            slack: 1.5 * FLAT_COVER * size,
            graph: Some(graph),
        })
    }

    fn whole(&self) -> bool {
        self.sweep >= TAU
    }

    fn ends(&self) -> (Station, Station) {
        (self.outline[0], self.outline[self.outline.len() - 1])
    }

    pub fn volume(&self) -> Option<f64> {
        let (a, b) = self.ends();
        let Some(graph) = &self.graph else {
            let square = a.out * a.out + a.out * b.out + b.out * b.out;
            return Some(PI * (b.along - a.along) * square / 3.0);
        };
        let program = graph.program();
        let height = program.graph(0.0);
        let square = |x: f64| height(x).powi(2);
        Some(0.5 * self.sweep * integrate(&square, a.along, b.along)?)
    }

    /// The area of what the outline itself sweeps, without the flat ends.
    pub fn lateral(&self) -> Option<f64> {
        let (a, b) = self.ends();
        let Some(graph) = &self.graph else {
            return Some(PI * (a.out + b.out) * (b.along - a.along).hypot(b.out - a.out));
        };
        let program = graph.program();
        let height = program.graph(0.0);
        let band = |x: f64| {
            let slope = derivative::slope_of(&program, x).unwrap_or(f64::NAN);
            height(x).abs() * slope.hypot(1.0)
        };
        Some(self.sweep * integrate(&band, a.along, b.along)?)
    }

    /// The area of all of its surface.
    pub fn area(&self) -> Option<f64> {
        let (a, b) = self.ends();
        let ends = 0.5 * self.sweep * (a.out * a.out + b.out * b.out);
        let cuts = match &self.graph {
            Some(graph) if !self.whole() => {
                let program = graph.program();
                let height = program.graph(0.0);
                2.0 * integrate(&|x| height(x).abs(), a.along, b.along)?
            }
            _ => 0.0,
        };
        Some(self.lateral()? + ends + cuts)
    }

    /// A place inside, for a label.
    pub fn middle(&self) -> Vec3 {
        let (a, b) = self.ends();
        self.origin.add(self.axis.scale(0.5 * (a.along + b.along)))
    }

    pub fn is_valid(&self) -> bool {
        self.origin.is_valid()
            && self
                .outline
                .iter()
                .all(|s| s.along.abs() + s.out.abs() <= MAX_ABS_COORDINATE)
    }

    fn place(&self, along: f64, out: f64, turn: f64) -> Vec3 {
        let (sin, cos) = turn.sin_cos();
        self.origin
            .add(self.axis.scale(along))
            .add(self.u.scale(out * cos))
            .add(self.v.scale(out * sin))
    }

    fn local(&self, p: Vec3) -> Local {
        let p = p.sub(self.origin);
        Local {
            along: p.dot(self.axis),
            y: p.dot(self.u),
            z: p.dot(self.v),
        }
    }

    /// The surface as flat pieces with at most eight corners, which go round anticlockwise seen from outside.
    pub fn pieces(&self) -> Vec<Vec<Vec3>> {
        let sides = ((SIDES as f64 * self.sweep / TAU).ceil() as usize).max(1);
        let turn = |i: usize| self.sweep * i as f64 / sides as f64;
        let mut out = Vec::new();
        // One of the four corners of a band may be two of them on the axis.
        let mut push = |ring: Vec<Vec3>, away: Vec3| {
            let mut ring = ring;
            ring.dedup_by(|a, b| a.sub(*b).length() <= RELATIVE_TOLERANCE);
            if ring.len() < 3 {
                return;
            }
            let normal = (1..ring.len() - 1).fold(Vec3::new(0.0, 0.0, 0.0), |sum, i| {
                sum.add(ring[i].sub(ring[0]).cross(ring[i + 1].sub(ring[0])))
            });
            if normal.dot(away) < 0.0 {
                ring.reverse();
            }
            out.push(ring);
        };
        let round = |turn: f64| self.u.scale(turn.cos()).add(self.v.scale(turn.sin()));
        for pair in self.faces.windows(2) {
            let (a, b) = (self.outline[pair[0]], self.outline[pair[1]]);
            let sign = if a.out + b.out < 0.0 { -1.0 } else { 1.0 };
            let slope = (b.out - a.out) / (b.along - a.along);
            if self.sweep > 0.0 {
                for i in 0..sides {
                    let (from, to) = (turn(i), turn(i + 1));
                    let away = round(0.5 * (from + to)).sub(self.axis.scale(slope));
                    push(
                        vec![
                            self.place(a.along, a.out, from),
                            self.place(b.along, b.out, from),
                            self.place(b.along, b.out, to),
                            self.place(a.along, a.out, to),
                        ],
                        away.scale(sign),
                    );
                }
            }
            if !self.whole() {
                for (cut, way) in [(0.0, -1.0), (self.sweep, 1.0)] {
                    let across = round(cut + 0.5 * PI).scale(way * sign);
                    push(
                        vec![
                            self.place(a.along, 0.0, cut),
                            self.place(b.along, 0.0, cut),
                            self.place(b.along, b.out, cut),
                            self.place(a.along, a.out, cut),
                        ],
                        across,
                    );
                }
            }
        }
        let (first, last) = self.ends();
        for (end, way) in [(first, -1.0), (last, 1.0)] {
            // Wedges of the end from its centre, six steps of the rim each.
            for start in (0..sides).step_by(6) {
                let mut ring = vec![self.place(end.along, 0.0, 0.0)];
                ring.extend(
                    (start..=(start + 6).min(sides))
                        .map(|i| self.place(end.along, end.out, turn(i))),
                );
                push(ring, self.axis.scale(way));
            }
        }
        out
    }

    /// A whole or a partial circle round the axis.
    fn ring(&self, at: Station) -> Vec<Vec3> {
        let steps = ((CIRCLE_STEPS as f64 * self.sweep / TAU).ceil() as usize).max(2);
        (0..=steps)
            .map(|i| self.place(at.along, at.out, self.sweep * i as f64 / steps as f64))
            .collect()
    }

    /// The lines that are there from wherever it is seen: its rims, the corners of the outline, and the edges of a part of a
    /// turn.
    pub fn rims(&self) -> Vec<Vec<Vec3>> {
        let last = self.outline.len() - 1;
        let mut runs: Vec<Vec<Vec3>> = Vec::new();
        for (i, station) in self.outline.iter().enumerate() {
            let shown = i == 0 || i == last || station.is_corner();
            if shown && station.out != 0.0 && self.sweep > 0.0 {
                runs.push(self.ring(*station));
            }
        }
        if !self.whole() {
            let (a, b) = self.ends();
            let axis = [a, b].map(|end| self.place(end.along, 0.0, 0.0));
            runs.push(axis.to_vec());
            let cuts = if self.sweep > 0.0 { 2 } else { 1 };
            for cut in [0.0, self.sweep].into_iter().take(cuts) {
                runs.push(
                    self.outline
                        .iter()
                        .map(|s| self.place(s.along, s.out, cut))
                        .collect(),
                );
                for end in [a, b].into_iter().filter(|end| end.out != 0.0) {
                    runs.push(vec![
                        self.place(end.along, 0.0, cut),
                        self.place(end.along, end.out, cut),
                    ]);
                }
            }
        }
        runs
    }

    /// Where the lines of sight from `eye` graze the surface.
    fn grazed(&self, eye: Vec3) -> Vec<Vec<Vec3>> {
        if self.sweep <= 0.0 {
            return Vec::new();
        }
        let eye = self.local(eye);
        let far = eye.y.hypot(eye.z);
        if far <= RELATIVE_TOLERANCE {
            return Vec::new();
        }
        let toward = eye.z.atan2(eye.y);
        // Along the outline: a place, how far out it is, and the cosine of the turn from the eye to where it is grazed.
        let mut places: Vec<(f64, f64, f64)> = Vec::new();
        for (i, s) in self.outline.iter().enumerate() {
            let mut add = |slope: f64| {
                let cos = (s.out + slope.clamp(-STEEP, STEEP) * (eye.along - s.along)) / far;
                places.push((s.along, s.out, cos));
            };
            if i > 0 {
                add(s.before);
            }
            if i + 1 < self.outline.len() && (i == 0 || s.is_corner()) {
                add(s.after);
            }
        }
        // Between two places, one of which is not grazed, the two lines meet; they come together ever faster there.
        let mut parts: Vec<Vec<(f64, f64, f64)>> = Vec::new();
        let mut part: Vec<(f64, f64, f64)> = Vec::new();
        let between = |a: (f64, f64, f64), b: (f64, f64, f64), t: f64| {
            (
                a.0 + (b.0 - a.0) * t,
                a.1 + (b.1 - a.1) * t,
                a.2 + (b.2 - a.2) * t,
            )
        };
        const NEAR: usize = 5;
        for pair in 0..places.len() {
            let here = places[pair];
            if here.2.abs() <= 1.0 {
                part.push(here);
            }
            let Some(next) = places.get(pair + 1).copied() else {
                break;
            };
            let limit = if here.2.abs() > next.2.abs() {
                here.2.signum()
            } else {
                next.2.signum()
            };
            let meet = (limit - here.2) / (next.2 - here.2);
            match (here.2.abs() <= 1.0, next.2.abs() <= 1.0) {
                (true, false) => {
                    part.extend(
                        (1..=NEAR)
                            .rev()
                            .map(|k| (k as f64 - 1.0) / NEAR as f64)
                            .map(|k| between(here, next, meet * (1.0 - k * k))),
                    );
                    parts.push(std::mem::take(&mut part));
                }
                (false, true) => part.extend(
                    (0..NEAR)
                        .map(|k| k as f64 / NEAR as f64)
                        .map(|k| between(here, next, meet + (1.0 - meet) * k * k)),
                ),
                _ => {}
            }
        }
        parts.push(part);
        let mut runs = Vec::new();
        for part in parts {
            for side in [-1.0, 1.0] {
                let mut run: Vec<Vec3> = Vec::new();
                let mut last: Option<(f64, f64, f64)> = None;
                for (along, out, cos) in &part {
                    let turn = (toward + side * cos.clamp(-1.0, 1.0).acos()).rem_euclid(TAU);
                    let here = (*along, *out, turn);
                    let inside = |turn: f64| self.whole() || turn <= self.sweep;
                    // The line runs over an edge of a part of a turn: it is cut there.
                    if let Some(last) = last.filter(|l| inside(l.2) != inside(turn)) {
                        let edge = [self.sweep, 0.0, TAU]
                            .into_iter()
                            .find(|e| (last.2 - e) * (turn - e) <= 0.0)
                            .filter(|_| (last.2 - turn).abs() < PI);
                        if let Some(edge) = edge {
                            let cut = between(last, here, (edge - last.2) / (turn - last.2));
                            run.push(self.place(cut.0, cut.1, edge));
                        }
                    }
                    if inside(turn) {
                        run.push(self.place(*along, *out, turn));
                    } else if run.len() > 1 {
                        runs.push(std::mem::take(&mut run));
                    } else {
                        run.clear();
                    }
                    last = Some(here);
                }
                if run.len() > 1 {
                    runs.push(run);
                }
            }
        }
        runs
    }

    /// All the lines that are drawn of it as it is seen from `eye`, each cut where the solid itself hides it.
    pub fn edges(&self, eye: Vec3) -> Vec<EdgeRun> {
        const STRAIGHT: usize = 24;
        const HALVINGS: usize = 14;
        let from = self.local(eye);
        let mix = |a: Vec3, b: Vec3, t: f64| a.scale(1.0 - t).add(b.scale(t));
        let mut out = Vec::new();
        for run in self.rims().into_iter().chain(self.grazed(eye)) {
            let straight = run.len() == 2;
            let points: Vec<Vec3> = if straight {
                (0..=STRAIGHT)
                    .map(|i| mix(run[0], run[1], i as f64 / STRAIGHT as f64))
                    .collect()
            } else {
                run
            };
            let hidden: Vec<bool> = points.iter().map(|p| self.covers(from, *p)).collect();
            let mut piece = EdgeRun {
                hidden: hidden[0],
                points: vec![points[0]],
            };
            for i in 1..points.len() {
                if hidden[i] != hidden[i - 1] {
                    let (mut low, mut high) = (0.0, 1.0);
                    for _ in 0..HALVINGS {
                        let t = 0.5 * (low + high);
                        if self.covers(from, mix(points[i - 1], points[i], t)) == hidden[i - 1] {
                            low = t;
                        } else {
                            high = t;
                        }
                    }
                    let cut = mix(points[i - 1], points[i], 0.5 * (low + high));
                    piece.points.push(cut);
                    out.push(std::mem::replace(
                        &mut piece,
                        EdgeRun {
                            hidden: hidden[i],
                            points: vec![cut],
                        },
                    ));
                }
                if !straight || i + 1 == points.len() {
                    piece.points.push(points[i]);
                }
            }
            out.push(piece);
        }
        out.retain(|run| {
            run.points.len() > 1 && run.points.windows(2).any(|w| w[0].sub(w[1]).length() > 0.0)
        });
        out
    }

    /// The stretches of `from + s (to - from)`, `s` from 0 to 1, whose turn lies in the solid, for the side of the graph
    /// `sign`.
    fn within_turn(&self, from: Local, to: Local, sign: f64) -> [Option<(f64, f64)>; 2] {
        if self.whole() {
            return [Some((0.0, 1.0)), None];
        }
        let (sin, cos) = self.sweep.sin_cos();
        // On the inner side of each of the two cuts, by more than the slack.
        let side = |y: f64, z: f64| {
            let above = |p: Local| sign * (y * p.y + z * p.z) - self.slack;
            let (a, b) = (above(from), above(to));
            if a <= 0.0 && b <= 0.0 {
                None
            } else if a > 0.0 && b > 0.0 {
                Some((0.0, 1.0))
            } else {
                let cross = a / (a - b);
                Some(if a > 0.0 { (0.0, cross) } else { (cross, 1.0) })
            }
        };
        let (first, second) = (side(0.0, 1.0), side(sin, -cos));
        if self.sweep <= PI {
            let both = first.zip(second).map(|(a, b)| (a.0.max(b.0), a.1.min(b.1)));
            [both.filter(|(low, high)| low < high), None]
        } else {
            [first, second]
        }
    }

    /// Whether the solid hides the place `p` from `eye`: the line of sight goes into it on the way.
    fn covers(&self, eye: Local, p: Vec3) -> bool {
        // Counted from the place back to the eye, which may be very far away: so its digits are not lost.
        let p = self.local(p);
        let step = (eye.along - p.along, eye.y - p.y, eye.z - p.z);
        let (a, b, c) = (
            step.1 * step.1 + step.2 * step.2,
            p.y * step.1 + p.z * step.2,
            p.y * p.y + p.z * p.z,
        );
        let turns = [-1.0, 1.0].map(|sign| self.within_turn(p, eye, sign));
        let last = self.cover.len() - 2;
        for (i, pair) in self.cover.windows(2).enumerate() {
            let (from, to) = (self.outline[pair[0]], self.outline[pair[1]]);
            // Not through the flat ends themselves.
            let low = from.along + if i == 0 { self.slack } else { 0.0 };
            let high = to.along - if i == last { self.slack } else { 0.0 };
            let (mut enter, mut leave) = (0.0, 1.0);
            if step.0.abs() <= RELATIVE_TOLERANCE * a.sqrt() {
                if p.along <= low || p.along >= high {
                    continue;
                }
            } else {
                let (s, t) = ((low - p.along) / step.0, (high - p.along) / step.0);
                enter = s.min(t).max(0.0);
                leave = s.max(t).min(1.0);
            }
            if enter >= leave {
                continue;
            }
            let sign = if from.out + to.out < 0.0 { -1.0 } else { 1.0 };
            let slope = sign * (to.out - from.out) / (to.along - from.along);
            // The radius along the line of sight, and how much deeper than the surface the line is there.
            let (start, grow) = (
                sign * from.out + slope * (p.along - from.along),
                slope * step.0,
            );
            let deep = |s: f64| start + grow * s - (a * s * s + 2.0 * b * s + c).max(0.0).sqrt();
            // That is deepest at one place, unless it only grows.
            let steep = a - grow * grow;
            let best = if a > 0.0 && steep > 0.0 {
                -b / a + grow * (c - b * b / a).max(0.0).sqrt() / (a * steep).sqrt()
            } else if grow > 0.0 {
                1.0
            } else {
                0.0
            };
            for (from, to) in turns[usize::from(sign > 0.0)].iter().flatten() {
                let (from, to) = (from.max(enter), to.min(leave));
                if from < to && deep(best.clamp(from, to)) > self.slack {
                    return true;
                }
            }
        }
        false
    }

    /// The radius of the outline at a place along the axis.
    fn out_at(&self, along: f64) -> Option<f64> {
        let (a, b) = self.ends();
        let out = match &self.graph {
            Some(graph) => graph.at(along, &graph.program().graph(0.0)),
            None => a.out + (b.out - a.out) * (along - a.along) / (b.along - a.along),
        };
        out.is_finite().then_some(out)
    }

    /// Where a point held on the surface is. `at` says how far along the axis (0 to 1), at which turn, and how far out as a part
    /// of the radius there, which is less than 1 only on a flat face.
    pub fn held(&self, at: Vec3) -> Option<Vec3> {
        let (a, b) = self.ends();
        let along = a.along + (b.along - a.along) * at.x.clamp(0.0, 1.0);
        let turn = if self.whole() {
            at.y
        } else {
            at.y.clamp(0.0, self.sweep)
        };
        Some(self.place(along, self.out_at(along)? * at.z.clamp(0.0, 1.0), turn))
    }

    /// Says a place of the surface in the terms of [`Self::held`].
    fn hold(&self, p: Vec3) -> Option<Vec3> {
        let p = self.local(p);
        let (a, b) = self.ends();
        let part = ((p.along - a.along) / (b.along - a.along)).clamp(0.0, 1.0);
        let along = a.along + (b.along - a.along) * part;
        let radius = self.out_at(along)?;
        let (sign, far) = (
            if radius < 0.0 { -1.0 } else { 1.0 },
            p.y.hypot(p.z) / radius.abs(),
        );
        let mut turn = (sign * p.z).atan2(sign * p.y).rem_euclid(TAU);
        if turn > self.sweep {
            turn = if turn - self.sweep < TAU - turn {
                self.sweep
            } else {
                0.0
            };
        }
        let near = PARAMETER_TOLERANCE.sqrt();
        let flat = part <= near
            || part >= 1.0 - near
            || (!self.whole() && (turn <= near || turn >= self.sweep - near));
        let out = if flat && far.is_finite() { far } else { 1.0 };
        Some(Vec3::new(part, turn, out.min(1.0)))
    }

    /// The place on the surface that the ray from `eye` along the unit vector `look` meets first, else the one of its lines it
    /// passes closest to, in the terms of [`Self::held`].
    pub fn attach(&self, eye: Vec3, look: Vec3) -> Option<Vec3> {
        let (from, to) = (self.local(eye), self.local(eye.add(look)));
        let step = (to.along - from.along, to.y - from.y, to.z - from.z);
        let mut first = f64::INFINITY;
        let mut hit = |s: f64, fits: &dyn Fn(Local) -> bool| {
            let p = Local {
                along: from.along + s * step.0,
                y: from.y + s * step.1,
                z: from.z + s * step.2,
            };
            if s > 0.0 && s < first && fits(p) {
                first = s;
            }
        };
        let turned = |p: Local, sign: f64| {
            self.whole() || (sign * p.z).atan2(sign * p.y).rem_euclid(TAU) <= self.sweep
        };
        for pair in self.cover.windows(2) {
            let (a, b) = (self.outline[pair[0]], self.outline[pair[1]]);
            let sign = if a.out + b.out < 0.0 { -1.0 } else { 1.0 };
            let slope = (b.out - a.out) / (b.along - a.along);
            // The distance from the axis is the radius: a quadratic equation.
            let (start, grow) = (a.out + slope * (from.along - a.along), slope * step.0);
            let (p, q, r) = (
                step.1 * step.1 + step.2 * step.2 - grow * grow,
                from.y * step.1 + from.z * step.2 - start * grow,
                from.y * from.y + from.z * from.z - start * start,
            );
            let root = q * q - p * r;
            let on = |p: Local| p.along >= a.along && p.along <= b.along && turned(p, sign);
            if root >= 0.0 && p != 0.0 {
                hit((-q - root.sqrt()) / p, &on);
                hit((-q + root.sqrt()) / p, &on);
            }
            // The flat faces of a part of a turn.
            if !self.whole() {
                for cut in [0.0, self.sweep] {
                    let (sin, cos) = cut.sin_cos();
                    let (off, way) = (cos * from.z - sin * from.y, cos * step.2 - sin * step.1);
                    if way != 0.0 {
                        hit(-off / way, &|p| {
                            let out = sign * (cos * p.y + sin * p.z);
                            let edge = sign * (a.out + slope * (p.along - a.along));
                            p.along >= a.along && p.along <= b.along && out >= 0.0 && out <= edge
                        });
                    }
                }
            }
        }
        let (a, b) = self.ends();
        for end in [a, b] {
            let sign = if end.out < 0.0 { -1.0 } else { 1.0 };
            if step.0 != 0.0 {
                hit((end.along - from.along) / step.0, &|p| {
                    p.y.hypot(p.z) <= end.out.abs() && turned(p, sign)
                });
            }
        }
        if first.is_finite() {
            return self.hold(eye.add(look.scale(first)));
        }
        let off = |p: &Vec3| {
            let p = p.sub(eye);
            p.sub(look.scale(p.dot(look))).length()
        };
        let lines = self.edges(eye);
        let near = lines
            .iter()
            .filter(|run| !run.hidden)
            .flat_map(|run| {
                run.points.windows(2).map(|w| {
                    // The nearest place of a piece to the ray, from the distances of its ends.
                    let (a, b) = (off(&w[0]), off(&w[1]));
                    let way = w[1].sub(w[0]);
                    let flat = way.sub(look.scale(way.dot(look)));
                    let from = w[0].sub(eye);
                    let from = from.sub(look.scale(from.dot(look)));
                    let square = flat.dot(flat);
                    let t = if square > 0.0 {
                        (-from.dot(flat) / square).clamp(0.0, 1.0)
                    } else if a <= b {
                        0.0
                    } else {
                        1.0
                    };
                    w[0].add(way.scale(t))
                })
            })
            .min_by(|p, q| off(p).total_cmp(&off(q)))?;
        self.hold(near)
    }
}

/// The stations of the outline that a polyline within `flat` of all of them goes through.
fn thinned(outline: &[Station], flat: f64) -> Vec<usize> {
    let mut kept = vec![0];
    let mut last = 0;
    for i in 2..outline.len() {
        let (a, b) = (outline[last], outline[i]);
        let slope = (b.out - a.out) / (b.along - a.along);
        let bent = outline[last + 1..i]
            .iter()
            .any(|s| (s.out - a.out - slope * (s.along - a.along)).abs() / slope.hypot(1.0) > flat);
        let must = outline[i - 1].is_corner() || outline[i - 1].out == 0.0;
        if bent || must {
            last = i - 1;
            kept.push(last);
        }
    }
    kept.push(outline.len() - 1);
    kept
}

/// Looks at the graph from `from` to `to` closely enough to draw it, or says what is wrong with it.
fn stations(graph: &Graph, from: f64, to: f64) -> Result<Vec<Station>, String> {
    let program = graph.program();
    let height = program.graph(0.0);
    let place = |x: f64| crate::solid::label_number(x);
    let at = |x: f64| {
        let y = graph.at(x, &height);
        if y.is_finite() && y.abs() <= MAX_ABS_COORDINATE {
            Ok((x, y))
        } else {
            Err(format!("the function has no value at x = {}", place(x)))
        }
    };
    let first: Vec<(f64, f64)> = (0..=CELLS)
        .map(|i| at(from + (to - from) * i as f64 / CELLS as f64))
        .collect::<Result<_, _>>()?;
    let wide = first.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
    let size = (to - from).max(wide);
    let flat = FLAT * size;
    let mut points = vec![first[0]];
    for pair in first.windows(2) {
        // Depth first, so the places come in order.
        let mut waiting = vec![(pair[0], pair[1], 0)];
        while let Some((a, b, depth)) = waiting.pop() {
            let middle = at(0.5 * (a.0 + b.0))?;
            // Off the middle as well, as a wave may cross its chord there.
            let beside = at(a.0 + 0.3 * (b.0 - a.0))?;
            let chord = |x: f64| a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0);
            let long = ((b.1 - a.1) / (b.0 - a.0)).hypot(1.0);
            let bent = |p: (f64, f64)| (p.1 - chord(p.0)).abs() / long > flat;
            let steep = (b.1 - a.1).abs() > RISE * size && long > SHEER;
            if (bent(middle) || bent(beside) || steep)
                && depth < MAX_HALVINGS
                && points.len() < MAX_STATIONS
            {
                waiting.push((middle, b, depth + 1));
                waiting.push((a, middle, depth + 1));
                continue;
            }
            if steep && depth >= MAX_HALVINGS {
                // It rises over next to nothing: a graph that is only steep comes closer when looked at closely.
                let (mut a, mut b) = (a, b);
                while (b.1 - a.1).abs() > flat {
                    let x = 0.5 * (a.0 + b.0);
                    if x <= a.0 || x >= b.0 {
                        let x = place(x);
                        return Err(format!("the graph is broken at x = {x}"));
                    }
                    let middle = at(x)?;
                    if (middle.1 - a.1).abs() > (b.1 - middle.1).abs() {
                        b = middle;
                    } else {
                        a = middle;
                    }
                }
            }
            points.push(b);
        }
    }
    let slopes = |x: f64| {
        let [before, after] = derivative::sides(&program, x);
        let (before, after) = (before.or(after), after.or(before));
        [before, after].map(|s| s.unwrap_or(0.0).clamp(-STEEP, STEEP))
    };
    let station = |(along, out): (f64, f64)| {
        let [before, after] = slopes(along);
        Station {
            along,
            out,
            before,
            after,
        }
    };
    let mut stations: Vec<Station> = Vec::with_capacity(points.len());
    for (i, point) in points.iter().enumerate() {
        let mut here = station(*point);
        // Only one side of an end belongs to the solid.
        if i == 0 {
            here.before = here.after;
        } else if i + 1 == points.len() {
            here.after = here.before;
        }
        if let Some(last) = stations.last().copied() {
            // A corner lies between two places where the graph runs in quite different directions.
            if (here.before.atan() - last.after.atan()).abs() > BEND {
                let (mut low, mut high) = (last, here);
                for _ in 0..60 {
                    let x = 0.5 * (low.along + high.along);
                    if x <= low.along || x >= high.along {
                        break;
                    }
                    let middle = station(at(x)?);
                    if middle.is_corner() {
                        (low, high) = (middle, middle);
                        break;
                    }
                    if (middle.before.atan() - low.after.atan()).abs()
                        > (high.before.atan() - middle.after.atan()).abs()
                    {
                        high = middle;
                    } else {
                        low = middle;
                    }
                }
                let (before, after) = if low.along == high.along {
                    (low.before, low.after)
                } else {
                    (low.after, high.before)
                };
                let corner = Station {
                    before,
                    after,
                    ..low
                };
                let apart = corner.along > last.along && corner.along < here.along;
                if corner.is_corner() && apart {
                    stations.push(corner);
                }
            }
            // Where the graph goes through the axis there is a station on it.
            let last = stations[stations.len() - 1];
            if last.out * here.out < 0.0 {
                let (mut low, mut high) = (last.along, here.along);
                for _ in 0..60 {
                    let x = 0.5 * (low + high);
                    if at(x)?.1 * last.out > 0.0 {
                        low = x;
                    } else {
                        high = x;
                    }
                }
                let zero = Station {
                    out: 0.0,
                    ..station((0.5 * (low + high), 0.0))
                };
                if zero.along > last.along && zero.along < here.along {
                    stations.push(zero);
                }
            }
        }
        stations.push(here);
    }
    Ok(stations)
}
