//! Where the graph of a function meets another graph, or something straight.
//!
//! Between polynomials every meeting is known, so they are numbered from left to right. Of other functions there may be
//! endlessly many: such a meeting is the one nearest to where it was made, among those where the graph crosses the same way.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::expr::{Env, Expr, Op, Scratch};
use crate::{
    curve_of, in_range, Construction, Curve, Figure, GeometryError, ObjectId, ObjectKind, Vec2,
    MAX_ABS_COORDINATE, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE,
};

/// The most meetings of two polynomials, which is the highest degree looked at.
pub(crate) const MOST_MEETINGS: usize = 32;
/// Calls of functions within functions that are followed.
const DEPTH: usize = 16;
/// The places looked at on each side in every round.
const PLACES: i32 = 64;
/// The reach of the first round. Each reaches four times as far as the one before.
const FIRST_REACH: f64 = 1e-3;
/// Halvings that lead from the widest reach down to neighbouring numbers.
const HALVINGS: usize = 100;

fn refused(message: &str) -> GeometryError {
    GeometryError::Refused(message.into())
}

fn sum(a: &[f64], b: &[f64], sign: f64) -> Vec<f64> {
    let at = |p: &[f64], i: usize| p.get(i).copied().unwrap_or(0.0);
    (0..a.len().max(b.len()))
        .map(|i| at(a, i) + sign * at(b, i))
        .collect()
}

fn product(a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    let len = a.len() + b.len() - 1;
    if len > MOST_MEETINGS + 1 {
        return None;
    }
    let mut all = vec![0.0; len];
    for (i, l) in a.iter().enumerate() {
        for (j, r) in b.iter().enumerate() {
            all[i + j] += l * r;
        }
    }
    Some(all)
}

/// The coefficients of `e`, from the constant one on, with the polynomial `x` for its variable. `None` when it is not
/// written as a polynomial: that does not hang on the values of the sliders.
fn polynomial(e: &Expr, x: &[f64], env: &Env, depth: usize) -> Option<Vec<f64>> {
    if !e.mentions(&|e| matches!(e, Expr::X)) {
        return Some(vec![e.eval_in(0.0, env)]);
    }
    let part = |e: &Expr| polynomial(e, x, env, depth);
    match e {
        Expr::X => Some(x.to_vec()),
        Expr::Neg(e) => Some(part(e)?.iter().map(|c| -c).collect()),
        Expr::Binary(Op::Add, l, r) => Some(sum(&part(l)?, &part(r)?, 1.0)),
        Expr::Binary(Op::Sub, l, r) => Some(sum(&part(l)?, &part(r)?, -1.0)),
        Expr::Binary(Op::Mul, l, r) => product(&part(l)?, &part(r)?),
        Expr::Binary(Op::Div, l, r) => match part(r)?.as_slice() {
            [by] => Some(part(l)?.iter().map(|c| c / by).collect()),
            _ => None,
        },
        Expr::Binary(Op::Pow, base, power) => {
            let Expr::Number(n) = **power else {
                return None;
            };
            let whole = n.fract() == 0.0 && (0.0..=MOST_MEETINGS as f64).contains(&n);
            let base = part(base)?;
            whole
                .then(|| (0..n as usize).try_fold(vec![1.0], |all, _| product(&all, &base)))
                .flatten()
        }
        Expr::User(name, of) if depth < DEPTH => polynomial(
            env.functions.get(name.as_str())?,
            &part(of)?,
            env,
            depth + 1,
        ),
        _ => None,
    }
}

/// The value at `x`, and how large the terms are that make it up.
fn value(p: &[f64], x: f64) -> (f64, f64) {
    p.iter().rev().fold((0.0, 0.0), |(v, size), c| {
        (v * x + c, size * x.abs() + c.abs())
    })
}

