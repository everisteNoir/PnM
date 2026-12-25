//! Curves given by an equation in x and y, and the regions given by inequalities.
//!
//! An inequality is kept as an [`ObjectKind::Implicit`], as an equation is. All those that are shown make one system,
//! and what they have in common is its region. A linear inequality cuts the frame exactly; any other is followed on a
//! grid of cells, which gives closed outlines to fill as well as the curve itself.

use std::collections::HashMap;

use crate::export::clip_parameters;
use crate::expr::{self, Env, Expr, Op, Program, Relation, Scratch};
use crate::{
    dot, unit, Construction, GeometryError, ObjectId, ObjectKind, Vec2, MAX_ABS_COORDINATE,
    RELATIVE_TOLERANCE,
};

/// How often the stretch between two nodes of the grid is halved to find where a curve crosses it.
const HALVINGS: usize = 8;
/// Across a true crossing the values come together as the stretch shrinks. If this much of their difference is left,
/// there is a jump or a pole, and no curve.
const JUMP: f64 = 0.25;

/// How far beside a place the slope of an equation is measured (times the size of the place).
const BESIDE: f64 = 1e-6;
/// The most steps onto a curve, or along it, before the walk is given up.
const STEPS: usize = 60;
/// Places looked at to each side of a point for a curve that passes near it, and how many crossings are followed.
const PLACES: i32 = 14;
const FOLLOWED: usize = 8;

/// Crosses stand this many gaps of the hatching apart, and reach a third of a gap to every side.
const CROSS_STEP: f64 = 3.0;
pub(crate) const CROSS_REACH: f64 = 1.0 / 3.0;
/// The most gaps that fit along two sides of the frame together.
const MOST_GAPS: f64 = 2_000.0;

/// How the solutions of a system are told from the rest: strokes through what the inequalities have in common, and
/// the middles of small crosses on what is left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RegionTexture {
    pub hatching: Vec<[Vec2; 2]>,
    pub crosses: Vec<Vec2>,
}

/// Where the line through `origin` along the unit vector `along` crosses the outlines, in order. Between the first and
/// the second it is inside, as between the third and the fourth.
fn crossed(rings: &[Vec<Vec2>], origin: Vec2, along: Vec2) -> Vec<f64> {
    let side = |p: Vec2| along.x * (p.y - origin.y) - along.y * (p.x - origin.x);
    let mut at = Vec::new();
    for ring in rings {
        for (i, q) in ring.iter().enumerate() {
            let p = ring[(i + ring.len() - 1) % ring.len()];
            let (s, t) = (side(p), side(*q));
            if (s > 0.0) != (t > 0.0) {
                let d = p + (*q - p) * (s / (s - t)) - origin;
                at.push(d.x * along.x + d.y * along.y);
            }
        }
    }
    at.sort_by(f64::total_cmp);
    at
}

/// The strokes and crosses for what `rings` enclose within a frame. Both hang on the origin, so they stay where they
/// are when the frame moves.
fn texture(rings: &[Vec<Vec2>], (min, max): (Vec2, Vec2), gap: f64) -> RegionTexture {
    let mut texture = RegionTexture::default();
    let along = Vec2::new(1.0, 1.0) * std::f64::consts::FRAC_1_SQRT_2;
    let apart = gap * std::f64::consts::SQRT_2;
    let least = (max - min).length() * RELATIVE_TOLERANCE;
    let steps = move |from: f64, to: f64, step: f64| {
        ((from / step).ceil() as i64..=(to / step).floor() as i64)
            .map(move |k| (k, k as f64 * step))
    };
    for (_, x) in steps(min.x - max.y, max.x - min.y, apart) {
        let origin = Vec2::new(x, 0.0);
        texture.hatching.extend(
            crossed(rings, origin, along)
                .as_chunks::<2>()
                .0
                .iter()
                // Where the edge of a hole lies on the border, there is nothing between the two.
                .filter(|ends| ends[1] - ends[0] > least)
                .map(|ends| [origin + along * ends[0], origin + along * ends[1]]),
        );
    }
    let step = gap * CROSS_STEP;
    // A cross keeps clear of the border.
    let clear = gap * CROSS_REACH * 2.0;
    // The rows, and the places along them, pass by the axes: borders often lie there.
    let half = step / 2.0;
    for (row, y) in steps(min.y - half, max.y - half, step) {
        let y = y + half;
        let level = |y: f64| crossed(rings, Vec2::new(0.0, y), Vec2::new(1.0, 0.0));
        let near = [y - clear, y, y + clear].map(level);
        let shift = half * if row % 2 == 0 { 0.5 } else { 1.5 };
        for (_, x) in steps(min.x - shift, max.x - shift, step) {
            let x = x + shift;
            let out = near.iter().all(|at| {
                let left = at.partition_point(|t| *t < x - clear);
                left % 2 == 0 && left == at.partition_point(|t| *t < x + clear)
            });
            if out {
                texture.crosses.push(Vec2::new(x, y));
            }
        }
    }
    texture
}

/// `a x + b y + c`, which is 0 on the border of a linear inequality and negative inside.
pub(crate) type Linear = [f64; 3];

/// A formula in x and y with the names it uses.
struct Side {
    formula: Expr,
    relation: Relation,
    earlier: Vec<(String, Expr)>,
    /// What the objects the equation names measure now, each under the name it has in the formula.
    values: Vec<(String, f64)>,
}

impl Side {
    /// Whether something in the formula is not defined now.
    fn says_nothing(&self) -> bool {
        matches!(self.formula, Expr::Number(v) if v.is_nan())
    }
}

/// A formula that is asked for many values.
struct Field<'a> {
    formula: &'a Expr,
    relation: Relation,
    env: Env<'a>,
    program: Option<Program>,
    scratch: Scratch,
}

