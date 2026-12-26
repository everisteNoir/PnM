//! Objects drawn from what they hold rather than constructed: texts and parametric curves.
//! Both belong to the Euclidean plane.

use crate::{
    expr, live, Construction, GeometryError, ObjectId, ObjectKind, Vec2, MAX_ABS_COORDINATE,
};
use std::collections::BTreeMap;

/// Longest text object, in characters.
pub const MAX_TEXT_CHARS: usize = 2000;
/// Points computed along a parametric curve.
const CURVE_STEPS: u32 = 600;

fn invalid(message: &str) -> GeometryError {
    GeometryError::InvalidProject(message.into())
}

impl Construction {
    /// A text whose lower left corner is at `position`, or `position` away from the point `anchor`,
    /// which it follows.
    pub fn add_text(
        &mut self,
        content: &str,
        position: Vec2,
        anchor: Option<ObjectId>,
    ) -> Result<ObjectId, GeometryError> {
        check_text(content, position)?;
        if let Some(anchor) = anchor {
            if !self.get(anchor).is_some_and(|o| o.kind.is_point()) {
                return Err(GeometryError::ExpectedPoint(anchor));
            }
        }
        self.push_object(ObjectKind::Text {
            content: content.into(),
            position,
            anchor,
            live: live::is_live(content),
            math: content.contains('$'),
            space: live::is_live(content) && !self.solids.is_empty(),
        })
    }

    pub fn is_text(&self, id: ObjectId) -> bool {
        matches!(self.get(id).map(|o| &o.kind), Some(ObjectKind::Text { .. }))
    }

    /// Changes what a text says.
    pub fn set_text(&mut self, id: ObjectId, content: &str) -> Result<(), GeometryError> {
        let with_space = !self.solids.is_empty();
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or(GeometryError::UnknownObject(id))?;
        let ObjectKind::Text {
            content: slot,
            position,
            live: slot_live,
            math,
            space,
            ..
        } = &mut object.kind
        else {
            return Err(invalid("only a text can be rewritten"));
        };
        check_text(content, *position)?;
        *slot = content.into();
        *slot_live = live::is_live(content);
        *math = content.contains('$');
        *space = *slot_live && with_space;
        Ok(())
    }

    /// The lower left corner of each text; a text whose anchor is undefined is left out.
    pub fn text_positions(&self) -> BTreeMap<ObjectId, Vec2> {
        if !self
            .objects
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::Text { .. }))
        {
            return BTreeMap::new();
        }
        let (positions, view) = (self.positions(), self.view_map());
        self.objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Text {
                    position,
                    anchor: None,
                    ..
                } => Some((o.id, *position)),
                ObjectKind::Text {
                    position,
                    anchor: Some(anchor),
                    ..
                } => positions
                    .get(anchor)
                    .map(|at| (o.id, view.anchor(*at) + *position)),
                _ => None,
            })
            .collect()
    }

    /// The curve `(x(parameter), y(parameter))` for the parameter from `from` to `to`; the formulas
    /// may use sliders and functions of the document.
    pub fn add_parametric(
        &mut self,
        x: &str,
        y: &str,
        parameter: &str,
        from: f64,
        to: f64,
    ) -> Result<ObjectId, GeometryError> {
        let kind = ObjectKind::Parametric {
            x: x.into(),
            y: y.into(),
            parameter: parameter.into(),
            from,
            to,
        };
        self.check_parametric(&kind, None)?;
        self.push_object(kind)
    }

    pub(crate) fn check_parametric(
        &self,
        kind: &ObjectKind,
        id: Option<ObjectId>,
    ) -> Result<(), GeometryError> {
        let ObjectKind::Parametric {
            x,
            y,
            parameter,
            from,
            to,
        } = kind
        else {
            return Ok(());
        };
        let named = !parameter.is_empty()
            && parameter.len() <= 16
            && parameter.chars().all(char::is_alphabetic)
            && !matches!(parameter.as_str(), "x" | "y")
            && !expr::is_reserved(parameter);
        if !named {
            return Err(invalid("the parameter of a curve needs a name such as t"));
        }
        if !(from.is_finite() && to.is_finite() && from < to && (to - from) <= MAX_ABS_COORDINATE) {
            return Err(invalid(
                "a curve needs a range from a smaller to a larger number",
            ));
        }
        let (mut scope, _) = self.expr_context(id);
        scope.params.push(parameter.clone());
        expr::Expr::parse_in(x, &scope)?;
        expr::Expr::parse_in(y, &scope)?;
        Ok(())
    }

    /// Every parametric curve as points along it; `NaN` points break it where it is undefined.
    pub(crate) fn parametric_runs(&self) -> Vec<(ObjectId, Vec<Vec2>)> {
        self.objects
            .iter()
            .filter_map(|object| {
                let ObjectKind::Parametric {
                    x,
                    y,
                    parameter,
                    from,
                    to,
                } = &object.kind
                else {
                    return None;
                };
                let (mut scope, earlier) = self.expr_context(Some(object.id));
                scope.params.push(parameter.clone());
                let env = self.expr_env(&earlier);
                let [x, y] = [x, y].map(|part| {
                    let formula = expr::Expr::parse_in(part, &scope).ok()?;
                    Some(formula.program_along(parameter, &env))
                });
                let (x, y) = (x?, y?);
                let (x, y) = (x.along(), y.along());
                let run = (0..=CURVE_STEPS)
                    .map(|i| {
                        let t = from + (to - from) * f64::from(i) / f64::from(CURVE_STEPS);
                        let p = Vec2::new(x(t), y(t));
                        if p.is_valid() {
                            p
                        } else {
                            Vec2::new(f64::NAN, f64::NAN)
                        }
                    })
                    .collect();
                Some((object.id, run))
            })
            .collect()
    }
}

