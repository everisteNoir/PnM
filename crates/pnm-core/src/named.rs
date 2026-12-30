//! Equations and inequalities that name objects: in `x^2 + y^2 = MF^2` the right side follows the points `M` and `F`. So
//! do the numbers of an area under a graph, which may go from `x(A)` to `x(B)`.
//!
//! The names are read as in a text ([`crate::live`]). An equation keeps which object each of them means, so it depends
//! on those objects like any other construction, and is older than whatever is built on it. Its values are measured on
//! an excerpt of the document that holds only what the equation asks for, with every point where it already is.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::expr::{self, Expr, Relation, Scope, MAX_EXPRESSION_CHARS};
use crate::live::{self, Ask, Reader, Reference};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};

/// The names in an equation, each with the object it means.
pub(crate) type Names = Vec<(String, ObjectId)>;

/// One equation or inequality of a text: how it is written, the names in it, and how it compares.
pub(crate) type Written = (String, Names, Relation);

/// An equation in the words of the formula language, and what it asks the figure for.
struct Reading {
    source: String,
    asks: Vec<Ask>,
    /// The excerpt with everything that is asked for added to it.
    asked: Construction,
    /// What was added: the measurements the equation implies.
    added: Vec<GeometryObject>,
    references: Vec<Reference>,
}

impl Reading {
    /// Whether both read the same, whatever the objects are called; the other one may call a function by its new name.
    fn same(&self, other: &Self, renamed: Option<&(String, String)>) -> bool {
        let called = |(old, new): &(String, String)| {
            crate::expr::with_call(&self.source, old, new) == other.source
        };
        renamed.map_or_else(|| self.source == other.source, called)
            && self.asks == other.asks
            && self.added == other.added
    }

    /// The formula, its values still to come.
    fn formula(&self, scope: &Scope) -> Result<(Expr, Relation), String> {
        let mut scope = scope.clone();
        scope
            .params
            .extend((0..self.asks.len()).map(live::answer_name));
        Expr::parse_relation(self.source.trim(), &scope).map_err(|e| e.message)
    }

    /// The same of a number.
    fn number(&self, scope: &Scope) -> Result<Expr, String> {
        let mut scope = scope.clone();
        scope
            .params
            .extend((0..self.asks.len()).map(live::answer_name));
        number_in(self.source.trim(), &scope)
    }

    fn check(&self, scope: &Scope, equation: bool) -> Result<(), String> {
        if equation {
            self.formula(scope).map(|_| ())
        } else {
            self.number(scope).map(|_| ())
        }
    }
}

/// Reads the formula of a number.
pub(crate) fn number_in(source: &str, scope: &Scope) -> Result<Expr, String> {
    let number = Expr::parse_in(source, scope).map_err(|e| e.message)?;
    if number.mentions(&|e| matches!(e, Expr::X)) {
        return Err(format!(
            "{source} is no number: write it with numbers, sliders and points, as x(A)"
        ));
    }
    Ok(number)
}

/// An equation that names objects, with the values of what it names.
pub(crate) struct Valued {
    pub formula: Expr,
    pub relation: Relation,
    /// NaN where something is not defined.
    pub values: Vec<(String, f64)>,
}

/// Reads `text` with the words of `scope`; a word that means nothing there names something in `names`.
fn read(
    figure: &Construction,
    names: HashMap<String, Vec<ObjectId>>,
    scope: &Scope,
    text: &str,
) -> (Result<String, String>, Reading) {
    let from = figure.objects.len();
    let mut reader = Reader::for_equation(figure, names, scope);
    let chars: Vec<char> = text.chars().collect();
    let source = reader.translate(&chars, 0);
    let (asked, asks, references) = reader.finish();
    let reading = Reading {
        source: source.clone().unwrap_or_default(),
        added: asked.objects[from..].to_vec(),
        asks,
        asked,
        references,
    };
    (source, reading)
}

fn refused(message: String) -> GeometryError {
    GeometryError::Refused(message)
}

impl Construction {
    /// The texts of an object that may name others, the names in them, and whether they are equations.
    fn naming(&self, id: ObjectId) -> Option<(Vec<&str>, &Names, bool)> {
        match &self.get(id)?.kind {
            ObjectKind::Implicit { expression, refs } => Some((vec![expression], refs, true)),
            ObjectKind::GraphArea(area) => Some((area.numbers(), &area.refs, false)),
            ObjectKind::PointAt { x, y, refs } => Some((vec![x, y], refs, false)),
            _ => None,
        }
    }