impl Field<'_> {
    /// The value at `p` (NaN where it is undefined) and whether the relation holds there. For an equation, that is
    /// one side of its curve.
    fn at(&mut self, p: Vec2) -> (f64, bool) {
        let value = match &self.program {
            Some(program) => program.eval(p.x, p.y, &mut self.scratch),
            None => {
                self.env.y = p.y;
                self.formula.eval_in(p.x, &self.env)
            }
        };
        self.told(value)
    }

    fn told(&self, value: f64) -> (f64, bool) {
        let value = if value.is_finite() { value } else { f64::NAN };
        (
            value,
            value < 0.0 || value == 0.0 && self.relation == Relation::AtMost,
        )
    }

    fn value(&mut self, p: Vec2) -> f64 {
        self.at(p).0
    }

    /// Which way the value grows at `p`, and how fast.
    fn slope(&mut self, p: Vec2) -> Vec2 {
        let h = BESIDE * p.length().max(1.0);
        let (x, y) = (Vec2::new(h, 0.0), Vec2::new(0.0, h));
        let across = self.value(p + x) - self.value(p - x);
        let up = self.value(p + y) - self.value(p - y);
        Vec2::new(across, up) * (0.5 / h)
    }

    /// The point of the curve reached from `p` down the slope. A place on the curve stays as it is.
    fn onto(&mut self, mut p: Vec2) -> Option<Vec2> {
        for _ in 0..STEPS {
            let value = self.value(p);
            if value == 0.0 {
                return Some(p);
            }
            let slope = self.slope(p);
            let step = slope * (value / dot(slope, slope));
            if !step.is_finite() {
                return None;
            }
            if step.length() <= RELATIVE_TOLERANCE * p.length().max(1.0) {
                return Some(p);
            }
            p = p - step;
            if !p.is_valid() {
                return None;
            }
        }
        None
    }

    /// From the place `p` of the curve along it to where it comes nearest to `near`.
    fn along(&mut self, near: Vec2, mut p: Vec2) -> Vec2 {
        let mut last: Option<(f64, f64)> = None;
        for _ in 0..STEPS {
            let Some(across) = unit(self.slope(p)) else {
                break;
            };
            let along = Vec2::new(-across.y, across.x);
            let gap = dot(near - p, along);
            // The last step says how fast the gap closes; the first one takes the curve for straight.
            let closing = last.map_or(1.0, |(before, step)| (before - gap) / step);
            let mut step = if closing > 0.0 { gap / closing } else { gap };
            let mut moved = None;
            for _ in 0..HALVINGS {
                if step.abs() <= RELATIVE_TOLERANCE * p.length().max(1.0) {
                    break;
                }
                let to = self.onto(p + along * step);
                moved = to.filter(|to| to.distance(near) < p.distance(near));
                if moved.is_some() {
                    break;
                }
                step /= 2.0;
            }
            let Some(to) = moved else {
                break;
            };
            last = Some((gap, step));
            p = to;
        }
        p
    }

    /// The point of the curve nearest to `near`.
    ///
    /// A point of the curve at distance `d` bounds the search, as for the graph of a function: every round looks at a
    /// grid that far to all sides, closest together around `near`, and shrinks it to the best place found.
    fn nearest(&mut self, near: Vec2) -> Option<Vec2> {
        let mut best = self.onto(near).map(|p| self.along(near, p));
        let mut reach = best.map_or(1.0, |p| p.distance(near));
        while reach > 0.0 && reach <= MAX_ABS_COORDINATE {
            let offset = |i: i32| reach * (f64::from(i) / f64::from(PLACES)).powi(3);
            let xs: Vec<f64> = (-PLACES..=PLACES).map(|i| near.x + offset(i)).collect();
            let ys: Vec<f64> = (-PLACES..=PLACES).map(|i| near.y + offset(i)).collect();
            let rows: Vec<Vec<(f64, bool)>> = ys.iter().map(|y| self.row(&xs, *y)).collect();
            let mut crossed = Vec::new();
            for j in 1..ys.len() {
                for i in 1..xs.len() {
                    let corners = [
                        rows[j - 1][i - 1],
                        rows[j - 1][i],
                        rows[j][i],
                        rows[j][i - 1],
                    ];
                    let known = corners.iter().all(|c| !c.0.is_nan());
                    if known && corners.iter().any(|c| c.1 != corners[0].1) {
                        let middle = Vec2::new(xs[i - 1] + xs[i], ys[j - 1] + ys[j]) * 0.5;
                        crossed.push((middle.distance(near), middle));
                    }
                }
            }
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let before = best;
            for (_, middle) in crossed.into_iter().take(FOLLOWED) {
                if let Some(p) = self.onto(middle).map(|p| self.along(near, p)) {
                    if best.is_none_or(|b| p.distance(near) < b.distance(near)) {
                        best = Some(p);
                    }
                }
            }
            match (before, best) {
                // Nothing yet: further away.
                (_, None) => reach *= 4.0,
                (Some(_), Some(p)) if p.distance(near) > reach / 2.0 => break,
                (_, Some(p)) => reach = p.distance(near),
            }
        }
        best
    }

    /// The same as [`Field::at`] for a row of places.
    fn row(&mut self, xs: &[f64], y: f64) -> Vec<(f64, bool)> {
        match &self.program {
            Some(program) => program
                .eval_row(xs, y, &mut self.scratch)
                .into_iter()
                .map(|value| self.told(value))
                .collect(),
            None => xs.iter().map(|x| self.at(Vec2::new(*x, y))).collect(),
        }
    }
}

/// Formulas that hold together where the greatest of their values is not above 0.
struct System<'a>(Vec<Field<'a>>);

impl System<'_> {
    const NOTHING: (f64, bool) = (f64::MIN, true);

    fn join((most, holds): (f64, bool), (value, here): (f64, bool)) -> (f64, bool) {
        let most = if value.is_nan() || most.is_nan() {
            f64::NAN
        } else {
            most.max(value)
        };
        (most, holds && here)
    }

    fn at(&mut self, p: Vec2) -> (f64, bool) {
        self.0
            .iter_mut()
            .fold(Self::NOTHING, |all, field| Self::join(all, field.at(p)))
    }

    fn row(&mut self, xs: &[f64], y: f64) -> Vec<(f64, bool)> {
        let mut all = vec![Self::NOTHING; xs.len()];
        for field in &mut self.0 {
            for (all, one) in all.iter_mut().zip(field.row(xs, y)) {
                *all = Self::join(*all, one);
            }
        }
        all
    }
}

