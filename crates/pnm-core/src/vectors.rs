//! Sums, multiples and projections of vectors in the Euclidean plane.
//!
//! A vector is a segment drawn with an arrowhead. Nothing here is a new kind of object: every result is built from
//! points that are translated, scaled or dropped onto a line, so it follows the vectors it was made from. The points
//! that only help are hidden. A result may be the zero vector, now or later, and is still there.

use crate::export_marks::number;
use crate::{expr, Construction, Dash, GeometryError, ObjectId, ObjectKind, Style, Vec2};
use crate::{MAX_TRANSFORM_PARAMETER, RELATIVE_TOLERANCE};

fn refused(message: &str) -> GeometryError {
    GeometryError::Refused(message.into())
}

/// An arrow, a helping line: how the parts of a result are drawn.
fn arrow() -> Style {
    Style {
        arrow: true,
        ..Style::default()
    }
}

fn helping(dash: Dash) -> Style {
    Style {
        dash,
        opacity: Some(0.6),
        ..Style::default()
    }
}

impl Construction {
    /// The two ends of the vector `id`: a segment with an arrowhead.
    pub(crate) fn vector_ends(&self, id: ObjectId) -> Result<(ObjectId, ObjectId), GeometryError> {
        let object = self.get(id).ok_or(GeometryError::UnknownObject(id))?;
        match object.kind {
            ObjectKind::Segment { start, end }
                if object.style.as_ref().is_some_and(|s| s.arrow) =>
            {
                Ok((start, end))
            }
            _ => Err(refused("choose a vector: a segment with an arrowhead")),
        }
    }

    /// Where the vector `id` starts and what it is, or `None` while one of its ends is undefined.
    pub(crate) fn vector_value(&self, id: ObjectId) -> Option<(Vec2, Vec2)> {
        let (start, end) = self.vector_ends(id).ok()?;
        let from = self.point_position(start)?;
        Some((from, self.point_position(end)? - from))
    }

    /// Whether the vector `id` has no length: it is drawn as a small ring where it stands.
    pub fn is_zero_vector(&self, id: ObjectId) -> bool {
        self.vector_value(id)
            .is_some_and(|(from, v)| v.length() <= RELATIVE_TOLERANCE * from.length().max(1.0))
    }

    /// The name of a vector: its own, or those of its ends.
    pub(crate) fn vector_name(&self, id: ObjectId) -> String {
        let own = |id: ObjectId| self.get(id).and_then(|o| o.label.clone());
        let point = |id: ObjectId| own(id).unwrap_or_else(|| format!("P{}", id.0));
        own(id).unwrap_or_else(|| match self.vector_ends(id) {
            Ok((start, end)) => point(start) + &point(end),
            Err(_) => point(id),
        })
    }

    /// The value now of a scale factor: the formula `by` when there is one, else `factor`. `None` where it is
    /// undefined or out of range, or when a slider it names is gone.
    pub fn scale_factor(&self, factor: f64, by: Option<&str>) -> Option<f64> {
        let value = match by {
            None => factor,
            Some(by) => self.slider_formula(by).ok()?,
        };
        (value.abs() <= MAX_TRANSFORM_PARAMETER).then_some(value)
    }

    /// The value of a formula of sliders and numbers, such as `2k + 1`.
    fn slider_formula(&self, source: &str) -> Result<f64, GeometryError> {
        let (scope, earlier) = self.expr_context(None);
        let formula = expr::Expr::parse_in(source, &scope)?;
        if formula.mentions(&|e| matches!(e, expr::Expr::X)) {
            return Err(refused("a factor is made of numbers and sliders, not of x"));
        }
        Ok(formula.eval_in(f64::NAN, &self.expr_env(&earlier)))
    }