    /// Reads an equation the formula language alone does not understand. `None` when it does not name anything either,
    /// and what is wrong with it is another matter.
    fn read_names(&self, text: &str, scope: &Scope) -> Option<Result<(Names, Relation), String>> {
        if text.chars().count() > MAX_EXPRESSION_CHARS {
            return None;
        }
        let (source, reading) = read(self, live::written_names(self), scope, text);
        if let Err(error) = &source {
            let unclear = error.contains("more than one");
            return (unclear || !reading.references.is_empty()).then(|| Err(error.clone()));
        }
        if reading.references.is_empty() {
            return None;
        }
        let chars: Vec<char> = text.chars().collect();
        let names: BTreeMap<ObjectId, String> = reading
            .references
            .iter()
            .map(|(from, to, id)| (*id, chars[*from..*to].iter().collect()))
            .collect();
        let names = names.into_iter().map(|(id, name)| (name, id)).collect();
        Some(
            reading
                .formula(scope)
                .map(|(_, relation)| (names, relation)),
        )
    }

    /// The equation or the inequalities `text` is, each with the names in it and how it compares, when it names objects
    /// of the figure. A function knows no points, so `MF x^2` is the equation `y = MF x^2`.
    pub(crate) fn named_equations(
        &self,
        text: &str,
    ) -> Option<Result<Vec<Written>, GeometryError>> {
        let parts: Vec<String> = match (expr::inequalities(text), text.split_once('=')) {
            (Some(parts), _) => parts.into_iter().map(|(_, part)| part).collect(),
            (None, None) => vec![format!("y = {}", text.trim())],
            (None, Some((head, _))) if expr::is_curve_equation(text) || head.trim() == "y" => {
                vec![text.to_string()]
            }
            _ => return None,
        };
        let (scope, _) = self.expr_context(None);
        let mut named = false;
        let read: Vec<_> = parts
            .into_iter()
            .map(|part| {
                let part = part.trim().to_string();
                let read = match self.read_names(&part, &scope) {
                    Some(read) => {
                        named = true;
                        read.map_err(refused)
                    }
                    None => Expr::parse_relation(&part, &scope)
                        .map(|(_, relation)| (Names::new(), relation))
                        .map_err(|e| refused(e.message)),
                };
                read.map(|(names, relation)| (part, names, relation))
            })
            .collect();
        named.then(|| read.into_iter().collect())
    }