/// A place where an outline crosses the grid, and whether the curve goes through it. It does not at the edge of the
/// frame, nor where the formula jumps or stops being defined.
type Crossing = (Vec2, bool);

/// The closed outlines of where `system` holds within the frame, each with that on its left.
fn outlines(
    system: &mut System,
    (min, max): (Vec2, Vec2),
    (cols, rows): (usize, usize),
) -> Vec<Vec<Crossing>> {
    // The grid has one more node all round, in the same place as the border but outside: so every outline closes.
    let (nx, ny) = (cols + 3, rows + 3);
    let along = |k: usize, cells: usize, lo: f64, hi: f64| {
        lo + (hi - lo) * (k.clamp(1, cells + 1) - 1) as f64 / cells as f64
    };
    let place = |node: usize| {
        Vec2::new(
            along(node % nx, cols, min.x, max.x),
            along(node / nx, rows, min.y, max.y),
        )
    };
    let mut nodes = vec![(f64::NAN, false); nx * ny];
    let xs: Vec<f64> = (1..nx - 1).map(|i| place(i).x).collect();
    for j in 1..ny - 1 {
        nodes[j * nx + 1..(j + 1) * nx - 1].copy_from_slice(&system.row(&xs, place(j * nx).y));
    }
    // Edge `2n` runs from node `n` to the right and edge `2n + 1` upwards; the outline goes from each to the next.
    const NONE: usize = usize::MAX;
    let mut next = vec![NONE; 2 * nx * ny];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let low = j * nx + i;
            // Anticlockwise from the lower left.
            let inside = [low, low + 1, low + nx + 1, low + nx].map(|n| nodes[n].1);
            if inside.iter().all(|b| *b == inside[0]) {
                continue;
            }
            let edges = [2 * low, 2 * (low + 1) + 1, 2 * (low + nx), 2 * low + 1];
            let crossed: Vec<usize> = (0..4)
                .filter(|e| inside[*e] != inside[(e + 1) % 4])
                .collect();
            let n = crossed.len();
            // With two opposite corners inside, the middle says whether they hang together.
            let joined = n == 4 && system.at((place(low) + place(low + nx + 1)) * 0.5).1;
            for k in (0..n).filter(|k| inside[crossed[*k]]) {
                let to = if joined { k + 1 } else { k + n - 1 } % n;
                next[edges[crossed[k]]] = edges[crossed[to]];
            }
        }
    }
    let mut cross = |edge: usize| -> Crossing {
        let first = edge / 2;
        let second = first + if edge % 2 == 1 { nx } else { 1 };
        let (inner, outer) = if nodes[first].1 {
            (first, second)
        } else {
            (second, first)
        };
        let (mut a, mut b) = (place(inner), place(outer));
        if a == b {
            return (a, false);
        }
        let (mut u, mut v) = (nodes[inner].0, nodes[outer].0);
        let before = (u - v).abs();
        for _ in 0..HALVINGS {
            let middle = (a + b) * 0.5;
            let (value, holds) = system.at(middle);
            if holds {
                (a, u) = (middle, value);
            } else {
                (b, v) = (middle, value);
            }
        }
        let real = (u - v).abs() < before * JUMP;
        let t = if real && u != v { u / (u - v) } else { 0.0 };
        (a + (b - a) * t, real)
    };
    let mut rings = Vec::new();
    for start in 0..next.len() {
        let (mut edge, mut ring) = (start, Vec::new());
        while next[edge] != NONE {
            ring.push(cross(edge));
            edge = std::mem::replace(&mut next[edge], NONE);
        }
        if !ring.is_empty() {
            rings.push(ring);
        }
    }
    rings
}

/// The parts of an outline the curve really goes along.
fn drawn(ring: &[Crossing]) -> Vec<Vec<Vec2>> {
    let Some(gap) = ring.iter().position(|c| !c.1) else {
        return vec![ring.iter().chain(ring.first()).map(|c| c.0).collect()];
    };
    let mut runs = vec![Vec::new()];
    for (place, real) in ring[gap..].iter().chain(&ring[..gap]) {
        if *real {
            runs.last_mut().expect("a run exists").push(*place);
        } else {
            runs.push(Vec::new());
        }
    }
    runs.retain(|run| run.len() > 1);
    runs
}

/// What of a closed outline lies on the inner side of a line. An outline that falls apart is joined along the line,
/// where that adds no area.
fn cut(ring: &[Vec2], [a, b, c]: Linear) -> Vec<Vec2> {
    let value = |p: Vec2| a * p.x + b * p.y + c;
    let mut out = Vec::with_capacity(ring.len() + 2);
    for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let (u, v) = (value(*p), value(*q));
        if u <= 0.0 {
            out.push(*p);
        }
        if (u <= 0.0) != (v <= 0.0) {
            out.push(*p + (*q - *p) * (u / (u - v)));
        }
    }
    out
}

/// A closed outline without the corners that lie on the straight way between their neighbours.
fn tidy(ring: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(ring.len());
    let bends = |a: Vec2, b: Vec2, c: Vec2| {
        let (u, v) = (b - a, c - b);
        (u.x * v.y - u.y * v.x).abs() > RELATIVE_TOLERANCE * u.length() * v.length()
            || u.x * v.x + u.y * v.y < 0.0
    };
    let mut ring = ring.to_vec();
    ring.dedup();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    for (i, p) in ring.iter().enumerate() {
        let after = ring[(i + 1) % ring.len()];
        let before = out.last().copied().unwrap_or(ring[ring.len() - 1]);
        if bends(before, *p, after) {
            out.push(*p);
        }
    }
    out
}

/// Whether `e` is of the form `a x + b y + c` whatever its sliders and values are.
fn always_linear(e: &Expr) -> bool {
    let constant = |e: &Expr| !e.mentions(&|e| matches!(e, Expr::X | Expr::Y));
    constant(e)
        || match e {
            Expr::X | Expr::Y => true,
            Expr::Neg(e) => always_linear(e),
            Expr::Binary(Op::Add | Op::Sub, l, r) => always_linear(l) && always_linear(r),
            Expr::Binary(Op::Mul, l, r) => {
                constant(l) && always_linear(r) || constant(r) && always_linear(l)
            }
            Expr::Binary(Op::Div, l, r) => constant(r) && always_linear(l),
            _ => false,
        }
}