/// Closes in on where `at` goes from `low`, where it is negative, to `high`, where it is not.
fn close_in(mut low: f64, mut high: f64, mut at: impl FnMut(f64) -> bool) -> f64 {
    for _ in 0..HALVINGS {
        let middle = low + (high - low) / 2.0;
        if middle == low || middle == high {
            break;
        }
        if at(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// Every place within the coordinate range where a polynomial is 0, from left to right, and twice where it only touches 0:
/// that is where two of them meet.
pub(crate) fn roots(p: &[f64]) -> Vec<f64> {
    let Some(degree) = p.iter().rposition(|c| *c != 0.0) else {
        return Vec::new();
    };
    if degree == 0 || p.iter().any(|c| !c.is_finite()) {
        return Vec::new();
    }
    let p = &p[..=degree];
    if degree == 1 {
        let x = -p[0] / p[1];
        return if x.abs() <= MAX_ABS_COORDINATE {
            vec![x]
        } else {
            Vec::new()
        };
    }
    // Between the places where it turns it only rises or only falls.
    let slope: Vec<f64> = (1..=degree).map(|i| p[i] * i as f64).collect();
    let mut stops = vec![-MAX_ABS_COORDINATE];
    stops.extend(roots(&slope));
    stops.push(MAX_ABS_COORDINATE);
    stops.dedup();
    let sign = |x: f64| {
        let (v, size) = value(p, x);
        if v.abs() <= RELATIVE_TOLERANCE * size {
            0.0
        } else {
            v.signum()
        }
    };
    let signs: Vec<f64> = stops.iter().map(|x| sign(*x)).collect();
    let mut found = Vec::new();
    for i in 0..stops.len() {
        if signs[i] == 0.0 {
            let before = signs[..i].iter().rev().find(|s| **s != 0.0);
            let after = signs[i..].iter().find(|s| **s != 0.0);
            let touches = before == after;
            found.extend(std::iter::repeat_n(stops[i], if touches { 2 } else { 1 }));
        }
        if i + 1 < stops.len() && signs[i] * signs[i + 1] < 0.0 {
            let rises = signs[i] < 0.0;
            found.push(close_in(stops[i], stops[i + 1], |x| {
                let v = value(p, x).0;
                if rises {
                    v >= 0.0
                } else {
                    v <= 0.0
                }
            }));
        }
    }
    found
}

/// A place where a difference is 0, and whether it rises there; `None` where it does not cross.
type Root = (f64, Option<bool>);

/// The place nearest to `near` where the difference `at`, given with the size of what it is taken of, is 0 and `fits`.
/// Looks further and further away.
fn nearest_root(
    at: &dyn Fn(f64) -> (f64, f64),
    near: f64,
    fits: &dyn Fn(Root) -> bool,
) -> Option<Root> {
    let is_zero = |x: f64, share: f64| {
        let (v, size) = at(x);
        v.abs() <= share * size
    };
    let cross = |a: f64, b: f64| {
        let rises = at(a).0 < 0.0;
        let x = close_in(a, b, |x| {
            let v = at(x).0;
            v == 0.0 || (v > 0.0) == rises
        });
        (x, Some(rises))
    };
    let mut reach = FIRST_REACH;
    while reach <= MAX_ABS_COORDINATE {
        let places: Vec<(f64, f64)> = (-PLACES..=PLACES)
            .map(|i| near + reach * f64::from(i) / f64::from(PLACES))
            .map(|x| (x, at(x).0))
            .collect();
        let mut found: Vec<Root> = Vec::new();
        for pair in places.windows(2) {
            let [(a, before), (b, after)] = [pair[0], pair[1]];
            if before * after < 0.0 {
                let root = cross(a, b);
                // The sign also changes at a pole and at a jump, next to large values.
                if is_zero(root.0, PARAMETER_TOLERANCE) {
                    found.push(root);
                }
            } else if before.is_finite() != after.is_finite() {
                let (out, on) = if after.is_finite() { (a, b) } else { (b, a) };
                let end = close_in(out, on, |x| at(x).0.is_finite());
                if is_zero(end, PARAMETER_TOLERANCE) {
                    found.push((end, None));
                }
            }
        }
        for three in places.windows(3) {
            let [(a, before), (x, here), (b, after)] = [three[0], three[1], three[2]];
            if here == 0.0 {
                let crosses = before * after < 0.0;
                found.push((x, crosses.then_some(after > 0.0)));
            } else if before * here > 0.0
                && here * after > 0.0
                && here.abs() <= before.abs().min(after.abs())
            {
                // It comes near to 0 and turns: it may touch it there, or dip through it.
                let (mut low, mut high, side) = (a, b, here.signum());
                for _ in 0..HALVINGS {
                    let third = (high - low) / 3.0;
                    let (l, r) = (low + third, high - third);
                    if at(l).0 * side <= at(r).0 * side {
                        high = r;
                    } else {
                        low = l;
                    }
                }
                let turn = low + (high - low) / 2.0;
                if at(turn).0 * here < 0.0 {
                    found.extend([cross(a, turn), cross(turn, b)]);
                } else if is_zero(turn, RELATIVE_TOLERANCE) {
                    found.push((turn, None));
                }
            }
        }
        let away = |root: &Root| (root.0 - near).abs();
        let best = found
            .into_iter()
            .filter(|root| fits(*root))
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        if best.is_some() {
            return best;
        }
        reach *= 4.0;
    }
    None
}

/// A function that is asked for many values.
fn heights<'a>(f: &'a Expr, env: &'a Env<'a>) -> impl Fn(f64) -> f64 + 'a {
    let program = f.compile(env);
    let scratch = RefCell::new(Scratch::default());
    move |x| match &program {
        Some(p) => p.eval(x, 0.0, &mut scratch.borrow_mut()),
        None => f.eval_in(x, env),
    }
}

/// How a file that has no `near` says which meeting of a graph an intersection is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Meeting {
    /// Of two polynomials, counted from the left, the first being 1.
    Numbered(usize),
    /// The one found from here.
    Near(Vec2),
}

