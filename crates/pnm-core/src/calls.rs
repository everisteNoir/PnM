//! Which formulas call which functions of the document. A formula names a function by its label, as in `f(x) + g'(2x)`, so
//! the objects built on a function are found here, and the formulas are written anew when it gets another name.

use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::expr::{self, Expr, Scope, MAX_EXPRESSION_CHARS};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind};

/// The functions of the document `formula` calls, by name.
fn called(formula: &Expr) -> BTreeSet<String> {
    let names = RefCell::new(BTreeSet::new());
    formula.mentions(&|e| {
        if let Expr::User(name, _) | Expr::Derived(name, ..) = e {
            names.borrow_mut().insert(name.clone());
        }
        false
    });
    names.into_inner()
}

impl ObjectKind {
    /// The formulas an object keeps, as they are written.
    pub(crate) fn written_formulas(&mut self) -> Vec<&mut String> {
        match self {
            Self::Function { expression } | Self::Implicit { expression, .. } => vec![expression],
            Self::Parametric { x, y, .. } | Self::PointAt { x, y, .. } => vec![x, y],
            Self::Dilate { by: Some(by), .. } => vec![by],
            Self::GraphArea(area) => area.formulas_mut(),
            _ => Vec::new(),
        }
    }
}

impl Construction {
    /// The formulas of an object, read with the names of `scope`.
    pub(crate) fn formulas_of(&self, object: &GeometryObject, scope: &Scope) -> Vec<Expr> {
        let read = |source: &str, scope: &Scope| Expr::parse_in(source, scope).ok();
        match &object.kind {
            ObjectKind::Function { expression } => read(expression, scope).into_iter().collect(),
            ObjectKind::Dilate { by: Some(by), .. } => read(by, scope).into_iter().collect(),
            ObjectKind::Implicit { expression, refs } => {
                let formula = if refs.is_empty() {
                    Expr::parse_relation(expression, scope).ok()
                } else {
                    self.named_formula(object.id, scope)
                };
                formula.map(|(formula, _)| formula).into_iter().collect()
            }
            ObjectKind::Parametric {
                x, y, parameter, ..
            } => {
                let mut scope = scope.clone();
                scope.params.push(parameter.clone());
                [x, y].iter().filter_map(|s| read(s, &scope)).collect()
            }
            ObjectKind::PointAt { x, y, refs } => {
                if refs.is_empty() {
                    [x, y].iter().filter_map(|s| read(s, scope)).collect()
                } else {
                    self.named_numbers(object.id, scope)
                }
            }
            ObjectKind::GraphArea(area) => {
                let mut all: Vec<Expr> = if area.refs.is_empty() {
                    let numbers = area.numbers();
                    numbers.into_iter().filter_map(|s| read(s, scope)).collect()
                } else {
                    self.named_numbers(object.id, scope)
                };
                all.extend(area.choice(scope));
                all
            }
            _ => Vec::new(),
        }
    }

    /// Every object whose formulas call functions, each with one of those.
    pub(crate) fn calls(&self) -> Vec<(ObjectId, ObjectId)> {
        let is_function = |o: &GeometryObject| matches!(o.kind, ObjectKind::Function { .. });
        if !(self.objects.iter()).any(|o| is_function(o) && o.label.is_some()) {
            return Vec::new();
        }
        let mut scope = Scope {
            params: self.parameters.iter().map(|p| p.name.clone()).collect(),
            ..Scope::default()
        };
        let (mut named, mut all) = (Vec::new(), Vec::new());
        for object in &self.objects {
            let formulas = self.formulas_of(object, &scope);
            let names: BTreeSet<String> = formulas.iter().flat_map(called).collect();
            for name in names {
                let of = named.iter().rev().find(|(called, _)| *called == name);
                all.extend(of.map(|(_, id)| (object.id, *id)));
            }
            if is_function(object) && !formulas.is_empty() {
                if let Some(name) = &object.label {
                    scope.functions.push(name.clone());
                    named.push((name.clone(), object.id));
                }
            }
        }
        all
    }

    pub(crate) fn is_called(&self, id: ObjectId) -> bool {
        self.calls().iter().any(|(_, of)| *of == id)
    }