/// `e` as `a x + b y + c`, for the values the sliders have now; `None` when it is not of that form.
fn linear(e: &Expr, env: &Env) -> Option<Linear> {
    if !e.mentions(&|e| matches!(e, Expr::X | Expr::Y)) {
        let value = e.eval_in(f64::NAN, env);
        return value.is_finite().then_some([0.0, 0.0, value]);
    }
    let times = |l: Linear, k: f64| l.map(|v| v * k);
    let constant = |l: Linear| (l[0] == 0.0 && l[1] == 0.0).then_some(l[2]);
    match e {
        Expr::X => Some([1.0, 0.0, 0.0]),
        Expr::Y => Some([0.0, 1.0, 0.0]),
        Expr::Neg(e) => Some(times(linear(e, env)?, -1.0)),
        Expr::Binary(op, left, right) => {
            let (l, r) = (linear(left, env)?, linear(right, env)?);
            match op {
                Op::Add => Some([l[0] + r[0], l[1] + r[1], l[2] + r[2]]),
                Op::Sub => Some([l[0] - r[0], l[1] - r[1], l[2] - r[2]]),
                Op::Mul => match (constant(l), constant(r)) {
                    (Some(k), _) => Some(times(r, k)),
                    (_, Some(k)) => Some(times(l, k)),
                    _ => None,
                },
                Op::Div => constant(r).filter(|k| *k != 0.0).map(|k| times(l, 1.0 / k)),
                _ => None,
            }
        }
        _ => None,
    }
    .filter(|l| l.iter().all(|v| v.is_finite()))
}

/// The line `a x + b y + c = 0`: a point of it and its direction, of length 1.
pub(crate) fn border([a, b, c]: Linear) -> Option<(Vec2, Vec2)> {
    let size = a.hypot(b);
    let (a, b, c) = (a / size, b / size, c / size);
    let origin = Vec2::new(-a * c, -b * c);
    (origin.is_valid() && a.is_finite()).then_some((origin, Vec2::new(-b, a)))
}

fn refused(message: String) -> GeometryError {
    GeometryError::Refused(message)
}

impl Construction {
    fn formula_of(&self, id: ObjectId) -> Result<&str, GeometryError> {
        match &self.get(id).ok_or(GeometryError::UnknownObject(id))?.kind {
            ObjectKind::Implicit { expression, .. } => Ok(expression),
            _ => Err(GeometryError::ExpectedCurve(id)),
        }
    }

    /// Whether some of the equations `ids` name objects, whose places they need then.
    fn places_for(&self, ids: &[ObjectId]) -> HashMap<ObjectId, Vec2> {
        let named = |id: &ObjectId| {
            self.get(*id)
                .is_some_and(|o| !o.kind.dependencies().is_empty())
        };
        if ids.iter().any(named) {
            self.positions()
        } else {
            HashMap::new()
        }
    }

