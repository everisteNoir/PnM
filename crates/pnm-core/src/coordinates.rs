//! Points given by their coordinates. Each coordinate is a formula of the sliders, and may name objects of the figure as an
//! equation does ([`crate::named`]): `(c - a, b)`, `M = (x(A), 0)`.

use std::collections::{BTreeMap, HashMap};

use crate::expr;
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Vec2};

/// A point as it is typed: its name, if it is given one, and its two coordinates.
#[derive(Debug, PartialEq)]
pub(crate) struct Typed<'a> {
    pub name: Option<&'a str>,
    pub x: &'a str,
    pub y: &'a str,
}

/// Reads `(x, y)` or `P = (x, y)`. `None` when the text is anything else.
pub(crate) fn typed(text: &str) -> Option<Typed<'_>> {
    let text = text.trim();
    let (name, pair) = match text.split_once('=') {
        Some((name, pair)) => (Some(name.trim()), pair.trim()),
        None => (None, text),
    };
    let word = |name: &str| {
        name.chars().next().is_some_and(char::is_alphabetic)
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '\'')
            && !matches!(name, "x" | "y")
    };
    if name.is_some_and(|name| !word(name)) {
        return None;
    }
    let inside = pair.strip_prefix('(')?.strip_suffix(')')?;
    // The brackets taken off belong to each other, and there is one comma between them.
    let (mut depth, mut commas) = (0, Vec::new());
    for (i, c) in inside.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => commas.push(i),
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    let [comma] = commas[..] else {
        return None;
    };
    let (x, y) = inside.split_at(comma);
    Some(Typed {
        name,
        x: x.trim(),
        y: y[1..].trim(),
    })
}

impl Construction {
    /// Adds the point `(x, y)`, where both are formulas.
    pub fn add_point_at(&mut self, x: &str, y: &str) -> Result<ObjectId, GeometryError> {
        let kind = self.read_point_at(x, y)?;
        self.push_object(kind)
    }

    /// Gives a point other coordinates.
    pub fn set_point_at(&mut self, id: ObjectId, x: &str, y: &str) -> Result<(), GeometryError> {
        let kind = self.read_point_at(x, y)?;
        let at = (self.objects.iter())
            .position(|o| o.id == id && matches!(o.kind, ObjectKind::PointAt { .. }))
            .ok_or(GeometryError::UnknownObject(id))?;
        // A figure is built in one direction: nothing is made of what came after it.
        if let Some(of) = kind.dependencies().into_iter().find(|of| *of >= id) {
            let name = self.get(of).and_then(|o| o.label.clone());
            return Err(GeometryError::Refused(format!(
                "{} was made after this point: make the point again",
                name.unwrap_or_else(|| format!("#{}", of.0))
            )));
        }
        self.objects[at].kind = kind;
        Ok(())
    }

    fn read_point_at(&self, x: &str, y: &str) -> Result<ObjectKind, GeometryError> {
        self.require_plane()?;
        let mut names = BTreeMap::new();
        for number in [x, y] {
            for (name, id) in self.names_in_number(number)? {
                names.insert(id, name);
            }
        }
        Ok(ObjectKind::PointAt {
            x: x.trim().to_string(),
            y: y.trim().to_string(),
            refs: names.into_iter().map(|(id, name)| (name, id)).collect(),
        })
    }

    pub(crate) fn check_point_at(&self, id: ObjectId, named: bool) -> Result<(), GeometryError> {
        self.require_plane()?;
        if named {
            return self.check_named(id);
        }
        self.numbers_now(id, &HashMap::new()).map(|_| ())
    }