fn check_text(content: &str, position: Vec2) -> Result<(), GeometryError> {
    if content.trim().is_empty() || content.chars().count() > MAX_TEXT_CHARS {
        return Err(invalid("a text needs 1 to 2000 characters"));
    }
    if !position.is_valid() {
        return Err(GeometryError::InvalidCoordinate);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_follows_its_point_and_is_dragged_and_rewritten() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        let free = c.add_text("title", Vec2::new(0.0, 3.0), None).unwrap();
        let held = c.add_text("A", Vec2::new(0.2, 0.3), Some(a)).unwrap();
        c.move_point(a, Vec2::new(4.0, 1.0)).unwrap();
        assert_eq!(c.text_positions()[&held], Vec2::new(4.2, 1.3));
        c.move_point(held, Vec2::new(5.0, 2.0)).unwrap();
        assert_eq!(c.text_positions()[&held], Vec2::new(5.0, 2.0));
        c.move_point(free, Vec2::new(-1.0, 0.0)).unwrap();
        c.set_text(free, "new title").unwrap();
        assert!(c.set_text(free, "  ").is_err());
        assert!(c.set_text(a, "no").is_err());
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        c.remove_object(a).unwrap();
        assert!(c.get(held).is_none() && c.get(free).is_some());
    }

    #[test]
    fn a_curve_may_be_made_of_integrals_and_derivatives() {
        let mut c = Construction::new();
        c.add_formula("f(x) = x^3").unwrap();
        // The spiral of Cornu, and a curve whose integrand has the parameter in it.
        let spiral = ("integral(cos(x^2), 0, t)", "integral(sin(x^2), 0, t)");
        c.add_parametric(spiral.0, spiral.1, "t", 0.0, 2.0).unwrap();
        c.add_parametric("f'(t)", "integral(t x, 0, 1) + t", "t", 0.0, 2.0)
            .unwrap();
        let runs = c.parametric_runs();
        let end = |k: usize| *runs[k].1.last().unwrap();
        assert!(end(0).distance(Vec2::new(0.461_461_462, 0.804_776_489)) < 1e-8);
        assert!(end(1).distance(Vec2::new(12.0, 3.0)) < 1e-9);
    }

    #[test]
    fn a_parametric_curve_is_sampled_over_its_range() {
        let mut c = Construction::new();
        let id = c
            .add_parametric("2cos(t)", "2sin(t)", "t", 0.0, std::f64::consts::TAU)
            .unwrap();
        let shapes = c.conic_geometries();
        for p in &shapes[&id] {
            assert!((p.x.hypot(p.y) - 2.0).abs() < 1e-9);
        }
        assert!(c.add_parametric("t", "t", "x", 0.0, 1.0).is_err());
        assert!(c.add_parametric("t", "u", "t", 0.0, 1.0).is_err());
        assert!(c.add_parametric("t", "t", "t", 1.0, 0.0).is_err());
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
