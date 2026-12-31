//! What creases are lines of. Every crease that brings a point onto a line touches the parabola with that focus and directrix;
//! onto a circle, an ellipse or a hyperbola. So the folds that do two such things at once are the common tangents of two
//! curves, and one crease that is folded again and again sweeps the curve out.

use std::collections::HashMap;

use crate::conic::Conic;
use crate::origami::{Crease, FoldCondition, Sheet};
use crate::{
    curve_of, dot, Construction, Curve, Figure, GeometryError, ObjectId, ObjectKind, Vec2,
    PARAMETER_TOLERANCE,
};

/// How many creases of a family are drawn.
const FAMILY: usize = 48;

/// What shows why the creases that do something are where they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reasons {
    pub curves: Vec<Reason>,
    /// For each point that is brought onto a line or a circle by the crease asked about: where it is, where the crease
    /// touches the curve, and where it lands. The first and the last are equally far from the one between.
    pub touches: Vec<[Vec2; 3]>,
}

/// A curve, as far as it is on the paper.
#[derive(Debug, Clone, PartialEq)]
pub struct Reason {
    /// `"parabola"`, `"ellipse"` or `"hyperbola"`, which the creases touch, or `"circle"`: where a point can land when the
    /// crease goes through its centre.
    pub name: &'static str,
    pub runs: Vec<Vec<Vec2>>,
}

impl Sheet {
    /// The pieces of a stroke that are on the paper.
    fn pieces(&self, points: &[Vec2]) -> Vec<Vec<Vec2>> {
        let mut out: Vec<Vec<Vec2>> = Vec::new();
        for pair in points.windows(2) {
            let (a, way) = (pair[0], pair[1] - pair[0]);
            if !way.is_valid() || way.length() <= 0.0 {
                continue;
            }
            let Some((low, high)) = self.chord(a, way) else {
                continue;
            };
            let (low, high) = (low.max(0.0), high.min(1.0));
            if low >= high {
                continue;
            }
            let from = if low == 0.0 { a } else { a + way * low };
            let to = if high == 1.0 { pair[1] } else { a + way * high };
            match out.last_mut() {
                Some(run) if run.last() == Some(&from) => run.push(to),
                _ => out.push(vec![from, to]),
            }
        }
        out
    }
}

/// A line or a circle a point is folded onto.
enum Goal {
    Line { at: Vec2, along: Vec2 },
    Circle { center: Vec2, radius: f64 },
}

impl Goal {
    /// The curve that every crease touches that brings `p` here.
    fn swept(&self, p: Vec2) -> Option<(&'static str, Conic)> {
        match *self {
            Self::Line { at, along } => Some(("parabola", Conic::parabola(p, at, at + along)?)),
            Self::Circle { center, radius } => {
                // On the way from the centre, and on the other side of it, half way between `p` and the circle.
                let away = p.distance(center);
                let out = if away > PARAMETER_TOLERANCE * radius {
                    (p - center) * (1.0 / away)
                } else {
                    Vec2::new(1.0, 0.0)
                };
                let through = (p + center + out * radius) * 0.5;
                if away < radius {
                    Some(("ellipse", Conic::ellipse(center, p, through)?))
                } else {
                    Some(("hyperbola", Conic::hyperbola(center, p, through)?))
                }
            }
        }
    }

    /// Where a crease that brings something to `landing` touches the curve.
    fn touched(&self, crease: &Crease, landing: Vec2) -> Option<Vec2> {
        let way = match *self {
            Self::Line { along, .. } => Vec2::new(-along.y, along.x),
            Self::Circle { center, .. } => landing - center,
        };
        let rate = dot(crease.normal, way);
        if rate.abs() <= PARAMETER_TOLERANCE * way.length() {
            return None;
        }
        Some(landing - way * (crease.side(landing) / rate)).filter(|p| p.is_valid())
    }
}