/// What a graph meets.
enum Met {
    Graph(ObjectId),
    Straight {
        origin: Vec2,
        direction: Vec2,
        min: f64,
        max: f64,
    },
}

impl Met {
    /// Whether `p`, which is on the line, is on the part of it that is there.
    fn reaches(&self, p: Vec2) -> bool {
        let Self::Straight {
            origin,
            direction,
            min,
            max,
        } = self
        else {
            return true;
        };
        let t = if direction.x.abs() >= direction.y.abs() {
            (p.x - origin.x) / direction.x
        } else {
            (p.y - origin.y) / direction.y
        };
        in_range(t, *min, *max)
    }
}

impl Figure<'_> {
    /// Which of two objects is the graph, and what it meets.
    fn met(
        &self,
        first: ObjectId,
        second: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<(ObjectId, Met), GeometryError> {
        let (graph, other) = match [first, second].map(|id| self.is_graph(id)) {
            [true, true] => return Ok((first, Met::Graph(second))),
            [true, false] => (first, second),
            [false, true] => (second, first),
            _ => return Err(GeometryError::ExpectedCurve(first)),
        };
        let kind = &self
            .get(&other)
            .ok_or(GeometryError::UnknownObject(other))?
            .kind;
        match curve_of(self, other, positions, self.document.is_minkowski()) {
            Some(Curve::Straight {
                origin,
                direction,
                min,
                max,
            }) => Ok((
                graph,
                Met::Straight {
                    origin,
                    direction,
                    min,
                    max,
                },
            )),
            None if kind.is_straight() => Err(GeometryError::UndefinedPoint(other)),
            _ => Err(refused(
                "a graph is met by another graph, a line, a ray or a segment",
            )),
        }
    }

    /// The difference of both as a polynomial, whose zeros are the meetings; `None` when it is not written as one.
    fn difference(&self, graph: ObjectId, met: &Met) -> Option<Vec<f64>> {
        const X: [f64; 2] = [0.0, 1.0];
        let of = |id| self.graph(id, |f, env| polynomial(f, &X, env, 0)).flatten();
        let f = of(graph)?;
        Some(match met {
            Met::Graph(other) => sum(&f, &of(*other)?, -1.0),
            Met::Straight {
                origin, direction, ..
            } => {
                let up: Vec<f64> = sum(&f, &[origin.y], -1.0)
                    .iter()
                    .map(|c| c * direction.x)
                    .collect();
                sum(&up, &[-direction.y * origin.x, direction.y], -1.0)
            }
        })
    }

    /// Where two polynomials meet: from left to right, or along the line, so that a line can turn past the vertical.
    fn meetings(&self, difference: &[f64], met: &Met) -> Vec<f64> {
        let mut all = roots(difference);
        if matches!(met, Met::Straight { direction, .. } if direction.x < 0.0) {
            all.reverse();
        }
        all.truncate(MOST_MEETINGS);
        all
    }

    /// The meeting nearest to `near` that `fits`.
    fn nearest_meeting(
        &self,
        graph: ObjectId,
        met: &Met,
        near: f64,
        fits: &dyn Fn(Root) -> bool,
    ) -> Option<Root> {
        self.graph(graph, |f, env| {
            let f = heights(f, env);
            match met {
                Met::Graph(other) => self.graph(*other, |g, env| {
                    let g = heights(g, env);
                    let at = |x: f64| {
                        let (f, g) = (f(x), g(x));
                        (f - g, f.abs().max(g.abs()).max(1.0))
                    };
                    nearest_root(&at, near, fits)
                })?,
                Met::Straight {
                    origin, direction, ..
                } => {
                    let at = |x: f64| {
                        let (up, along) = (f(x) - origin.y, x - origin.x);
                        let (up, along) = (up * direction.x, along * direction.y);
                        (
                            up - along,
                            up.abs().max(along.abs()).max(direction.length()),
                        )
                    };
                    nearest_root(&at, near, fits)
                }
            }
        })?
    }

    /// Where the intersection of `first` and `second` is now, one of which is a graph.
    pub(crate) fn graph_meeting(
        &self,
        (first, second): (ObjectId, ObjectId),
        index: u8,
        near: Option<f64>,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<Vec2> {
        let (graph, met) = self.met(first, second, positions).ok()?;
        let x = match near {
            Some(near) => {
                let same_way = |(_, rises): Root| rises.is_none_or(|rises| rises == (index == 0));
                self.nearest_meeting(graph, &met, near, &same_way)?.0
            }
            None => {
                let difference = self.difference(graph, &met)?;
                *self.meetings(&difference, &met).get(usize::from(index))?
            }
        };
        self.graph_point(graph, x).filter(|p| met.reaches(*p))
    }
}

impl Construction {
    /// Which meeting the intersection `id` is, when the graph of a function takes part in it. `None` for any other
    /// object, and where it has no place now.
    pub fn graph_meeting(&self, id: ObjectId) -> Option<Meeting> {
        let ObjectKind::Intersection {
            first,
            second,
            near,
            ..
        } = self.get(id)?.kind
        else {
            return None;
        };
        let positions = self.positions();
        let figure = Figure::of(self);
        if ![first, second].into_iter().any(|id| figure.is_graph(id)) {
            return None;
        }
        let at = *positions.get(&id)?;
        if near.is_some() {
            return Some(Meeting::Near(at));
        }
        let (graph, met) = figure.met(first, second, &positions).ok()?;
        let mut before = roots(&figure.difference(graph, &met)?);
        before.dedup();
        before.retain(|x| *x < at.x);
        Some(Meeting::Numbered(before.len() + 1))
    }

    /// Adds the points where the graph of a function meets another graph or something straight. Of two polynomials those are
    /// all of them. Otherwise it is the one nearest to `near`, and stays the one nearest to where it is now.
    pub fn add_graph_intersections(
        &mut self,
        first: ObjectId,
        second: ObjectId,
        near: Vec2,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        self.require_plane()?;
        for id in [first, second] {
            self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        }
        if first == second {
            return Err(GeometryError::NoIntersection);
        }
        let positions = self.positions();
        let figure = Figure::of(self);
        let (graph, met) = figure.met(first, second, &positions)?;
        let on_both = |x: f64| figure.graph_point(graph, x).filter(|p| met.reaches(*p));
        let mut points: Vec<(u8, Option<f64>, Vec2)> = match figure.difference(graph, &met) {
            Some(difference) => (figure.meetings(&difference, &met).into_iter().enumerate())
                .filter_map(|(i, x)| Some((i as u8, None, on_both(x)?)))
                .collect(),
            None => figure
                .nearest_meeting(graph, &met, near.x, &|(x, _)| on_both(x).is_some())
                .and_then(|(x, rises)| Some((u8::from(rises == Some(false)), Some(x), on_both(x)?)))
                .into_iter()
                .collect(),
        };
        if points.is_empty() {
            return Err(GeometryError::NoIntersection);
        }
        points.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
        points.dedup_by(|b, a| a.2 == b.2);
        let same = |a: Vec2, b: Vec2| a.distance(b) <= PARAMETER_TOLERANCE * a.length().max(1.0);
        let there: Vec<Vec2> = self
            .objects
            .iter()
            .filter(|o| {
                matches!(o.kind, ObjectKind::Intersection { first: a, second: b, .. }
                    if [a, b] == [first, second] || [a, b] == [second, first])
            })
            .filter_map(|o| positions.get(&o.id).copied())
            .collect();
        points.retain(|(.., p)| !there.iter().any(|q| same(*p, *q)));
        if points.is_empty() {
            return Err(refused("they have a point where they meet here already"));
        }
        points
            .into_iter()
            .map(|(index, near, _)| {
                self.push_object(ObjectKind::Intersection {
                    first,
                    second,
                    index,
                    near,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Parameter;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn slider(c: &mut Construction, value: f64) {
        c.set_parameter(Parameter {
            name: "k".into(),
            value,
            min: -100.0,
            max: 100.0,
            step: None,
        })
        .unwrap();
    }

    fn line(c: &mut Construction, a: Vec2, b: Vec2) -> ObjectId {
        let (a, b) = (c.add_point(a).unwrap(), c.add_point(b).unwrap());
        c.add_line(a, b).unwrap()
    }

    fn at(c: &Construction, ids: &[ObjectId]) -> Vec<Option<Vec2>> {
        ids.iter().map(|id| c.point_position(*id)).collect()
    }

    fn close(found: Option<Vec2>, wanted: Vec2) -> bool {
        found.is_some_and(|p| p.distance(wanted) < 1e-9)
    }

    #[test]
    fn a_polynomial_is_solved_whatever_its_roots_are() {
        let of = |roots: &[f64], by: f64| {
            roots
                .iter()
                .fold(vec![by], |p, r| product(&p, &[-r, 1.0]).unwrap())
        };
        for (wanted, by) in [
            (vec![3.0], 2.0),
            (vec![-1.0, 2.0], 1.0),
            (vec![-2.5, -2.0, 0.0, 0.25, 7.0], -3.0),
            (vec![-1000.0, 0.001, 1000.0], 1e-3),
            (vec![1.0, 1.0], 1.0),
            (vec![-3.0, 2.0, 2.0, 5.0], 1.0),
        ] {
            let found = roots(&of(&wanted, by));
            assert_eq!(found.len(), wanted.len(), "{wanted:?}: {found:?}");
            for (a, b) in found.iter().zip(&wanted) {
                assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{wanted:?}: {a}");
            }
        }
        // Nothing real, one that is real, a constant, and nothing at all.
        assert!(roots(&[1.0, 0.0, 1.0]).is_empty());
        assert_eq!(roots(&[-8.0, 0.0, 0.0, 1.0]), [2.0]);
        assert!(roots(&[5.0]).is_empty() && roots(&[0.0, 0.0]).is_empty());
        assert!(roots(&[f64::NAN, 1.0, 1.0]).is_empty());
    }

    #[test]
    fn two_polynomials_get_all_their_meetings_from_left_to_right() {
        let mut c = Construction::new();
        slider(&mut c, 0.0);
        let f = c.add_function("x^2").unwrap();
        c.set_label(f, Some("f".into())).unwrap();
        // It calls the other one, and its slider takes it past the place where they touch.
        let g = c.add_function("f(x) - (x - 1)^2 + k").unwrap();
        let made = c.add_graph_intersections(g, f, v(50.0, 0.0));
        assert!(made.is_ok(), "they touch: {made:?}");
        assert_eq!(made.unwrap().len(), 1);
        slider(&mut c, 4.0);
        let made = c.add_graph_intersections(f, g, v(0.0, 0.0)).unwrap();
        let [both, touching] = [made, c.objects().iter().map(|o| o.id).collect::<Vec<_>>()];
        assert_eq!(both.len(), 1, "the one on the left is there already");
        let ids = [touching[2], both[0]];
        for k in [4.0, 1.0, 1e-6, 0.0] {
            slider(&mut c, k);
            for (id, x) in ids.iter().zip([1.0 - k.sqrt(), 1.0 + k.sqrt()]) {
                let p = c.point_position(*id).unwrap();
                assert!(p.distance(v(x, x * x)) < 1e-9, "{k}: {p:?}");
            }
        }
        slider(&mut c, -1.0);
        assert_eq!(at(&c, &ids), [None, None]);
        assert!(c.add_graph_intersections(f, g, v(0.0, 0.0)).is_err());
        slider(&mut c, 4.0);
        assert!(close(at(&c, &ids)[1], v(3.0, 9.0)));
        // All of them are there.
        let error = c.add_graph_intersections(f, g, v(0.0, 0.0)).unwrap_err();
        assert!(error.to_string().contains("already"), "{error}");
        // Three at once; and a graph that is the same everywhere has no points where it meets.
        let cubic = c.add_function("x^3 - x + x^2").unwrap();
        let three = c.add_graph_intersections(f, cubic, v(0.0, 0.0)).unwrap();
        for (found, x) in at(&c, &three).into_iter().zip([-1.0, 0.0, 1.0]) {
            assert!(close(found, v(x, x * x)));
        }
        let same = c.add_function("x*x").unwrap();
        assert!(c.add_graph_intersections(f, same, v(0.0, 0.0)).is_err());
        assert!(c.add_graph_intersections(f, f, v(0.0, 0.0)).is_err());
    }

    #[test]
    fn a_parabola_is_met_by_lines_rays_and_segments() {
        let mut c = Construction::new();
        let f = c.add_function("x^2").unwrap();
        let slant = line(&mut c, v(0.0, 2.0), v(1.0, 3.0));
        let ids = c.add_graph_intersections(slant, f, v(0.0, 0.0)).unwrap();
        assert!(close(at(&c, &ids)[0], v(-1.0, 1.0)) && close(at(&c, &ids)[1], v(2.0, 4.0)));
        let upright = line(&mut c, v(3.0, -1.0), v(3.0, 5.0));
        let ids = c.add_graph_intersections(f, upright, v(0.0, 0.0)).unwrap();
        assert_eq!(at(&c, &ids), [Some(v(3.0, 9.0))]);
        // Only where the ray and the segment are.
        let (a, b) = (c.add_point(v(0.0, 1.0)), c.add_point(v(0.5, 1.0)));
        let (a, b) = (a.unwrap(), b.unwrap());
        let ray = c.add_ray(a, b).unwrap();
        let on_ray = c.add_graph_intersections(ray, f, v(-1.0, 1.0)).unwrap();
        assert!(on_ray.len() == 1 && close(at(&c, &on_ray)[0], v(1.0, 1.0)));
        let segment = c.add_segment(a, b).unwrap();
        assert!(c.add_graph_intersections(f, segment, v(1.0, 1.0)).is_err());
        c.move_point(b, v(1.5, 1.0)).unwrap();
        let on_segment = c.add_graph_intersections(f, segment, v(1.0, 1.0)).unwrap();
        assert!(close(at(&c, &on_segment)[0], v(1.0, 1.0)));
        c.move_point(b, v(0.5, 1.0)).unwrap();
        assert_eq!(at(&c, &on_segment), [None]);
        c.move_point(b, v(1.0, 1.0)).unwrap();
        assert!(close(at(&c, &on_segment)[0], v(1.0, 1.0)), "its end counts");
        // An equation of a line is a line, and a circle is none.
        let level = c.add_formula("y - 4 = 0").unwrap();
        assert_eq!(
            c.add_graph_intersections(level, f, v(0.0, 0.0))
                .unwrap()
                .len(),
            2
        );
        let circle = c.add_circle(a, b).unwrap();
        let error = c.add_graph_intersections(f, circle, v(1.0, 1.0));
        assert!(error.unwrap_err().to_string().contains("another graph"));
        assert!(c
            .add_graph_intersections(slant, level, v(0.0, 0.0))
            .is_err());
    }

    #[test]
    fn a_line_can_turn_past_the_vertical_through_a_meeting() {
        let mut c = Construction::new();
        let f = c.add_function("x^2").unwrap();
        let (a, b) = (c.add_point(v(1.0, 1.0)), c.add_point(v(2.0, 5.0)));
        let (a, b) = (a.unwrap(), b.unwrap());
        let turned = c.add_line(a, b).unwrap();
        let ids = c.add_graph_intersections(f, turned, v(0.0, 0.0)).unwrap();
        assert!(close(at(&c, &ids)[0], v(1.0, 1.0)) && close(at(&c, &ids)[1], v(3.0, 9.0)));
        for degrees in 70..=110 {
            let turn = f64::from(degrees).to_radians();
            c.move_point(b, v(1.0 + turn.cos(), 1.0 + turn.sin()))
                .unwrap();
            assert!(close(at(&c, &ids)[0], v(1.0, 1.0)), "{degrees}");
        }
        c.move_point(b, v(1.0, 9.0)).unwrap();
        assert_eq!(at(&c, &ids), [Some(v(1.0, 1.0)), None]);
        // Along a line that runs to the left the order is the other way round, but not for a file.
        c.move_point(b, v(-1.0, 1.5)).unwrap();
        let first = at(&c, &ids)[0].unwrap();
        assert!(close(Some(first), v(1.0, 1.0)));
        assert_eq!(c.graph_meeting(ids[0]), Some(Meeting::Numbered(2)));
        assert_eq!(c.graph_meeting(ids[1]), Some(Meeting::Numbered(1)));
        assert_eq!(c.graph_meeting(turned), None);
    }

    #[test]
    fn other_functions_meet_nearest_to_the_click() {
        let pi = std::f64::consts::PI;
        let mut c = Construction::new();
        slider(&mut c, 0.5);
        let f = c.add_function("sin(x)").unwrap();
        let level = c.add_function("k").unwrap();
        let near = |c: &mut Construction, x: f64| c.add_graph_intersections(f, level, v(x, 0.0));
        let rising = near(&mut c, 0.6).unwrap()[0];
        let falling = near(&mut c, 2.4).unwrap()[0];
        let far = near(&mut c, 100.0).unwrap()[0];
        assert!(near(&mut c, 0.4).is_err(), "it is there already");
        for k in [0.5, 0.0, -0.7, 0.99, 0.5] {
            slider(&mut c, k);
            let x = f64::asin(k);
            assert!(close(at(&c, &[rising])[0], v(x, k)), "{k}");
            assert!(close(at(&c, &[falling])[0], v(pi - x, k)), "{k}");
            let p = c.point_position(far).unwrap();
            assert!((p.x - 100.0).abs() < pi && (p.x.sin() - k).abs() < 1e-9);
        }
        // Where the graph only touches the line both are on the same place, and beyond it they are gone.
        slider(&mut c, 1.0);
        for p in at(&c, &[rising, falling]) {
            assert!(p.unwrap().distance(v(pi / 2.0, 1.0)) < 1e-6);
        }
        slider(&mut c, 1.1);
        assert_eq!(at(&c, &[rising, falling, far]), [None; 3]);
        assert_eq!(c.graph_meeting(rising), None);
        slider(&mut c, 0.5);
        assert!(close(at(&c, &[rising])[0], v(pi / 6.0, 0.5)));
        assert!(matches!(c.graph_meeting(rising), Some(Meeting::Near(p)) if p.y == 0.5));
        // Saved and opened, it is the same.
        let file = c.to_json().unwrap();
        let again = Construction::from_json(&file).unwrap();
        assert_eq!(again, c);
        assert_eq!(
            at(&again, &[rising, falling, far]),
            at(&c, &[rising, falling, far])
        );
    }

    #[test]
    fn poles_jumps_and_ends_are_told_from_meetings() {
        let mut c = Construction::new();
        let zero = line(&mut c, v(0.0, 0.0), v(1.0, 0.0));
        let half = line(&mut c, v(0.0, 0.5), v(1.0, 0.5));
        let mut meet = |text: &str, line: ObjectId, x: f64| {
            let f = c.add_function(text).unwrap();
            let made = c.add_graph_intersections(line, f, v(x, 0.0)).ok()?;
            c.point_position(made[0])
        };
        assert_eq!(meet("1/x", zero, 0.1), None);
        assert!(close(meet("1/x", half, 0.1), v(2.0, 0.5)));
        assert_eq!(meet("floor(x)", half, 0.9), None);
        assert!(close(meet("sqrt(x)", zero, 1.0), v(0.0, 0.0)));
        assert!(close(meet("sqrt(x)", half, 9.0), v(0.25, 0.5)));
        assert!(close(meet("ln(x)", zero, 5.0), v(1.0, 0.0)));
        // tan runs through its poles, and meets the axis between them.
        assert!(close(meet("tan(x)", zero, 1.5), v(0.0, 0.0)));
        // A dip through the line between two places that are looked at.
        let dip = meet("abs(x - 3) + 0.4999", half, 0.0).unwrap();
        assert!((dip.x - 2.9999).abs() < 1e-9);
        assert!(close(meet("abs(x - 3)", zero, 0.0), v(3.0, 0.0)));
    }

    #[test]
    fn a_meeting_of_graphs_is_kept_only_where_it_makes_sense() {
        let mut c = Construction::new();
        let f = c.add_function("sin(x)").unwrap();
        let g = c.add_function("x/2").unwrap();
        c.add_graph_intersections(f, g, v(2.0, 1.0)).unwrap();
        let a = line(&mut c, v(0.0, 0.0), v(1.0, 1.0));
        let b = line(&mut c, v(0.0, 1.0), v(1.0, 0.0));
        c.add_intersection(a, b, 0).unwrap();
        let file = c.to_json().unwrap();
        // One of two lines is saved as it always was.
        assert_eq!(file.matches("\"near\"").count(), 1);
        assert!(Construction::from_json(&file).is_ok());
        let value: serde_json::Value = serde_json::from_str(&file).unwrap();
        let tampered = |at: usize, key: &str, to: serde_json::Value| {
            let mut value = value.clone();
            value["objects"][at]["kind"]["data"][key] = to;
            Construction::from_json(&value.to_string())
        };
        assert!(tampered(2, "near", 1.0.into()).is_ok());
        assert!(tampered(2, "near", 1e300.into()).is_err());
        assert!(tampered(2, "index", 2.into()).is_err());
        assert!(tampered(2, "second", f.0.into()).is_err());
        let last = c.objects().len() - 1;
        assert!(tampered(last, "near", 1.0.into()).is_err());
        // Without a place it would have to be a polynomial: then there is no point, and no reason to refuse the file.
        let loose = tampered(2, "near", serde_json::Value::Null).unwrap();
        assert!(loose.point_position(loose.objects()[2].id).is_none());
    }
}