    /// Where the point `id` is when the older ones are at `positions`; `None` where a coordinate is not defined.
    pub(crate) fn place_at(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<Vec2> {
        let numbers = self.numbers_now(id, positions).ok()?;
        let [x, y] = numbers[..] else {
            return None;
        };
        Some(Vec2::new(x, y)).filter(|p| p.is_valid())
    }

    /// Whether [`Construction::add_formula`] would make a point of a text.
    pub fn is_point_formula(&self, text: &str) -> bool {
        typed(text).is_some_and(|point| self.check_typed_point(&point).is_ok())
    }

    /// Adds the point a text is, under the name it gives; `None` when it is no point.
    pub(crate) fn add_typed_point(
        &mut self,
        text: &str,
    ) -> Option<Result<ObjectId, GeometryError>> {
        let point = typed(text)?;
        Some(self.check_typed_point(&point).and_then(|()| {
            let id = self.add_point_at(point.x, point.y)?;
            if let Some(name) = point.name {
                self.set_label(id, Some(name.to_string()))?;
            }
            Ok(id)
        }))
    }

    /// Why a typed point cannot be made.
    pub(crate) fn check_typed_point(&self, point: &Typed) -> Result<(), GeometryError> {
        if let Some(name) = point.name {
            crate::check_label(name)?;
            if self.has_name(name) {
                return Err(GeometryError::Refused(format!(
                    "{name} is the name of something else"
                )));
            }
            if expr::is_reserved(name) {
                return Err(GeometryError::Refused(format!(
                    "{name} is a word of the formula language"
                )));
            }
        }
        self.read_point_at(point.x, point.y).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Parameter;

    fn slider(c: &mut Construction, name: &str, value: f64) {
        c.set_parameter(Parameter {
            name: name.into(),
            value,
            min: -10.0,
            max: 10.0,
            step: None,
        })
        .unwrap();
    }

    fn at(c: &Construction, id: ObjectId) -> Option<(f64, f64)> {
        c.positions().get(&id).map(|p| (p.x, p.y))
    }

    #[test]
    fn a_pair_is_told_from_other_texts() {
        let read = |text| typed(text).map(|p| (p.name.unwrap_or(""), p.x, p.y));
        assert_eq!(read("(1, 2)"), Some(("", "1", "2")));
        assert_eq!(read(" P = ( c - a , b ) "), Some(("P", "c - a", "b")));
        assert_eq!(
            read("M' = (distance(A, B), f(2))"),
            Some(("M'", "distance(A, B)", "f(2)"))
        );
        for other in [
            "(x + 1)(x - 2)",
            "(x + 1)",
            "(1, 2, 3)",
            "x >= 0, x + 2y < 4",
            "f(x) = (x, 2)",
            "distance(A, B)",
            "y = (1, 2)",
            "(1, 2) + (3, 4)",
            "k = 2, (1..3)",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
    }

    #[test]
    fn a_point_follows_the_sliders_and_the_figure() {
        let mut c = Construction::new();
        slider(&mut c, "a", 1.0);
        slider(&mut c, "b", -2.0);
        slider(&mut c, "c", 4.0);
        let p = c.add_formula("P = (c - a, b)").unwrap();
        assert_eq!(c.get(p).unwrap().label.as_deref(), Some("P"));
        assert_eq!(at(&c, p), Some((3.0, -2.0)));
        slider(&mut c, "b", 0.5);
        assert_eq!(at(&c, p), Some((3.0, 0.5)));
        // A point of a point, and what is built on it.
        let q = c.add_formula("(-x(P), 2y(P))").unwrap();
        let mid = c.add_midpoint(p, q).unwrap();
        assert_eq!(at(&c, q), Some((-3.0, 1.0)));
        assert_eq!(at(&c, mid), Some((0.0, 0.75)));
        slider(&mut c, "a", 2.0);
        assert_eq!(at(&c, q), Some((-2.0, 1.0)));
        c.validate().unwrap();
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        // It cannot be dragged, but it can be given other coordinates, only of what is older.
        assert!(c.move_point(p, Vec2::ZERO).is_err());
        c.set_point_at(p, "a^2", "0").unwrap();
        assert_eq!(at(&c, q), Some((-4.0, 0.0)));
        assert!(c.set_point_at(p, "x(P)", "0").is_err());
        assert!(c.set_point_at(p, "x", "0").is_err());
        assert_eq!(at(&c, q), Some((-4.0, 0.0)));
        // Its name goes along in the formulas that use it.
        c.set_label(p, Some("N".into())).unwrap();
        assert!(matches!(&c.get(q).unwrap().kind, ObjectKind::PointAt { x, .. } if x == "-x(N)"));
        // A coordinate that is not defined leaves no point.
        c.set_point_at(p, "1/(a - 2)", "0").unwrap();
        assert_eq!((at(&c, p), at(&c, mid)), (None, None));
    }

    #[test]
    fn a_point_that_cannot_be_made_says_why() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        c.set_label(a, Some("A".into())).unwrap();
        let count = c.objects.len();
        for wrong in ["A = (1, 2)", "sin = (1, 2)", "(x, 1)", "(k, 1)", "(1, )"] {
            assert!(c.check_formula(wrong).is_err(), "{wrong}");
            assert!(c.add_formula(wrong).is_err(), "{wrong}");
        }
        assert_eq!(c.objects.len(), count);
        c.check_formula("(x(A) + 1, 2)").unwrap();
        // The sphere has no such coordinates.
        let mut round = Construction::new_hyperbolic();
        assert!(round.add_formula("(1/2, 0)").is_err());
    }
}