    /// `point` scaled about `center` by a formula of sliders, which it follows.
    pub fn add_dilation_by(
        &mut self,
        point: ObjectId,
        center: ObjectId,
        by: &str,
    ) -> Result<ObjectId, GeometryError> {
        let factor = self.slider_formula(by)?;
        let fixed = {
            let (scope, _) = self.expr_context(None);
            !expr::Expr::parse_in(by, &scope)?.mentions(&|e| {
                use expr::Expr::{Derived, User, Var};
                matches!(e, Var(_) | User(..) | Derived(..))
            })
        };
        if fixed {
            return self.add_dilation(point, center, factor);
        }
        self.defined_point(point)?;
        self.defined_point(center)?;
        if self.scale_factor(factor, None).is_none() {
            return Err(refused(&format!(
                "the factor {} is {} now",
                by.trim(),
                number(factor)
            )));
        }
        self.push_derived_point(ObjectKind::Dilate {
            point,
            center,
            factor,
            by: Some(by.trim().to_string()),
        })
    }

    /// A segment between two points that may stand in one place, as the ends of a zero vector do.
    fn push_part(
        &mut self,
        start: ObjectId,
        end: ObjectId,
        style: Style,
    ) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(ObjectKind::Segment { start, end })?;
        self.set_style(id, Some(style))?;
        Ok(id)
    }

    fn push_helper(&mut self, kind: ObjectKind) -> Result<ObjectId, GeometryError> {
        let id = self.push_object(kind)?;
        self.set_hidden(id, true)?;
        Ok(id)
    }

    /// `point + v`, hidden; the tip of `v` itself when it starts there.
    fn carried(
        &mut self,
        v: (ObjectId, ObjectId),
        point: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        if v.0 == point {
            return Ok(v.1);
        }
        self.push_helper(ObjectKind::Translate {
            point,
            from: v.0,
            to: v.1,
        })
    }

    /// The vector `v` drawn from `point`, unless it stands there already.
    fn copied(
        &mut self,
        v: (ObjectId, ObjectId),
        point: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        let tip = self.carried(v, point)?;
        if v.0 != point {
            self.push_part(
                point,
                tip,
                Style {
                    opacity: Some(0.6),
                    ..arrow()
                },
            )?;
        }
        Ok(tip)
    }

    /// The sum of two vectors, from the start of the first. By the parallelogram rule the second is drawn from there
    /// too and the sum is the diagonal; otherwise the second goes on from the tip of the first. Returns the sum.
    pub fn add_vector_sum(
        &mut self,
        u: ObjectId,
        v: ObjectId,
        parallelogram: bool,
    ) -> Result<ObjectId, GeometryError> {
        self.require_plane()?;
        let (u, v) = (self.vector_ends(u)?, self.vector_ends(v)?);
        if parallelogram {
            let side = self.copied(v, u.0)?;
            let tip = self.carried(v, u.1)?;
            self.push_part(u.1, tip, helping(Dash::Dashed))?;
            self.push_part(side, tip, helping(Dash::Dashed))?;
            self.push_part(u.0, tip, arrow())
        } else {
            let tip = self.copied(v, u.1)?;
            self.push_part(u.0, tip, arrow())
        }
    }

    /// The vector `u` times a number, drawn from the point `from`. The number is a formula of sliders.
    pub fn add_vector_multiple(
        &mut self,
        u: ObjectId,
        from: ObjectId,
        by: &str,
    ) -> Result<ObjectId, GeometryError> {
        self.require_plane()?;
        let u = self.vector_ends(u)?;
        self.defined_point(from)?;
        let tip = self.carried(u, from)?;
        let end = self.add_dilation_by(tip, from, by)?;
        self.set_hidden(end, true)?;
        self.push_part(from, end, arrow())
    }

    /// The projection of the vector `u` onto the line of the vector `v`: from the foot of its start to the foot of
    /// its tip.
    pub fn add_vector_projection(
        &mut self,
        u: ObjectId,
        v: ObjectId,
    ) -> Result<ObjectId, GeometryError> {
        self.require_plane()?;
        if self.is_zero_vector(v) {
            return Err(refused(
                "nothing can be projected onto the zero vector: it has no direction",
            ));
        }
        let (u, v) = (self.vector_ends(u)?, self.vector_ends(v)?);
        let line = self.push_part_line(v)?;
        let mut feet = [u.0, u.1];
        for foot in &mut feet {
            // An end that is an end of `v` stands on the line for good.
            if *foot == v.0 || *foot == v.1 {
                continue;
            }
            let from = *foot;
            let drop = self.push_helper(ObjectKind::Perpendicular {
                through: from,
                reference: line,
            })?;
            *foot = self.push_helper(ObjectKind::Intersection {
                first: line,
                second: drop,
                index: 0,
                near: None,
            })?;
            self.push_part(from, *foot, helping(Dash::Dashed))?;
        }
        self.push_part(feet[0], feet[1], arrow())
    }

    /// The whole line a vector lies on, drawn to show where a projection beyond its ends stands.
    fn push_part_line(&mut self, v: (ObjectId, ObjectId)) -> Result<ObjectId, GeometryError> {
        let line = self.push_object(ObjectKind::Line {
            start: v.0,
            end: v.1,
        })?;
        self.set_style(line, Some(helping(Dash::Dotted)))?;
        Ok(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::Quantity;
    use crate::{History, Parameter};

    fn vector(c: &mut Construction, from: (f64, f64), to: (f64, f64)) -> (ObjectId, ObjectId) {
        let a = c.add_point(Vec2::new(from.0, from.1)).unwrap();
        let b = c.add_point(Vec2::new(to.0, to.1)).unwrap();
        let id = c.add_segment(a, b).unwrap();
        c.set_style(id, Some(arrow())).unwrap();
        (id, b)
    }

    fn close(c: &Construction, id: ObjectId, from: (f64, f64), v: (f64, f64)) {
        let (at, value) = c.vector_value(id).expect("defined");
        let near = |p: Vec2, q: (f64, f64)| p.distance(Vec2::new(q.0, q.1)) < 1e-9;
        assert!(near(at, from) && near(value, v), "{at:?} {value:?}");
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
    fn both_rules_give_one_sum_and_it_follows_the_vectors() {
        for parallelogram in [true, false] {
            let mut c = Construction::new();
            let (u, tip) = vector(&mut c, (1.0, 1.0), (3.0, 2.0));
            let (v, _) = vector(&mut c, (-4.0, 0.0), (-3.0, 3.0));
            let sum = c.add_vector_sum(u, v, parallelogram).unwrap();
            close(&c, sum, (1.0, 1.0), (3.0, 4.0));
            c.move_point(tip, Vec2::new(1.0, 5.0)).unwrap();
            close(&c, sum, (1.0, 1.0), (1.0, 7.0));
            // v = -u: the sum is the zero vector, and the file still opens.
            c.move_point(tip, Vec2::new(0.0, -2.0)).unwrap();
            assert!(c.is_zero_vector(sum));
            let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
            assert!(back.is_zero_vector(sum));
        }
    }

    #[test]
    fn vectors_from_one_point_need_no_copies() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::ZERO).unwrap();
        let [a, b] = [(3.0, 0.0), (1.0, 2.0)].map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let [u, v] = [a, b].map(|p| {
            let id = c.add_segment(o, p).unwrap();
            c.set_style(id, Some(arrow())).unwrap();
            id
        });
        let before = c.objects().len();
        let sum = c.add_vector_sum(u, v, true).unwrap();
        close(&c, sum, (0.0, 0.0), (4.0, 2.0));
        // The far corner, two dashed sides and the sum.
        assert_eq!(c.objects().len() - before, 4);
        assert_eq!(c.objects().iter().filter(|o| o.hidden).count(), 1);
    }

    #[test]
    fn a_multiple_follows_its_slider_through_zero() {
        let mut c = Construction::new();
        let (u, _) = vector(&mut c, (1.0, 1.0), (3.0, 2.0));
        let o = c.add_point(Vec2::new(-1.0, 0.0)).unwrap();
        assert!(c.add_vector_multiple(u, o, "k").is_err());
        assert!(c.add_vector_multiple(u, o, "x").is_err());
        slider(&mut c, 2.0);
        let id = c.add_vector_multiple(u, o, "k/2 + 1").unwrap();
        close(&c, id, (-1.0, 0.0), (4.0, 2.0));
        slider(&mut c, -4.0);
        close(&c, id, (-1.0, 0.0), (-2.0, -1.0));
        slider(&mut c, -2.0);
        assert!(c.is_zero_vector(id));
        let mut back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        slider(&mut back, 0.0);
        close(&back, id, (-1.0, 0.0), (2.0, 1.0));
        // Without the slider there is no factor, and the file is still a file.
        assert!(back.remove_parameter("k").is_err());
        back.parameters.clear();
        assert_eq!(back.vector_value(id), None);
        assert!(Construction::from_json(&back.to_json().unwrap()).is_ok());
    }

    #[test]
    fn a_factor_without_a_slider_is_kept_as_a_number() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        let o = c.add_point(Vec2::ZERO).unwrap();
        let p = c.add_dilation_by(a, o, " 3/2 ").unwrap();
        assert_eq!(c.point_position(p), Some(Vec2::new(1.5, 0.0)));
        assert!(!c.to_json().unwrap().contains("\"by\""));
        assert!(c.add_dilation_by(a, o, "1/0").is_err());
    }

    #[test]
    fn a_projection_stands_on_the_line_and_needs_a_direction() {
        let mut c = Construction::new();
        let (u, tip) = vector(&mut c, (1.0, 2.0), (4.0, 6.0));
        let (v, end) = vector(&mut c, (0.0, 0.0), (2.0, 0.0));
        let p = c.add_vector_projection(u, v).unwrap();
        close(&c, p, (1.0, 0.0), (3.0, 0.0));
        // At right angles nothing is left of it.
        c.move_point(tip, Vec2::new(1.0, 5.0)).unwrap();
        assert!(c.is_zero_vector(p));
        c.move_point(end, Vec2::ZERO).unwrap();
        assert_eq!(c.vector_value(p), None);
        assert!(c.add_vector_projection(u, v).is_err());
        c.move_point(end, Vec2::new(0.0, -3.0)).unwrap();
        close(&c, p, (0.0, 2.0), (0.0, 3.0));
    }

    #[test]
    fn a_dot_product_is_measured_and_zero_for_the_zero_vector() {
        let mut c = Construction::new();
        let (u, tip) = vector(&mut c, (1.0, 1.0), (3.0, 2.0));
        let (v, _) = vector(&mut c, (0.0, 0.0), (1.0, 3.0));
        c.set_label(u, Some("u".into())).unwrap();
        let m = c.add_measure(Quantity::Dot, vec![u, v]).unwrap();
        let value = |c: &Construction| c.measurements(50.0)[0].value;
        assert_eq!(value(&c), Some(5.0));
        assert_eq!(c.measure_name(m), "u·P4P5");
        c.move_point(tip, Vec2::new(1.0, 1.0)).unwrap();
        assert_eq!(value(&c), Some(0.0));
        let svg = c.to_svg().unwrap();
        assert!(svg.contains("u·P4P5 = 0"), "{svg}");
        // A plain segment is not a vector.
        let a = c.add_point(Vec2::ZERO).unwrap();
        let s = c.add_segment(tip, a).unwrap();
        assert!(c.add_measure(Quantity::Dot, vec![u, s]).is_err());
    }

    #[test]
    fn a_result_is_one_step_to_undo_and_only_for_the_plane() {
        let mut c = Construction::new();
        let mut history = History::new();
        let (u, _) = vector(&mut c, (1.0, 1.0), (3.0, 2.0));
        let (v, _) = vector(&mut c, (0.0, 0.0), (1.0, 3.0));
        let before = c.to_json().unwrap();
        history
            .record_many(&mut c, |c| c.add_vector_sum(u, v, true))
            .unwrap();
        let after = c.to_json().unwrap();
        assert!(history.undo(&mut c));
        assert_eq!(c.to_json().unwrap(), before);
        assert!(history.redo(&mut c));
        assert_eq!(c.to_json().unwrap(), after);
        // What fails half-way leaves nothing behind.
        let o = c.add_point(Vec2::ZERO).unwrap();
        let before = c.to_json().unwrap();
        assert!(history
            .record_many(&mut c, |c| c.add_vector_multiple(u, o, "nothing"))
            .is_err());
        assert_eq!(c.to_json().unwrap(), before);
    }
}