impl Construction {
    /// The curves that show why the folds that do what `conditions` say are where they are, and where `crease` touches them.
    pub fn fold_reasons(&self, conditions: &[FoldCondition], crease: Option<&Crease>) -> Reasons {
        let mut out = Reasons::default();
        let Some(sheet) = self.paper_sheet() else {
            return out;
        };
        let positions = self.positions();
        let index = Figure::of(self);
        let brought = |condition: &FoldCondition| {
            let FoldCondition::Onto { point, target } = condition else {
                return None;
            };
            let goal = match curve_of(&index, *target, &positions, false)? {
                Curve::Straight {
                    origin, direction, ..
                } => Goal::Line {
                    at: origin,
                    along: direction * (1.0 / direction.length()),
                },
                Curve::Circle { center, radius } => Goal::Circle { center, radius },
                Curve::Conic(_) => return None,
            };
            Some((*positions.get(point)?, goal))
        };
        let mut add = |name, points: &[Vec2]| {
            let runs = sheet.pieces(points);
            if !runs.is_empty() {
                out.curves.push(Reason { name, runs });
            }
        };
        for (p, goal) in conditions.iter().filter_map(brought) {
            if let Some((name, conic)) = goal.swept(p) {
                add(name, &conic.samples());
            }
            for condition in conditions {
                let FoldCondition::Through { point } = condition else {
                    continue;
                };
                // The crease goes through a point, so whatever it moves stays as far from there.
                let Some(center) = positions.get(point) else {
                    continue;
                };
                if let Some(circle) = Conic::ellipse(*center, *center, p) {
                    add("circle", &circle.samples());
                }
            }
        }
        if let Some(crease) = crease {
            for (p, goal) in conditions.iter().filter_map(brought) {
                let landing = crease.image(p);
                let touched = goal.touched(crease, landing);
                out.touches
                    .extend(touched.filter(|x| sheet.holds(*x)).map(|x| [p, x, landing]));
            }
        }
        out
    }

    /// The stretch of a line that is on the paper; all of it in another geometry.
    pub(crate) fn stretch_on(
        sheet: Option<&Sheet>,
        (origin, direction): (Vec2, Vec2),
        (min, max): (f64, f64),
    ) -> Option<(f64, f64)> {
        match sheet {
            Some(sheet) if min.is_infinite() || max.is_infinite() => {
                let (low, high) = sheet.chord(origin, direction)?;
                let (low, high) = (low.max(min), high.min(max));
                (low < high).then_some((low, high))
            }
            _ => Some((min, max)),
        }
    }

    /// Creases of the families whose envelopes are shown, each from edge to edge of the paper.
    pub fn swept_creases(&self) -> Vec<(ObjectId, Vec<[Vec2; 2]>)> {
        let Some(sheet) = self.paper_sheet() else {
            return Vec::new();
        };
        let shown = self.objects.iter().filter(|o| !o.hidden);
        shown
            .filter_map(|object| {
                let ObjectKind::Envelope { path, mover } = object.kind else {
                    return None;
                };
                self.get(path)
                    .filter(|o| matches!(o.kind, ObjectKind::Fold { folded: None, .. }))?;
                let at = self.objects.iter().position(|o| o.id == mover)?;
                let ObjectKind::PointOn {
                    curve, parameter, ..
                } = self.objects[at].kind
                else {
                    return None;
                };
                let (low, high) = self.mover_range(curve, parameter)?;
                let mut work = self.clone();
                let creases = (0..=FAMILY).filter_map(|i| {
                    work.objects[at].kind = ObjectKind::PointOn {
                        curve,
                        parameter: low + (high - low) * i as f64 / FAMILY as f64,
                        near: None,
                    };
                    let crease = work.crease(path)?;
                    let (foot, along) = (crease.foot(Vec2::ZERO), crease.along());
                    let (low, high) = sheet.chord(foot, along)?;
                    Some([foot + along * low, foot + along * high])
                });
                Some((object.id, creases.collect()))
            })
            .collect()
    }

    /// Folds `point` onto `target` at one place near `near`, and lets that place run along: the moving point, its crease, and
    /// the curve the creases touch, which is returned.
    pub fn add_fold_trace(
        &mut self,
        point: ObjectId,
        target: ObjectId,
        near: Vec2,
    ) -> Result<ObjectId, GeometryError> {
        let mover = self.add_point_on(target, near)?;
        let conditions = vec![FoldCondition::Onto {
            point,
            target: mover,
        }];
        let path = self.add_fold(conditions, 0)?;
        self.add_envelope(path, mover)
    }