    /// Makes `rename` give the function `id` another name, and writes it in every formula that calls it. Nothing changes when a
    /// formula would then mean something else.
    pub(crate) fn renaming_calls(
        &mut self,
        id: ObjectId,
        rename: impl FnOnce(&mut Self) -> Result<(), GeometryError>,
    ) -> Result<(), GeometryError> {
        let function = |o: &&GeometryObject| matches!(o.kind, ObjectKind::Function { .. });
        let Some(before) = self.get(id).filter(function).map(|o| o.label.clone()) else {
            return rename(self);
        };
        let (calls, kept) = (self.calls(), self.clone());
        let callers: BTreeSet<ObjectId> = (calls.iter().filter(|(_, of)| *of == id))
            .map(|(by, _)| *by)
            .collect();
        let turned = before.as_deref().filter(|name| self.turns(name));
        rename(self)?;
        let after = self.get(id).and_then(|o| o.label.clone());
        if before == after {
            return Ok(());
        }
        if let (Some(old), Some(new)) = (&before, &after) {
            for object in self.objects.iter_mut().filter(|o| callers.contains(&o.id)) {
                for formula in object.kind.written_formulas() {
                    let written = expr::with_call(formula, old, new);
                    if written.chars().count() <= MAX_EXPRESSION_CHARS {
                        *formula = written;
                    }
                }
            }
        }
        if turned.is_none() && self.calls() == calls {
            return Ok(());
        }
        let user = |id: &ObjectId| {
            let label = kept.get(*id).and_then(|o| o.label.clone());
            label.unwrap_or_else(|| format!("#{}", id.0))
        };
        let old = before.clone().unwrap_or_default();
        let error = match (turned, callers.first()) {
            (Some(_), _) => format!("{old} is used by a solid in space, so it keeps its name"),
            (None, Some(by)) => format!(
                "{old} is used by {}: give it a name that no other function has and a formula can call",
                user(by)
            ),
            (None, None) => format!(
                "another function is called {} already, and formulas use it",
                after.unwrap_or_default()
            ),
        };
        *self = kept;
        Err(GeometryError::Refused(error))
    }

    /// Whether a formula of an object in space calls the function `name`.
    fn turns(&self, name: &str) -> bool {
        let (scope, _) = self.expr_context(None);
        self.solids.iter().any(|s| {
            let formulas = s.kind.formulas();
            let read =
                |f: &&str| Expr::parse_in(f, &scope).is_ok_and(|e| called(&e).contains(name));
            formulas.iter().any(read)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{History, Vec2};

    fn formula(c: &Construction, id: ObjectId) -> String {
        let mut kind = c.get(id).unwrap().kind.clone();
        kind.written_formulas()
            .into_iter()
            .map(|f| f.clone())
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn add(c: &mut Construction, text: &str) -> ObjectId {
        c.add_formula(text)
            .unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    #[test]
    fn a_function_goes_by_the_name_it_is_written_with() {
        let mut c = Construction::new();
        let f = add(&mut c, "f(x) = x^2");
        assert_eq!(c.get(f).unwrap().label.as_deref(), Some("f"));
        let g = add(&mut c, "f'(x)");
        assert_eq!(c.get(g).unwrap().label, None);
        let value = |id, x| c.function_samples(id, x, x + 1.0, 2).unwrap()[0].1;
        assert_eq!(value(g, 3.0), 6.0);
        // The name is taken: the second one is a graph without a name.
        let again = add(&mut c, "f(x) = x^3");
        assert_eq!(c.get(again).unwrap().label, None);
        for (text, message) in [
            ("g(x) = g'(x) + 1", "g cannot be made from itself"),
            ("g(x) = 2g(x)", "g cannot be made from itself"),
            ("h'(x)", "unknown name 'h'"),
            ("f'", "write f'(x)"),
            ("sin'(x)", "write f(x) = sin(x) first, and then f'(x)"),
            (
                "integral(f, 1)",
                "integral(f, a, b) takes a function and the two ends",
            ),
        ] {
            let error = c.add_formula(text).unwrap_err().to_string();
            assert!(error.contains(message), "{text}: {error}");
        }
    }

    #[test]
    fn formulas_take_over_the_new_name_of_a_function() {
        let mut c = Construction::new();
        let f = add(&mut c, "f(x) = x^2");
        let g = add(
            &mut c,
            "g(x) = f(x) + f'(2x) - integral(f, 0, x) + integral(f', 0, 1) + exp(0)",
        );
        let curve = add(&mut c, "y^2 = f(x) + 1");
        let mut history = History::default();
        let before = c.clone();
        history.record_label(&mut c, f, Some("h".into())).unwrap();
        assert_eq!(
            formula(&c, g),
            "g(x) = h(x) + h'(2x) - integral(h, 0, x) + integral(h', 0, 1) + exp(0)"
        );
        assert_eq!(formula(&c, curve), "y^2 = h(x) + 1");
        assert!(Construction::from_json(&c.to_json().unwrap()).is_ok());
        history.undo(&mut c);
        assert_eq!(c.objects, before.objects);
        // Names under which the formulas could not call it, or would call another one.
        for name in ["my f", "g", "sin"] {
            assert!(c.set_label(f, Some(name.into())).is_err(), "{name}");
            assert_eq!(c.objects, before.objects);
        }
        assert!(c.set_label(f, None).is_err());
        // Nothing calls g, but the curve after it would call it instead of f.
        assert!(c.set_label(g, Some("f".into())).is_err());
        assert!(c.set_label(g, Some("my g".into())).is_ok());
    }

    #[test]
    fn what_calls_a_function_goes_with_it() {
        let mut c = Construction::new();
        let f = add(&mut c, "f(x) = x^2");
        let g = add(&mut c, "g(x) = f'(x)");
        let h = add(&mut c, "h(x) = g(x) + 1");
        let other = add(&mut c, "x + 1");
        let p = c.add_point_on(h, Vec2::new(1.0, 0.0)).unwrap();
        assert_eq!(c.remove_object(f).unwrap(), [f, g, h, p]);
        assert!(c.get(other).is_some());
        assert!(Construction::from_json(&c.to_json().unwrap()).is_ok());
    }
}