    /// What the names of an equation ask for, with every point where it is, and what of it is not defined.
    fn excerpt(
        &self,
        names: &Names,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> (Construction, BTreeSet<ObjectId>) {
        // A point is only its place, except the one on a curve whose tangent is asked for.
        let mut wanted: BTreeMap<ObjectId, bool> = BTreeMap::new();
        let mut next: Vec<(ObjectId, bool)> = names.iter().map(|(_, id)| (*id, false)).collect();
        while let Some((id, built)) = next.pop() {
            let Some(kind) = self.get(id).map(|o| &o.kind) else {
                continue;
            };
            let built = built || !kind.is_point();
            let known = wanted.entry(id).or_insert(false);
            if built && !*known {
                *known = true;
                let tangent = matches!(kind, ObjectKind::TangentAt { .. });
                next.extend(kind.dependencies().into_iter().map(|of| (of, tangent)));
            }
        }
        let graph = |o: &GeometryObject| matches!(o.kind, ObjectKind::Function { .. });
        let graphs = self
            .objects
            .iter()
            .any(|o| graph(o) && wanted.contains_key(&o.id));
        let mut gone = BTreeSet::new();
        let mut figure = Construction {
            geometry: self.geometry,
            parameters: self.parameters.clone(),
            next_id: self.next_id,
            ..Construction::new()
        };
        for object in &self.objects {
            let mut object = match wanted.get(&object.id) {
                // A function may call those before it.
                None if graphs && graph(object) => object.clone(),
                None => continue,
                Some(_) => object.clone(),
            };
            if object.kind.is_point() {
                let position = positions.get(&object.id).copied();
                if position.is_none() {
                    gone.insert(object.id);
                }
                if wanted.get(&object.id) == Some(&false) {
                    let position = position.unwrap_or(Vec2::ZERO);
                    object.kind = ObjectKind::Point { position };
                }
            }
            figure.objects.push(object);
        }
        (figure, gone)
    }

    /// Reads the texts of `id` by the names it keeps.
    fn read_texts(
        &self,
        id: ObjectId,
        scope: &Scope,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<(Vec<Reading>, BTreeSet<ObjectId>), GeometryError> {
        let (texts, names, _) = self.naming(id).ok_or(GeometryError::ExpectedCurve(id))?;
        let (figure, gone) = self.excerpt(names, positions);
        let readings = texts.into_iter().map(|text| {
            let kept = names.iter().map(|(name, id)| (name.clone(), vec![*id]));
            let (source, reading) = read(&figure, kept.collect(), scope, text);
            source.map_err(refused).map(|_| reading)
        });
        Ok((readings.collect::<Result<_, _>>()?, gone))
    }

    /// Reads the equation `id` by the names it keeps.
    fn read_equation(
        &self,
        id: ObjectId,
        scope: &Scope,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<(Reading, BTreeSet<ObjectId>), GeometryError> {
        let (readings, gone) = self.read_texts(id, scope, positions)?;
        let equation = readings.into_iter().next();
        Ok((equation.ok_or(GeometryError::ExpectedCurve(id))?, gone))
    }

    /// What a reading takes from the figure when the points are at `positions`, each value under its name in the formula.
    fn taken(
        reading: &Reading,
        mut gone: BTreeSet<ObjectId>,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Vec<(String, f64)> {
        for object in &reading.asked.objects {
            let needs = object.kind.dependencies();
            if needs.iter().any(|id| gone.contains(id)) {
                gone.insert(object.id);
            }
        }
        live::answers(&reading.asked, &reading.asks, positions)
            .into_iter()
            .zip(&reading.asks)
            .enumerate()
            .map(|(k, ((value, _), ask))| {
                let known = !ask.of().is_some_and(|id| gone.contains(&id));
                (live::answer_name(k), if known { value } else { f64::NAN })
            })
            .collect()
    }

    /// The names in the formula of a number, each with the object it means.
    pub(crate) fn names_in_number(&self, text: &str) -> Result<Names, GeometryError> {
        let (scope, _) = self.expr_context(None);
        let plain = match number_in(text.trim(), &scope) {
            Ok(_) => return Ok(Names::new()),
            Err(error) => error,
        };
        if text.chars().count() > MAX_EXPRESSION_CHARS {
            return Err(refused(plain));
        }
        let (source, reading) = read(self, live::written_names(self), &scope, text);
        source.map_err(refused)?;
        reading.number(&scope).map_err(refused)?;
        let chars: Vec<char> = text.chars().collect();
        let names: BTreeMap<ObjectId, String> = (reading.references.iter())
            .map(|(from, to, id)| (*id, chars[*from..*to].iter().collect()))
            .collect();
        Ok(names.into_iter().map(|(id, name)| (name, id)).collect())
    }

    /// What the numbers of the area `id` are now, in the order of its texts. NaN where something is not defined.
    pub(crate) fn numbers_now(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Vec<f64>, GeometryError> {
        let (texts, names, _) = self.naming(id).ok_or(GeometryError::ExpectedCurve(id))?;
        let (scope, earlier) = self.expr_context(Some(id));
        if names.is_empty() {
            let env = self.expr_env(&earlier);
            let number = |text: &str| number_in(text.trim(), &scope).map_err(refused);
            let value = |text| number(text).map(|formula| formula.eval_in(f64::NAN, &env));
            return texts.into_iter().map(value).collect();
        }
        let (readings, gone) = self.read_texts(id, &scope, positions)?;
        let value = |reading: Reading| {
            let formula = reading.number(&scope).map_err(refused)?;
            let taken = Self::taken(&reading, gone.clone(), positions);
            let mut env = self.expr_env(&earlier);
            env.params
                .extend(taken.iter().map(|(k, v)| (k.as_str(), *v)));
            Ok(formula.eval_in(f64::NAN, &env))
        };
        readings.into_iter().map(value).collect()
    }

    /// The equation `id`, which names objects, with what it takes from the figure when the points are at `positions`.
    pub(crate) fn valued_equation(
        &self,
        id: ObjectId,
        scope: &Scope,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Result<Valued, GeometryError> {
        let (reading, gone) = self.read_equation(id, scope, positions)?;
        let (formula, relation) = reading.formula(scope).map_err(refused)?;
        let values = Self::taken(&reading, gone, positions);
        Ok(Valued {
            formula,
            relation,
            values,
        })
    }

    /// The text of an equation with the values of the objects it names now in their place, for a file that cannot name
    /// them. `None` when one of them is not defined.
    pub fn equation_with_values(&self, id: ObjectId) -> Option<String> {
        if self.undefined_equations().contains(&id) {
            return None;
        }
        let positions = self.positions();
        let (scope, _) = self.expr_context(Some(id));
        let (reading, _) = self.read_equation(id, &scope, &positions).ok()?;
        let values = live::answers(&reading.asked, &reading.asks, &positions);
        let mut text = reading.source;
        // From the last, since `_live1` begins `_live10`.
        for (k, (value, _)) in values.into_iter().enumerate().rev() {
            text = text.replace(&live::answer_name(k), &format!("({value})"));
        }
        Some(text)
    }

    /// Checks the texts of an object that names others: every name stands in them once with its own object, and is used.
    pub(crate) fn check_named(&self, id: ObjectId) -> Result<(), GeometryError> {
        let (scope, _) = self.expr_context(Some(id));
        let (readings, _) = self.read_texts(id, &scope, &HashMap::new())?;
        let (_, names, equation) = self.naming(id).ok_or(GeometryError::ExpectedCurve(id))?;
        for reading in &readings {
            reading.check(&scope, equation).map_err(refused)?;
        }
        let words: BTreeSet<&str> = names.iter().map(|(name, _)| name.as_str()).collect();
        let meant: BTreeSet<ObjectId> = names.iter().map(|(_, id)| *id).collect();
        let used: BTreeSet<ObjectId> = (readings.iter())
            .flat_map(|reading| reading.references.iter().map(|(.., id)| *id))
            .collect();
        if words.len() != names.len() || meant.len() != names.len() || used != meant {
            return Err(GeometryError::InvalidProject(
                "the names of a formula do not fit what is written in it".into(),
            ));
        }
        Ok(())
    }

    /// The formula of the equation `id`, which names objects.
    pub(crate) fn named_formula(&self, id: ObjectId, scope: &Scope) -> Option<(Expr, Relation)> {
        let (reading, _) = self.read_equation(id, scope, &HashMap::new()).ok()?;
        reading.formula(scope).ok()
    }

    /// The numbers of the area `id`, which name objects.
    pub(crate) fn named_numbers(&self, id: ObjectId, scope: &Scope) -> Vec<Expr> {
        let read = self.read_texts(id, scope, &HashMap::new());
        let readings = read.map_or_else(|_| Vec::new(), |(readings, _)| readings);
        readings
            .iter()
            .filter_map(|r| r.number(scope).ok())
            .collect()
    }

    /// How every object that names others in its formulas reads.
    fn readings(&self) -> Vec<(ObjectId, Option<Vec<Reading>>)> {
        self.objects
            .iter()
            .filter(|o| (self.naming(o.id)).is_some_and(|(_, names, _)| !names.is_empty()))
            .map(|o| {
                let (scope, _) = self.expr_context(Some(o.id));
                let read = self.read_texts(o.id, &scope, &HashMap::new());
                (o.id, read.ok().map(|(readings, _)| readings))
            })
            .collect()
    }

    /// Makes a change unless it gives a name in some equation another meaning, as a slider `MF` does to a distance.
    pub(crate) fn keeping_equations(
        &mut self,
        name: &str,
        renamed: Option<(String, String)>,
        change: impl FnOnce(&mut Self) -> Result<(), GeometryError>,
    ) -> Result<(), GeometryError> {
        let before = self.readings();
        if before.is_empty() {
            return change(self);
        }
        let kept = self.clone();
        change(self)?;
        type Read = (ObjectId, Option<Vec<Reading>>);
        let same = |((_, a), (_, b)): (&Read, &Read)| match (a, b) {
            (Some(a), Some(b)) => a.iter().zip(b).all(|(a, b)| a.same(b, renamed.as_ref())),
            (None, None) => true,
            _ => false,
        };
        if before.iter().zip(&self.readings()).all(same) {
            return Ok(());
        }
        *self = kept;
        Err(refused(format!(
            "{name} already means something else in a formula of the figure"
        )))
    }

    /// Writes the names its objects have now into the formulas of `id`. It keeps the old ones where one would read as
    /// something else, or not at all.
    pub(crate) fn rename_in_formulas(&mut self, id: ObjectId) {
        let Some((texts, names, _)) = self.naming(id).filter(|(_, names, _)| !names.is_empty())
        else {
            return;
        };
        let (scope, _) = self.expr_context(Some(id));
        let Ok((before, _)) = self.read_texts(id, &scope, &HashMap::new()) else {
            return;
        };
        let now: Names = names
            .iter()
            .map(|(name, of)| {
                let called = self.get(*of).and_then(live::word_for);
                (called.unwrap_or_else(|| name.clone()), *of)
            })
            .collect();
        let write = |(text, reading): (&str, &Reading)| {
            let mut places = reading.references.clone();
            places.sort_unstable();
            places.dedup();
            let mut chars: Vec<char> = text.chars().collect();
            for (from, to, of) in places.into_iter().rev() {
                if let Some((name, _)) = now.iter().find(|(_, id)| *id == of) {
                    chars.splice(from..to, name.chars());
                }
            }
            chars.into_iter().collect::<String>()
        };
        let written: Vec<String> = texts.into_iter().zip(&before).map(write).collect();
        let fits = (written.iter()).all(|text| text.chars().count() <= MAX_EXPRESSION_CHARS);
        let Some(at) = self.objects.iter().position(|o| o.id == id) else {
            return;
        };
        let kept = self.objects[at].kind.clone();
        for (text, new) in self.objects[at]
            .kind
            .written_formulas()
            .into_iter()
            .zip(written)
        {
            *text = new;
        }
        match &mut self.objects[at].kind {
            ObjectKind::Implicit { refs, .. } | ObjectKind::PointAt { refs, .. } => *refs = now,
            ObjectKind::GraphArea(area) => area.refs = now,
            _ => {}
        }
        let same = (self.read_texts(id, &scope, &HashMap::new()))
            .is_ok_and(|(after, _)| after.iter().zip(&before).all(|(a, b)| a.same(b, None)));
        if !fits || !same || self.check_named(id).is_err() {
            self.objects[at].kind = kept;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{History, Parameter};

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn point(c: &mut Construction, name: &str, x: f64, y: f64) -> ObjectId {
        let id = c.add_point(v(x, y)).unwrap();
        c.set_label(id, Some(name.into())).unwrap();
        id
    }

    fn slider(c: &mut Construction, name: &str, value: f64) -> Result<(), GeometryError> {
        c.set_parameter(Parameter {
            name: name.into(),
            value,
            min: -10.0,
            max: 10.0,
            step: None,
        })
    }

    fn text(c: &Construction, id: ObjectId) -> &str {
        c.naming(id).unwrap().0[0]
    }

    /// How far the curve `id` passes from `p`.
    fn off(c: &Construction, id: ObjectId, p: Vec2) -> f64 {
        c.nearest_on_equation(id, p, &c.positions())
            .map_or(f64::INFINITY, |q| q.distance(p))
    }

    /// The conic with the focus F, the directrix x = -2 and the eccentricity MF : MH, and a point on it.
    fn conic() -> (Construction, [ObjectId; 5]) {
        let mut c = Construction::new();
        let f = point(&mut c, "F", 0.0, 0.0);
        let (a, b) = (c.add_point(v(-2.0, 0.0)), c.add_point(v(-2.0, 1.0)));
        let line = c.add_line(a.unwrap(), b.unwrap()).unwrap();
        let m = point(&mut c, "M", 1.0, 2.0);
        let across = c.add_perpendicular(m, line).unwrap();
        let h = c.add_intersection(line, across, 0).unwrap();
        c.set_label(h, Some("H".into())).unwrap();
        let curve = c.add_formula("x^2 + y^2 = (MF/MH)^2*(x + 2)^2").unwrap();
        let p = c.add_point_on(curve, v(0.0, -3.0)).unwrap();
        (c, [f, m, h, curve, p])
    }

    #[test]
    fn a_curve_follows_the_points_its_equation_names() {
        let (mut c, [_, m, _, curve, p]) = conic();
        for to in [v(1.0, 2.0), v(-1.0, 1.0), v(3.0, 0.5), v(-1.5, 4.0)] {
            c.move_point(m, to).unwrap();
            assert!(off(&c, curve, to) < 1e-9, "M is on the curve");
            let at = c.point_position(p).unwrap();
            let ratio = to.length() / (to.x + 2.0).abs();
            assert!((at.length() - ratio * (at.x + 2.0).abs()).abs() < 1e-9);
        }
        // On the directrix MH is 0: there is no curve, and nothing on it.
        let before = c.point_position(p);
        c.move_point(m, v(-2.0, 1.0)).unwrap();
        assert_eq!(c.point_position(p), None);
        let frame = (v(-5.0, -5.0), v(5.0, 5.0));
        let runs = |c: &Construction| c.implicit_runs(curve, frame, (100, 100)).unwrap();
        assert!(runs(&c).is_empty());
        assert_eq!(c.undefined_equations(), [curve]);
        assert_eq!(c.equation_with_values(curve), None);
        c.move_point(m, v(-1.5, 4.0)).unwrap();
        assert!(c.undefined_equations().is_empty());
        // Its values can stand for the names, in the same formula.
        let mut plain = Construction::new();
        let written = c.equation_with_values(curve).unwrap();
        let written = plain.add_formula(&written).expect(&written);
        let same = plain.implicit_runs(written, frame, (100, 100)).unwrap();
        assert_eq!(same, runs(&c));
        assert_eq!(c.point_position(p), before);
        assert!(!runs(&c).is_empty());
    }

    #[test]
    fn every_value_of_a_text_can_stand_in_an_equation() {
        let mut c = Construction::new();
        point(&mut c, "A", 0.0, 3.0);
        let b = point(&mut c, "B", 0.0, 0.0);
        let d = point(&mut c, "C", 4.0, 0.0);
        let side = c.add_segment(b, d).unwrap();
        c.set_label(side, Some("a".into())).unwrap();
        slider(&mut c, "k", 2.0).unwrap();
        let f = c.add_function("x^2").unwrap();
        c.set_label(f, Some("f".into())).unwrap();
        // Each is a line x = value, or a border.
        for (written, value) in [
            ("x = AC", 5.0),
            ("x = a", 4.0),
            ("x = area(ABC)", 6.0),
            ("x = ∠ABC", std::f64::consts::FRAC_PI_2),
            ("x = sin(∠ABC) + y(A)", 4.0),
            ("x = k x(C) - f(y(A))", -1.0),
            ("x(1 + 1) = BC", 2.0),
            ("x < distance(A, B)", 3.0),
            ("x = distance(0, 0, 3, 4) + 0*AB", 5.0),
        ] {
            let id = c.add_formula(written).expect(written);
            let [a, b, k] = c.linear_of(id, &c.positions()).expect(written);
            assert!(b == 0.0 && (-k / a - value).abs() < 1e-12, "{written}");
        }
        // It bends once and is kept as an equation where a function could not know the points.
        let id = c.add_formula("BC x^2").unwrap();
        assert_eq!(text(&c, id), "y = BC x^2");
        assert!(off(&c, id, v(1.0, 4.0)) < 1e-9);
        let id = c.add_formula("y = x^2 + AB").unwrap();
        assert!(off(&c, id, v(1.0, 4.0)) < 1e-9);
        // A system is taken whole or not at all.
        let count = c.objects().len();
        c.add_formula("x > 0, y < AB").unwrap();
        assert_eq!(c.objects().len(), count + 2);
        assert!(c.add_formula("x > AB, y < 2 + q").is_err());
        assert_eq!(c.objects().len(), count + 2);
    }

    #[test]
    fn what_the_formula_language_reads_alone_names_nothing() {
        let mut c = Construction::new();
        point(&mut c, "e", 1.0, 2.0);
        point(&mut c, "x", 3.0, 4.0);
        slider(&mut c, "a", 2.0).unwrap();
        for written in ["x^2 + y^2 = e^2", "x (a + 1) = y", "a x + y <= 3"] {
            let id = c.add_formula(written).unwrap();
            assert!(c.naming(id).unwrap().1.is_empty(), "{written}");
        }
        // It is saved as it always was.
        let file = c.to_json().unwrap();
        assert!(!file.contains("refs") && !file.contains("near"));
        // What is wrong is said in the words of whoever could read more of it.
        point(&mut c, "M", 1.0, 1.0);
        for (written, word) in [
            ("x^2 + y^2 = MH", "MH"),
            ("x^2 + y^2 = M", "x(M)"),
            ("x^2 + y^2 = area(M, x)", "needs"),
            ("x^2 + = x(M)", "too early"),
            ("x + y =", "both sides"),
        ] {
            let error = c.check_formula(written).unwrap_err().message;
            assert!(error.contains(word), "{written}: {error}");
            assert!(c.add_formula(written).is_err());
        }
        assert!(c.check_formula("x^2 + y^2 = x(M)^2").is_ok());
        point(&mut c, "M", 2.0, 2.0);
        let error = c.check_formula("x = y(M)").unwrap_err().message;
        assert!(error.contains("more than one"), "{error}");
    }

    #[test]
    fn the_names_in_an_equation_follow_the_objects() {
        let (mut c, [f, m, h, curve, p]) = conic();
        let place = |c: &Construction| c.point_position(p).unwrap();
        let before = place(&c);
        c.set_label(m, Some("N".into())).unwrap();
        assert_eq!(text(&c, curve), "x^2 + y^2 = (NF/NH)^2*(x + 2)^2");
        // Without a name of its own a point goes by its number.
        c.set_label(m, None).unwrap();
        assert_eq!(
            text(&c, curve),
            format!("x^2 + y^2 = (P{0}F/P{0}H)^2*(x + 2)^2", m.0)
        );
        // A name that cannot stand in a formula leaves the old one.
        c.set_label(m, Some("my point".into())).unwrap();
        assert!(text(&c, curve).contains(&format!("(P{}F", m.0)));
        c.set_label(m, Some("M".into())).unwrap();
        assert_eq!(text(&c, curve), "x^2 + y^2 = (MF/MH)^2*(x + 2)^2");
        // Another object may take a name: the equation knows which it means.
        point(&mut c, "MF", 7.0, 7.0);
        c.set_label(h, Some("H'".into())).unwrap();
        assert_eq!(place(&c), before);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        assert_eq!(place(&again), before);
        // A slider would come before the points.
        let whole = c.clone();
        assert!(slider(&mut c, "MF", 3.0).is_err());
        assert_eq!(c, whole);
        slider(&mut c, "t", 3.0).unwrap();
        // An equation goes with a point it names, and what is on it goes too; both come back.
        let mut history = History::new();
        let whole = c.clone();
        history.record_remove(&mut c, f).unwrap();
        assert!(c.get(curve).is_none() && c.get(p).is_none() && c.get(m).is_some());
        assert!(history.undo(&mut c));
        assert_eq!(c, whole);
        // So do the names, and a point that was dragged along the curve.
        history.record_label(&mut c, m, Some("K".into())).unwrap();
        assert!(text(&c, curve).contains("KF"));
        history.move_point(&mut c, m, v(3.0, 1.0)).unwrap();
        let moved = c.clone();
        history.move_point(&mut c, p, v(0.0, 9.0)).unwrap();
        let dragged = c.clone();
        assert!(history.undo(&mut c));
        assert_eq!(c, moved);
        assert!(history.redo(&mut c));
        assert_eq!(c, dragged);
        assert!((0..3).all(|_| history.undo(&mut c)));
        assert_eq!(c, whole);
    }

    #[test]
    fn a_slider_in_an_equation_with_points_is_needed() {
        let mut c = Construction::new();
        point(&mut c, "A", 0.0, 3.0);
        slider(&mut c, "k", 2.0).unwrap();
        slider(&mut c, "q", 2.0).unwrap();
        c.add_formula("x^2 + y^2 = k y(A)").unwrap();
        assert!(c.remove_parameter("k").is_err());
        assert!(c.remove_parameter("q").is_ok());
    }

    #[test]
    fn an_equation_cannot_name_what_hangs_on_it() {
        let (c, [_, m, _, curve, p]) = conic();
        let file = c.to_json().unwrap();
        assert!(Construction::from_json(&file).is_ok());
        let mut value: serde_json::Value = serde_json::from_str(&file).unwrap();
        let object = value["objects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|o| o["id"] == curve.0)
            .unwrap();
        let refs = object["kind"]["data"]["refs"].as_array().unwrap().clone();
        let at = refs.iter().position(|r| r[1] == m.0).unwrap();
        // Changed by hand so that M is the point on the curve, is nothing at all, or is not used.
        let mut tampered = |change: &dyn Fn(&mut Vec<serde_json::Value>)| {
            let mut refs = refs.clone();
            change(&mut refs);
            object_refs(&mut value, curve, refs);
            Construction::from_json(&value.to_string())
        };
        assert!(tampered(&|_| {}).is_ok());
        assert!(tampered(&|refs| refs[at][1] = p.0.into()).is_err());
        assert!(tampered(&|refs| refs[at][1] = 999.into()).is_err());
        assert!(tampered(&|refs| refs[at][0] = "Q".into()).is_err());
        assert!(tampered(&|refs| refs.truncate(1)).is_err());
    }

    fn object_refs(file: &mut serde_json::Value, id: ObjectId, refs: Vec<serde_json::Value>) {
        for object in file["objects"].as_array_mut().unwrap() {
            if object["id"] == id.0 {
                object["kind"]["data"]["refs"] = refs.clone().into();
            }
        }
    }

    #[test]
    fn a_copy_of_an_equation_names_the_copies() {
        let (mut c, [_, m, _, curve, _]) = conic();
        let made = c.duplicate(&[curve], v(1.0, 0.0)).unwrap();
        let copy = made.copies[0];
        let (written, names, _) = c.naming(copy).unwrap();
        let written = written[0];
        assert!(names.iter().all(|(_, id)| *id > curve) && !written.contains('M'));
        c.validate().unwrap();
        // It has its own point M, one to the right.
        let mover = made
            .objects
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Point { position } if position == v(2.0, 2.0)))
            .unwrap()
            .id;
        assert_ne!(mover, m);
        let before = c.nearest_on_equation(curve, v(0.0, 3.0), &c.positions());
        c.move_point(mover, v(5.0, 5.0)).unwrap();
        assert_eq!(
            c.nearest_on_equation(curve, v(0.0, 3.0), &c.positions()),
            before
        );
    }

    #[test]
    fn a_tangent_and_an_angle_are_measured_where_the_points_are() {
        let mut c = Construction::new();
        slider(&mut c, "k", 1.0).unwrap();
        let f = c.add_function("k*x^2").unwrap();
        let on = c.add_point_on(f, v(1.0, 1.0)).unwrap();
        let t = c.add_tangent_at(on).unwrap();
        c.set_label(t, Some("t".into())).unwrap();
        let id = c.add_formula("x = slope(t)").unwrap();
        for (k, slope) in [(1.0, 2.0), (3.0, 6.0)] {
            slider(&mut c, "k", k).unwrap();
            let [a, _, d] = c.linear_of(id, &c.positions()).unwrap();
            assert!((-d / a - slope).abs() < 1e-9);
        }
    }

    #[test]
    fn an_inequality_whose_points_are_gone_is_no_part_of_the_system() {
        let mut c = Construction::new();
        let a = point(&mut c, "A", 0.0, 0.0);
        let b = point(&mut c, "B", 2.0, 0.0);
        let circle = c.add_circle(a, b).unwrap();
        let far = c.add_point(v(0.0, 1.0)).unwrap();
        let other = c.add_point(v(5.0, 1.0)).unwrap();
        let line = c.add_line(far, other).unwrap();
        let q = c.add_intersection(line, circle, 0).unwrap();
        c.set_label(q, Some("Q".into())).unwrap();
        let bent = c.add_formula("x^2 + y^2 < AQ^2").unwrap();
        let plain = c.add_formula("x > 0").unwrap();
        assert_eq!(c.shown_inequalities(), [bent, plain]);
        c.move_point(far, v(0.0, 9.0)).unwrap();
        c.move_point(other, v(5.0, 9.0)).unwrap();
        assert_eq!(c.point_position(q), None);
        assert_eq!(c.undefined_equations(), [bent]);
        assert_eq!(c.shown_inequalities(), [plain]);
        // What is not asked for does not matter.
        let id = c.add_formula("y = if(x < 0, x, AB)").unwrap();
        assert!(!c.undefined_equations().contains(&id));
    }

    #[test]
    fn a_value_of_the_figure_is_offered_as_it_is_written() {
        let mut c = Construction::new();
        point(&mut c, "A", 0.0, 0.0);
        point(&mut c, "B", 2.0, 0.0);
        assert_eq!(c.suggest("AB", 5)[0].name, "AB");
        assert_eq!(c.suggest("ab", 5)[0].name, "abs");
        assert!(c.suggest("A", 5).iter().all(|s| s.kind != "measurement"));
    }
}