    /// Adds the line whose equation was typed on a sheet of paper, as `x = 2` or `y = x/2 + 1`.
    pub(crate) fn add_line_on_paper(&mut self, text: &str) -> Result<ObjectId, GeometryError> {
        let refused = || {
            GeometryError::Refused(
                "on paper an equation is that of a straight line, such as x = 2 or y = x/2 + 1"
                    .into(),
            )
        };
        if crate::expr::inequalities(text).is_some() {
            return Err(refused());
        }
        let text = match text.split_once('=') {
            None => format!("y = {}", text.trim()),
            Some(_) => text.trim().to_string(),
        };
        let read = crate::expr::Expr::parse_relation(&text, &self.expr_context(None).0);
        let names = match (read, self.named_equations(&text)) {
            (Ok(_), _) => Vec::new(),
            (Err(_), Some(named)) => named?.into_iter().flat_map(|(_, names, _)| names).collect(),
            (Err(error), None) => return Err(error.into()),
        };
        let id = self.add_equation(text, names, crate::expr::Relation::Equal)?;
        let line = |c: &Self| {
            let positions: HashMap<ObjectId, Vec2> = c.positions();
            // One that is no line only for the values its sliders have now can stay.
            !c.is_bent_equation(id)
                && c.linear_of(id, &positions)
                    .is_none_or(|l| l[0] != 0.0 || l[1] != 0.0)
        };
        if line(self) {
            return Ok(id);
        }
        self.objects.pop();
        self.next_id -= 1;
        Err(refused())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Parameter;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn side(c: &Construction, i: u8) -> ObjectId {
        (c.objects.iter())
            .find(|o| matches!(o.kind, ObjectKind::PaperEdge { index } if index == i))
            .unwrap()
            .id
    }

    #[test]
    fn creases_touch_the_curve_that_is_shown_and_the_two_lengths_are_equal() {
        let mut c = Construction::new_origami();
        let p = c.add_point(at(0.7, -1.2)).unwrap();
        let middle = c.add_point(at(-0.5, 0.4)).unwrap();
        let rim = c.add_point(at(2.5, 0.4)).unwrap();
        let near = c.add_circle(middle, rim).unwrap();
        let small = c.add_point(at(0.1, 0.4)).unwrap();
        let far = c.add_circle(middle, small).unwrap();
        for (target, name, q) in [
            (side(&c, 0), "parabola", at(3.0, -3.0)),
            (near, "ellipse", at(3.0, -3.0)),
            (far, "hyperbola", at(1.7, 0.8)),
        ] {
            let q = c.add_point(q).unwrap();
            let conditions = [
                FoldCondition::Onto { point: p, target },
                FoldCondition::Through { point: q },
            ];
            let folds = c.fold_choices(&conditions).unwrap();
            assert!(!folds.is_empty(), "{name}");
            let curve = curve_of(&Figure::of(&c), target, &c.positions(), false).unwrap();
            for fold in folds {
                let why = c.fold_reasons(&conditions, Some(&fold.crease));
                let names: Vec<_> = why.curves.iter().map(|r| r.name).collect();
                assert_eq!(names, [name, "circle"]);
                for [from, touch, to] in why.touches {
                    assert!((from.distance(touch) - to.distance(touch)).abs() < 1e-9);
                    assert!(fold.crease.side(touch).abs() < 1e-9);
                    // It is on the curve: as far from the goal as from the focus.
                    let gap = match curve {
                        Curve::Straight {
                            origin, direction, ..
                        } => crate::cross(direction, touch - origin).abs() / direction.length(),
                        Curve::Circle { center, radius } => {
                            // The other branch of a hyperbola touches where the far side of the circle is brought.
                            let away = touch.distance(center);
                            let far = away + radius;
                            if (far - touch.distance(from)).abs() < 1e-9 {
                                far
                            } else {
                                (away - radius).abs()
                            }
                        }
                        Curve::Conic(_) => unreachable!(),
                    };
                    assert!((gap - touch.distance(from)).abs() < 1e-9, "{name}");
                }
                // Nothing of the curve is on the other side of a line that only touches it.
                if name != "hyperbola" {
                    let sides = why.curves[0].runs.iter().flatten();
                    let sides: Vec<f64> = sides.map(|x| fold.crease.side(*x)).collect();
                    assert!(
                        sides.iter().all(|s| *s < 1e-6) || sides.iter().all(|s| *s > -1e-6),
                        "{name}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_trace_sweeps_out_the_parabola() {
        let mut c = Construction::new_origami();
        let p = c.add_point(at(0.0, -2.0)).unwrap();
        let bottom = side(&c, 0);
        let curve = c.add_fold_trace(p, bottom, at(1.0, -4.0)).unwrap();
        c.validate().unwrap();
        let run = &c.conic_geometries()[&curve];
        assert!(run.len() > 200);
        // Focus (0, -2) and directrix y = -4: x^2 = 4 (y + 3).
        for q in run.iter().filter(|q| q.is_finite()) {
            // It is put together from the places where neighbouring creases meet.
            assert!((q.x * q.x / 4.0 - 3.0 - q.y).abs() < 1e-4, "{q:?}");
        }
        let families = c.swept_creases();
        assert_eq!(families.len(), 1);
        assert!(families[0].1.len() > 40);
        let sheet = c.paper_sheet().unwrap();
        for [a, b] in &families[0].1 {
            assert!(sheet.holds(*a) && sheet.holds(*b));
        }
        c.set_hidden(curve, true).unwrap();
        assert!(c.swept_creases().is_empty());
    }

    #[test]
    fn a_line_is_typed_on_paper_and_folded_onto() {
        let mut c = Construction::new_origami();
        let slider = |value| Parameter {
            name: "a".into(),
            value,
            min: -5.0,
            max: 5.0,
            step: None,
        };
        c.set_parameter(slider(1.0)).unwrap();
        let count = c.objects.len();
        for wrong in [
            "x^2 + y^2 = 4",
            "sin(x)",
            "x < 2",
            "1 = 2",
            "x y = 1",
            "k x",
        ] {
            assert!(c.add_formula(wrong).is_err(), "{wrong}");
            assert!(c.check_formula(wrong).is_err(), "{wrong}");
        }
        assert_eq!(c.objects.len(), count);
        let level = c.add_formula("y = -a").unwrap();
        let upright = c.add_formula("x = -2a").unwrap();
        let slant = c.add_formula("x/2 + a").unwrap();
        c.validate().unwrap();
        // They end where the paper does.
        let ends = |c: &Construction, id| {
            let line = c.straight_geometries()[&id];
            [line.min, line.max].map(|t| line.origin + line.direction * t)
        };
        let [a, b] = ends(&c, level);
        assert!((a.y + 1.0).abs() < 1e-12 && (a.distance(b) - 8.0).abs() < 1e-12);
        assert!(ends(&c, slant)
            .iter()
            .all(|p| (p.y - p.x / 2.0 - 1.0).abs() < 1e-12));
        let p = c.add_formula("P = (0, a)").unwrap();
        let q = c.add_formula("Q = (a, -a)").unwrap();
        // Two parabolas, and their common tangents.
        let both = vec![
            FoldCondition::Onto {
                point: p,
                target: level,
            },
            FoldCondition::Onto {
                point: q,
                target: upright,
            },
        ];
        let folds = c.fold_choices(&both).unwrap();
        assert!(!folds.is_empty());
        let fold = c.add_fold(both, folds[0].index).unwrap();
        c.set_parameter(slider(1.5)).unwrap();
        let crease = c.crease(fold).unwrap();
        assert!((crease.image(c.point_position(p).unwrap()).y + 1.5).abs() < 1e-9);
        // A line that is not on the paper is not drawn.
        c.set_parameter(slider(4.5)).unwrap();
        assert!(!c.straight_geometries().contains_key(&level));
    }
}