    /// The formula of an equation as it is written, with what the objects it names measure at `positions`.
    fn written_side(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Side, GeometryError> {
        let (scope, earlier) = self.expr_context(Some(id));
        let expression = self.formula_of(id)?;
        if self
            .get(id)
            .is_some_and(|o| !o.kind.dependencies().is_empty())
        {
            let named = self.valued_equation(id, &scope, positions)?;
            return Ok(Side {
                formula: named.formula,
                relation: named.relation,
                earlier,
                values: named.values,
            });
        }
        let (formula, relation) = Expr::parse_relation(expression, &scope)?;
        Ok(Side {
            formula,
            relation,
            earlier,
            values: Vec::new(),
        })
    }

    /// [`Construction::written_side`], with a formula that has no value anywhere when something in it is not defined.
    fn side(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Side, GeometryError> {
        let mut side = self.written_side(id, positions)?;
        let missing = side.values.iter().any(|(_, value)| value.is_nan());
        if !side.values.is_empty() && (missing || side.formula.is_lost(&self.env_of(&side))) {
            side.formula = Expr::Number(f64::NAN);
        }
        Ok(side)
    }

    fn env_of<'a>(&'a self, side: &'a Side) -> Env<'a> {
        let mut env = self.expr_env(&side.earlier);
        let values = side
            .values
            .iter()
            .map(|(name, value)| (name.as_str(), *value));
        env.params.extend(values);
        env
    }

    fn field_of<'a>(&'a self, side: &'a Side) -> Field<'a> {
        let env = self.env_of(side);
        Field {
            formula: &side.formula,
            relation: side.relation,
            program: side.formula.compile(&env),
            env,
            scratch: Scratch::default(),
        }
    }

    /// The line an equation or the border of an inequality is now, if it is one.
    pub(crate) fn linear_of(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<Linear> {
        let side = self.side(id, positions).ok()?;
        linear(&side.formula, &self.env_of(&side))
    }

    /// Whether `id` is an equation or an inequality whose curve is no line, or only now and then.
    pub(crate) fn is_bent_equation(&self, id: ObjectId) -> bool {
        self.formula_of(id).is_ok()
            && self
                .written_side(id, &HashMap::new())
                .is_ok_and(|side| !always_linear(&side.formula))
    }

    /// The point of the curve of an equation nearest to `near`.
    pub(crate) fn nearest_on_equation(
        &self,
        id: ObjectId,
        near: Vec2,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<Vec2> {
        let side = self.side(id, positions).ok()?;
        if side.says_nothing() {
            return None;
        }
        self.field_of(&side).nearest(near)
    }

    /// Whether `id` is an inequality in x and y.
    pub fn is_inequality(&self, id: ObjectId) -> bool {
        self.formula_of(id)
            .is_ok_and(|formula| expr::inequalities(formula).is_some())
    }

    fn check_frame(
        (min, max): (Vec2, Vec2),
        (cols, rows): (usize, usize),
    ) -> Result<(), GeometryError> {
        let cells = 2..=1_000;
        if min.is_finite()
            && max.is_finite()
            && max.x > min.x
            && max.y > min.y
            && cells.contains(&cols)
            && cells.contains(&rows)
        {
            Ok(())
        } else {
            Err(GeometryError::InvalidCoordinate)
        }
    }

    /// The curve of an equation, or the border of an inequality, within a frame: unbroken pieces, followed on a grid of
    /// `cells` columns and rows.
    pub fn implicit_runs(
        &self,
        id: ObjectId,
        frame: (Vec2, Vec2),
        cells: (usize, usize),
    ) -> Result<Vec<Vec<Vec2>>, GeometryError> {
        Self::check_frame(frame, cells)?;
        let side = self.side(id, &self.places_for(&[id]))?;
        if let Some(line) = linear(&side.formula, &self.env_of(&side)) {
            let ends = border(line).and_then(|(origin, along)| {
                let far = 4.0 * MAX_ABS_COORDINATE;
                let (s, t) = clip_parameters(origin, along, -far, far, frame.0, frame.1)?;
                Some(vec![origin + along * s, origin + along * t])
            });
            return Ok(ends.into_iter().collect());
        }
        let rings = outlines(&mut System(vec![self.field_of(&side)]), frame, cells);
        Ok(rings.iter().flat_map(|ring| drawn(ring)).collect())
    }

    /// What the inequalities `ids` have in common within a frame: closed outlines, to be filled by the even-odd rule.
    pub fn region(
        &self,
        ids: &[ObjectId],
        frame: (Vec2, Vec2),
        cells: (usize, usize),
    ) -> Result<Vec<Vec<Vec2>>, GeometryError> {
        Self::check_frame(frame, cells)?;
        let positions = self.places_for(ids);
        let sides = ids
            .iter()
            .map(|id| match self.side(*id, &positions)? {
                side if side.relation == Relation::Equal => Err(GeometryError::ExpectedCurve(*id)),
                side => Ok(side),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut lines = Vec::new();
        let mut fields = Vec::new();
        for side in &sides {
            match linear(&side.formula, &self.env_of(side)) {
                Some(line) => lines.push(line),
                None => fields.push(self.field_of(side)),
            }
        }
        let (min, max) = frame;
        let mut rings = if fields.is_empty() {
            vec![vec![
                min,
                Vec2::new(max.x, min.y),
                max,
                Vec2::new(min.x, max.y),
            ]]
        } else {
            outlines(&mut System(fields), frame, cells)
                .into_iter()
                .map(|ring| ring.into_iter().map(|c| c.0).collect())
                .collect()
        };
        for line in lines {
            rings = rings.iter().map(|ring| cut(ring, line)).collect();
        }
        Ok(rings
            .iter()
            .filter(|ring| !ring.is_empty())
            .map(|ring| tidy(ring))
            .filter(|ring| ring.len() > 2)
            .collect())
    }

    /// The texture of the region the inequalities `ids` have in common within a frame, with strokes `gap` apart.
    pub fn region_texture(
        &self,
        ids: &[ObjectId],
        frame: (Vec2, Vec2),
        cells: (usize, usize),
        gap: f64,
    ) -> Result<RegionTexture, GeometryError> {
        let rings = self.region(ids, frame, cells)?;
        let size = frame.1 - frame.0;
        if !(gap > 0.0 && (size.x + size.y) / gap <= MOST_GAPS) {
            return Err(GeometryError::InvalidCoordinate);
        }
        Ok(texture(&rings, frame, gap))
    }

    /// The equations and inequalities that say nothing now, since something they name is not defined or a value they
    /// make of it is not finite, and the regions under graphs whose ends or strips are not defined.
    pub fn undefined_equations(&self) -> Vec<ObjectId> {
        let named: Vec<ObjectId> = self
            .objects
            .iter()
            .filter(|o| matches!(&o.kind, ObjectKind::Implicit { refs, .. } if !refs.is_empty()))
            .map(|o| o.id)
            .collect();
        let positions = self.places_for(&named);
        let silent = |id: &ObjectId| {
            let side = self.side(*id, &positions);
            side.map_or(true, |side| side.says_nothing())
        };
        let mut silent: Vec<ObjectId> = named.into_iter().filter(silent).collect();
        silent.extend(self.undefined_graph_areas());
        silent
    }

    /// The inequalities that are shown: together they are one system.
    pub fn shown_inequalities(&self) -> Vec<ObjectId> {
        let silent = self.undefined_equations();
        self.shown()
            .objects
            .iter()
            .filter(|o| !o.hidden && self.is_inequality(o.id) && !silent.contains(&o.id))
            .map(|o| o.id)
            .collect()
    }

    /// Puts a point on every corner of the common region of the shown inequalities, which `at` must lie in. Each is the
    /// intersection of two borders, so it follows them. Returns the points that are new.
    pub fn add_region_corners(&mut self, at: Vec2) -> Result<Vec<ObjectId>, GeometryError> {
        self.require_plane()?;
        let ids = self.shown_inequalities();
        if ids.is_empty() {
            return Err(refused(
                "there is no region yet: write an inequality such as x + 2y <= 4".into(),
            ));
        }
        let positions = self.places_for(&ids);
        let mut lines = Vec::new();
        for id in ids {
            let line = self.linear_of(id, &positions).ok_or_else(|| {
                refused(format!(
                    "{} has no straight border, so this region is not a polygon",
                    self.formula_of(id).unwrap_or_default()
                ))
            })?;
            lines.push((id, line));
        }
        if !lines.iter().all(|(_, line)| within(*line, at)) {
            return Err(refused(
                "click inside the region all the inequalities have in common".into(),
            ));
        }
        let corners = corners(&lines);
        let mut made = Vec::new();
        for (first, second, _) in &corners {
            let there = self.objects.iter().any(|o| {
                matches!(o.kind, ObjectKind::Intersection { first: p, second: q, .. }
                    if (p, q) == (*first, *second) || (q, p) == (*first, *second))
            });
            if !there {
                made.push(self.add_intersection(*first, *second, 0)?);
            }
        }
        match (corners.is_empty(), made.is_empty()) {
            (true, _) => Err(refused("this region has no corners".into())),
            (_, true) => Err(refused("the corners are there already".into())),
            _ => Ok(made),
        }
    }

    /// Where the corners of the common region are, as far as its borders are straight: a picture shows them all.
    pub(crate) fn region_corners(&self) -> Vec<Vec2> {
        let ids = self.shown_inequalities();
        let positions = self.places_for(&ids);
        let lines: Vec<_> = ids
            .into_iter()
            .filter_map(|id| Some((id, self.linear_of(id, &positions)?)))
            .collect();
        corners(&lines).into_iter().map(|(.., p)| p).collect()
    }
}

/// Whether `p` is not beyond a border. Rounding may put a corner a little outside its own lines.
fn within([a, b, c]: Linear, p: Vec2) -> bool {
    let size = (a * p.x).abs() + (b * p.y).abs() + c.abs();
    a * p.x + b * p.y + c <= RELATIVE_TOLERANCE * size
}

/// The corners of the region some lines have in common, each with the two borders that meet there.
fn corners(lines: &[(ObjectId, Linear)]) -> Vec<(ObjectId, ObjectId, Vec2)> {
    let mut found: Vec<(ObjectId, ObjectId, Vec2)> = Vec::new();
    for (i, (first, [a, b, c])) in lines.iter().enumerate() {
        for (second, [d, e, f]) in &lines[i + 1..] {
            let det = a * e - b * d;
            if det.abs() <= RELATIVE_TOLERANCE * a.hypot(*b) * d.hypot(*e) {
                continue;
            }
            let corner = Vec2::new((b * f - c * e) / det, (c * d - a * f) / det);
            let near = RELATIVE_TOLERANCE * corner.length().max(1.0);
            if corner.is_valid()
                && lines.iter().all(|(_, line)| within(*line, corner))
                && found.iter().all(|(.., p)| p.distance(corner) > near)
            {
                found.push((*first, *second, corner));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dash, History, Parameter};

    const FRAME: (Vec2, Vec2) = (Vec2 { x: -10.0, y: -10.0 }, Vec2 { x: 10.0, y: 10.0 });
    const CELLS: (usize, usize) = (120, 120);

    fn area(rings: &[Vec<Vec2>]) -> f64 {
        let ring = |r: &Vec<Vec2>| -> f64 {
            r.iter()
                .zip(r.iter().cycle().skip(1))
                .map(|(p, q)| (p.x * q.y - p.y * q.x) / 2.0)
                .sum()
        };
        rings.iter().map(ring).sum()
    }

    /// The area of the common region of a system.
    fn common(system: &str) -> f64 {
        let mut c = Construction::new();
        c.add_formula(system).unwrap();
        area(&c.region(&c.shown_inequalities(), FRAME, CELLS).unwrap())
    }

    fn slider(c: &mut Construction, value: f64) {
        c.set_parameter(Parameter {
            name: "k".into(),
            value,
            min: -5.0,
            max: 5.0,
            step: None,
        })
        .unwrap();
    }

    #[test]
    fn a_point_is_held_where_the_curve_comes_nearest() {
        for (text, near, wanted) in [
            ("x^2 + y^2 = 4", (3.0, 4.0), Some((1.2, 1.6))),
            // From its middle the whole circle is as near.
            ("x^2/9 + y^2 = 1", (0.0, 0.0), None),
            ("x^2/9 + y^2 = 1", (7.0, 0.0), Some((3.0, 0.0))),
            ("x y = 1", (-1.5, -1.5), Some((-1.0, -1.0))),
            ("x^2 - y^2 = 1", (-0.2, 0.0), Some((-1.0, 0.0))),
            // A small circle beside a large one that is further away.
            (
                "(x^2 + y^2 - 100)*((x - 3)^2 + y^2 - 0.01) = 0",
                (3.5, 0.0),
                Some((3.1, 0.0)),
            ),
            ("x^2 + y^2 < 9", (0.0, 5.0), Some((0.0, 3.0))),
        ] {
            let mut c = Construction::new();
            let curve = c.add_formula(text).unwrap();
            let near = Vec2::new(near.0, near.1);
            let p = c.add_point_on(curve, near).unwrap();
            let at = c.point_position(p).unwrap();
            if let Some((x, y)) = wanted {
                assert!(at.distance(Vec2::new(x, y)) < 1e-7, "{text}: {at:?}");
            }
            // No other place of the curve, followed on a fine grid, is nearer.
            let frame = (near - Vec2::new(8.0, 8.0), near + Vec2::new(8.0, 8.0));
            let runs = c.implicit_runs(curve, frame, (800, 800)).unwrap();
            let least = runs.iter().flatten().map(|q| q.distance(near));
            let least = least.fold(f64::INFINITY, f64::min);
            assert!(at.distance(near) < least + 1e-9, "{text}: {at:?}");
            // It stays there exactly when the figure is saved and opened, and when it is dragged to its own place.
            let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert_eq!(again.point_position(p), Some(at));
            c.move_point(p, at).unwrap();
            assert_eq!(c.point_position(p), Some(at));
        }
        // There is no such curve, or none within reach.
        let mut c = Construction::new();
        let none = c.add_formula("x^2 + y^2 = -1").unwrap();
        assert!(c.add_point_on(none, Vec2::ZERO).is_err());
    }

    #[test]
    fn a_point_on_an_equation_follows_its_slider_without_a_jump() {
        let mut c = Construction::new();
        slider(&mut c, 0.5);
        // The conic with its focus at the origin and k for its eccentricity: ellipse, parabola, hyperbola.
        let curve = c.add_formula("x^2 + y^2 = k^2 (x + 2)^2").unwrap();
        let p = c.add_point_on(curve, Vec2::new(0.0, 5.0)).unwrap();
        let mut last = c.point_position(p).unwrap();
        for step in 50..=300 {
            let k = f64::from(step) / 100.0;
            slider(&mut c, k);
            let now = c.point_position(p).unwrap();
            assert!(now.distance(last) < 0.1, "at {k}: {last:?} to {now:?}");
            assert!((now.length() - k * (now.x + 2.0).abs()).abs() < 1e-9);
            last = now;
        }
        // Where there is no curve the point is gone, and back in its place after.
        slider(&mut c, 0.5);
        let before = c.point_position(p).unwrap();
        let gone = c.add_formula("x^2 + y^2 = k - 1").unwrap();
        assert!(c.add_point_on(gone, Vec2::new(1.0, 1.0)).is_err());
        slider(&mut c, 2.0);
        let q = c.add_point_on(gone, Vec2::new(1.0, 1.0)).unwrap();
        let there = c.point_position(q);
        slider(&mut c, 0.5);
        assert_eq!(c.point_position(q), None);
        assert_eq!(c.point_position(p), Some(before));
        slider(&mut c, 2.0);
        assert_eq!(c.point_position(q), there);
        // It has no way of its own round the curve, and no tangent.
        assert!(c.add_tangent_at(p).is_err());
        let a = c.add_point(Vec2::new(5.0, 5.0)).unwrap();
        let m = c.add_midpoint(a, p).unwrap();
        assert!(c.add_locus(m, p).is_err());
    }

    #[test]
    fn a_system_is_split_into_its_inequalities() {
        let mut c = Construction::new();
        c.add_formula("0 ≤ x < 4, y > if(x < 1, 0, 1) && |x| + y <= 3")
            .unwrap();
        let made: Vec<(&str, bool)> = c
            .objects()
            .iter()
            .map(|o| match &o.kind {
                ObjectKind::Implicit { expression, .. } => (
                    expression.as_str(),
                    o.style.as_ref().is_some_and(|s| s.dash == Dash::Dashed),
                ),
                _ => panic!("not an inequality"),
            })
            .collect();
        assert_eq!(
            made,
            [
                ("0 ≤ x", false),
                ("x < 4", true),
                ("y > if(x < 1, 0, 1)", true),
                ("|x| + y <= 3", false),
            ]
        );
        assert!(Construction::from_json(&c.to_json().unwrap()).is_ok());
        // Neither an equation nor a condition is an inequality, and an old graph of 0 and 1 stays one.
        for (formula, function) in [
            ("x^2 + y^2 = 1", false),
            ("if(x < 0, 1, 2)", true),
            ("x == 1", true),
        ] {
            let id = c.add_formula(formula).unwrap();
            assert!(!c.is_inequality(id), "{formula}");
            let is = matches!(c.get(id).unwrap().kind, ObjectKind::Function { .. });
            assert_eq!(is, function, "{formula}");
        }
        let old = c.add_function("x >= 0").unwrap();
        assert!(!c.is_inequality(old));
    }

    #[test]
    fn a_mistake_is_found_where_it_is_and_leaves_nothing_behind() {
        let mut c = Construction::new();
        for wrong in [
            "0,5x + y <= 4",
            "x < ",
            "x > 0,",
            "x < 0 || x > 2",
            "x + z < 1",
        ] {
            assert!(c.add_formula(wrong).is_err(), "{wrong}");
            assert!(c.check_expression(wrong).is_err(), "{wrong}");
        }
        assert!(c.objects().is_empty());
        let error = c.check_expression("x > 0, y < 2 + q").unwrap_err();
        assert_eq!(error.position, 15);
        assert!(c.check_expression("x > 0, y < 2").is_ok());
    }

    #[test]
    fn linear_regions_are_exact() {
        let near = |system: &str, wanted: f64| {
            let found = common(system);
            assert!((found - wanted).abs() < 1e-9, "{system}: {found}");
        };
        near("x >= 0, y >= 0, x + 2y <= 4", 4.0);
        near("x >= 0, y >= 0, 2(x + y)/4 <= 1 + 1", 8.0);
        near("x > 0", 200.0);
        near("x <= 1, x >= 2", 0.0);
        near("0 <= 1", 400.0);
        near("0 > 1", 0.0);
    }

    #[test]
    fn curved_regions_are_followed_on_the_grid() {
        let near = |system: &str, wanted: f64, most: f64| {
            let found = common(system);
            assert!((found - wanted).abs() < most, "{system}: {found}");
        };
        let pi = std::f64::consts::PI;
        near("x^2 + y^2 <= 9", 9.0 * pi, 0.05);
        // A hole, and the outside of a disk.
        near("1 <= x^2 + y^2 <= 9", 8.0 * pi, 0.05);
        near("x^2 + y^2 > 9", 400.0 - 9.0 * pi, 0.05);
        // Mixed with lines, one of which cuts it in two.
        near("y >= x^2, y <= 4", 32.0 / 3.0, 0.05);
        near("x^2 + y^2 >= 9, x^2 + y^2 <= 16, y <= 0", 3.5 * pi, 0.05);
        // Undefined on one side, a pole, and a jump.
        near("y <= sqrt(x), y >= 0", 2.0 / 3.0 * 10f64.powf(1.5), 0.05);
        near("y >= 0, y < 1/x, x > 1", 10f64.ln(), 0.05);
        near("y >= 0, y <= floor(x), x < 3", 3.0, 0.2);
    }

    #[test]
    fn a_border_is_drawn_in_one_piece_and_not_along_a_pole() {
        let mut c = Construction::new();
        let runs = |c: &Construction, id| c.implicit_runs(id, FRAME, CELLS).unwrap();
        let line = c.add_formula("x + 2y <= 4").unwrap();
        let border = runs(&c, line);
        assert_eq!(border.len(), 1);
        assert_eq!(border[0].len(), 2);
        assert!(border[0]
            .iter()
            .all(|p| (p.x + 2.0 * p.y - 4.0).abs() < 1e-9));
        let circle = c.add_formula("x^2 + y^2 < 9").unwrap();
        let border = runs(&c, circle);
        assert_eq!(border.len(), 1);
        assert_eq!(border[0].first(), border[0].last());
        assert!(border[0].iter().all(|p| (p.length() - 3.0).abs() < 1e-3));
        let hyperbola = c.add_formula("y > 1/x").unwrap();
        let border = runs(&c, hyperbola);
        assert_eq!(border.len(), 2);
        assert!(border
            .iter()
            .flatten()
            .all(|p| (p.x * p.y - 1.0).abs() < 0.01));
        let steps = c.add_formula("y < floor(x)").unwrap();
        for run in runs(&c, steps) {
            assert!(run.iter().all(|p| (p.y - p.y.round()).abs() < 1e-3));
        }
    }

    #[test]
    fn the_corners_of_a_linear_programme_follow_its_sliders() {
        let mut c = Construction::new();
        slider(&mut c, 4.0);
        c.add_formula("x >= 0, y >= 0, x + 2y <= k, x + y <= 3")
            .unwrap();
        assert!(c.add_region_corners(Vec2::new(5.0, 5.0)).is_err());
        let made = c.add_region_corners(Vec2::new(1.0, 1.0)).unwrap();
        let corners = |c: &Construction| -> Vec<(f64, f64)> {
            let mut all: Vec<(f64, f64)> = made
                .iter()
                .filter_map(|id| c.point_position(*id))
                .map(|p| ((p.x * 1e6).round() / 1e6, (p.y * 1e6).round() / 1e6))
                .collect();
            all.sort_by(|p, q| p.partial_cmp(q).unwrap());
            all
        };
        assert_eq!(
            corners(&c),
            [(0.0, 0.0), (0.0, 2.0), (2.0, 1.0), (3.0, 0.0)]
        );
        slider(&mut c, 5.0);
        assert_eq!(
            corners(&c),
            [(0.0, 0.0), (0.0, 2.5), (1.0, 2.0), (3.0, 0.0)]
        );
        let c = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(corners(&c).len(), 4);
        assert!(c.clone().add_region_corners(Vec2::new(1.0, 1.0)).is_err());
    }

    #[test]
    fn a_region_without_corners_says_so() {
        for (system, why) in [
            ("x + y <= 3", "no corners"),
            ("0 <= x, x <= 3", "no corners"),
            ("y >= 0, y <= 4 - x^2", "4 - x^2"),
        ] {
            let mut c = Construction::new();
            c.add_formula(system).unwrap();
            let error = c.add_region_corners(Vec2::new(1.0, 1.0)).unwrap_err();
            assert!(error.to_string().contains(why), "{system}: {error}");
        }
        assert!(Construction::new().add_region_corners(Vec2::ZERO).is_err());
    }

    #[test]
    fn only_what_is_shown_belongs_to_the_system() {
        let mut c = Construction::new();
        let mut history = History::new();
        history
            .record_many(&mut c, |c| c.add_formula("x >= 0, y >= 0, x + y <= 2"))
            .unwrap();
        let first = c.objects()[0].id;
        c.set_hidden(first, true).unwrap();
        assert_eq!(c.shown_inequalities().len(), 2);
        assert!(history.undo(&mut c));
        assert!(c.objects().is_empty());
    }

    #[test]
    fn strokes_fill_the_common_region_and_crosses_the_rest() {
        let mut c = Construction::new();
        c.add_formula("x >= 0, y >= 0, x + y <= 2, x^2 + y^2 >= 1")
            .unwrap();
        let ids = c.shown_inequalities();
        let frame = (Vec2::new(-3.0, -2.0), Vec2::new(3.0, 3.0));
        let holds = |p: Vec2, by: f64| {
            p.x >= -by && p.y >= -by && p.x + p.y <= 2.0 + by && p.length() >= 1.0 - by
        };
        let gap = 0.05;
        let made = c.region_texture(&ids, frame, (200, 200), gap).unwrap();
        // Strokes one gap apart cover the region evenly: together they are as long as its area over the gap.
        let length: f64 = made.hatching.iter().map(|[p, q]| (*q - *p).length()).sum();
        let area = 2.0 - std::f64::consts::FRAC_PI_4;
        assert!((length * gap - area).abs() < 0.03, "{}", length * gap);
        for [p, q] in &made.hatching {
            assert!([0.0, 0.5, 1.0]
                .iter()
                .all(|t| holds(*p + (*q - *p) * *t, 0.01)));
        }
        assert!(made.crosses.len() > 1000);
        let reach = gap * CROSS_REACH;
        for m in &made.crosses {
            for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                assert!(!holds(*m + Vec2::new(x, y) * reach, 0.0), "{m:?}");
            }
        }
        // They stay where they are when the frame moves.
        let moved = (frame.0 + Vec2::new(0.013, 0.0), frame.1);
        let after = c.region_texture(&ids, moved, (200, 200), gap).unwrap();
        let shared = |a: &Vec2| made.crosses.iter().any(|b| (*a - *b).length() < 1e-9);
        assert!(after.crosses.iter().filter(|a| shared(a)).count() * 20 > after.crosses.len() * 19);
        // A system without solutions is crossed out as a whole; a frame of too many strokes is refused.
        c.add_formula("x + y > 5").unwrap();
        let none = c
            .region_texture(&c.shown_inequalities(), frame, (200, 200), gap)
            .unwrap();
        assert!(none.hatching.is_empty() && none.crosses.len() > made.crosses.len());
        for bad in [0.0, -1.0, f64::NAN, 1e-6] {
            assert!(c.region_texture(&ids, frame, (200, 200), bad).is_err());
        }
    }

    #[test]
    fn pictures_show_the_regions() {
        let mut c = Construction::new();
        c.add_formula("x >= 0, y > 0, x + y <= 2").unwrap();
        let svg = c.to_svg().unwrap();
        // Each of the three, the strokes on what they have in common and the crosses on the rest.
        assert_eq!(svg.matches("fill-rule=\"evenodd\"").count(), 3, "{svg}");
        assert_eq!(svg.matches("class=\"texture\"").count(), 2, "{svg}");
        assert!(svg.contains(crate::export::LEFT_OUT));
        assert_eq!(svg.matches("stroke-dasharray").count(), 1, "{svg}");
        let options = crate::export::ExportOptions::default();
        let tikz = crate::export::to_tikz(&c, &options).unwrap();
        assert_eq!(tikz.matches("even odd rule").count(), 3, "{tikz}");
        assert_eq!(
            tikz.matches("\\draw[line width=0.48pt").count(),
            2,
            "{tikz}"
        );
        let pdf = crate::export::to_pdf(&c, &options).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert_eq!(text.matches("\nf*").count(), 3);
        assert!(text.contains("/ExtGState"));
    }
}
