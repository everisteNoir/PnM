//! Texts with values of the figure in them: `a² = {BC^2}` always says what the square is now.
//!
//! Between braces, or in a formula of LaTeX in `\\val{…}`, stands a formula of the formula language ([`crate::expr`]) that may also name objects: `BC` is a
//! distance, `∠BAC` an angle, `area(ABC)` an area. Every name is looked up here and measured by the same code as the
//! measurements on the canvas, on a copy of the document that holds what is asked for. The formula then sees numbers.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f64::consts::{PI, TAU};

use crate::export_marks::number;
use crate::expr::{is_reserved, Expr, Op, Scope, INTEGRAL};
use crate::measure::Quantity;
use crate::solid::SolidId;
use crate::tex::formulas;
use crate::{drawn, Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};

mod space;
use space::Space;

/// What a text says now.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveText {
    /// Its words. In a text with formulas these stay between dollar signs, with each value in a `\val{…}`.
    pub shown: String,
    /// Why there is a `?` in it, if there is one.
    pub problem: Option<String>,
    /// Whether it writes a value of something in space.
    pub space: bool,
}

/// What a value begins with in a formula of LaTeX.
const VALUE: [char; 5] = ['\\', 'v', 'a', 'l', '{'];
/// The most decimals that may be asked for.
const MOST_DECIMALS: usize = 10;
/// Enough for the measured values, which do not depend on it.
const PIXELS_PER_UNIT: f64 = 50.0;

/// A stretch of the content of a text, in characters, that names an object.
pub(crate) type Reference = (usize, usize, ObjectId);

/// Something a formula asks the figure for.
#[derive(Clone, PartialEq)]
pub(crate) enum Ask {
    Measured(ObjectId),
    Angle(ObjectId),
    X(ObjectId),
    Y(ObjectId),
    /// A number of space, and whether it is an angle.
    Known(f64, bool),
}

impl Ask {
    /// What is asked about in the plane.
    pub(crate) fn of(&self) -> Option<ObjectId> {
        match self {
            Self::Measured(id) | Self::Angle(id) | Self::X(id) | Self::Y(id) => Some(*id),
            Self::Known(..) => None,
        }
    }
}

enum Piece {
    Words(String),
    Formula(Result<Reading, String>),
    /// The same within a formula of LaTeX.
    InTex(Result<Reading, String>),
}

/// A formula in which every name of an object has become a name of a value.
enum Reading {
    Place(ObjectId, Option<usize>),
    /// Where a point of space is, as it is written, if it is defined.
    Spot(Option<String>),
    Value(Expr, Option<usize>),
}

/// Whether a value is an angle, which is written in degrees. Zero and multiples of π may be either.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Plain,
    Angle,
    Either,
}

/// Where the word that starts at `from` ends; `from` itself when none does.
fn word_at(chars: &[char], from: usize) -> usize {
    // `²` and `³` are powers, though they count as digits.
    let within =
        |c: &char| c.is_alphanumeric() && !matches!(c, '²' | '³') || matches!(c, '_' | '\'');
    match chars.get(from) {
        Some(c) if c.is_alphabetic() || *c == '_' => {
            from + chars[from..].iter().take_while(|c| within(c)).count()
        }
        _ => from,
    }
}

/// The objects that go by each name.
pub(crate) fn written_names(figure: &Construction) -> HashMap<String, Vec<ObjectId>> {
    let mut names: HashMap<String, Vec<ObjectId>> = HashMap::new();
    for object in &figure.objects {
        if let Some(name) = object.written_name() {
            names.entry(name).or_default().push(object.id);
        }
    }
    names
}

/// The name of an object, if it can stand in a formula: `my point` cannot.
pub(crate) fn word_for(object: &GeometryObject) -> Option<String> {
    object.written_name().filter(|name| is_word(name))
}

fn is_word(name: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    !name.is_empty() && word_at(&name, 0) == name.len()
}

/// Why a word is not the names of so many points.
enum Split {
    Nothing,
    Twice,
}

impl Split {
    fn said(&self, word: &str) -> String {
        match self {
            Self::Nothing => format!("there is nothing called {word}"),
            Self::Twice => format!("{word} can be read in more than one way"),
        }
    }
}

/// `word` as the names of points one after the other, each with where it begins; the number of them must be `wanted`.
fn split(
    word: &str,
    point: impl Fn(&str) -> bool,
    wanted: impl Fn(usize) -> bool,
) -> Result<Vec<(usize, String)>, Split> {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    if n > crate::MAX_LABEL_CHARS {
        return Err(Split::Nothing);
    }
    let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    // How many ways there are, up to two, to read what follows a place as so many points.
    let mut ways = vec![vec![0_u8; n + 1]; n + 1];
    ways[n][0] = 1;
    for from in (0..n).rev() {
        for to in from + 1..=n {
            if point(&part(from, to)) {
                for k in 0..n {
                    ways[from][k + 1] = (ways[from][k + 1] + ways[to][k]).min(2);
                }
            }
        }
    }
    let counts: Vec<usize> = (1..=n).filter(|k| wanted(*k) && ways[0][*k] > 0).collect();
    let mut left = match counts.as_slice() {
        [] => return Err(Split::Nothing),
        [k] if ways[0][*k] == 1 => *k,
        _ => return Err(Split::Twice),
    };
    let (mut from, mut found) = (0, Vec::new());
    while left > 0 {
        let to = (from + 1..=n)
            .find(|to| point(&part(from, *to)) && ways[*to][left - 1] > 0)
            .expect("there is a way");
        found.push((from, part(from, to)));
        (from, left) = (to, left - 1);
    }
    Ok(found)
}

pub(crate) struct Reader<'a> {
    figure: &'a Construction,
    names: HashMap<String, Vec<ObjectId>>,
    /// In an equation, the functions it may call. The words of the formula language, `y` with them, come first there.
    equation: Option<Vec<String>>,
    /// The figure with everything that is asked for added to it.
    asked: Construction,
    asks: Vec<Ask>,
    references: Vec<Reference>,
    space: Space,
}

impl<'a> Reader<'a> {
    fn new(figure: &'a Construction) -> Self {
        Self {
            figure,
            names: written_names(figure),
            equation: None,
            asked: figure.clone(),
            asks: Vec::new(),
            references: Vec::new(),
            space: Space::of(&figure.solids),
        }
    }

    /// A reader of equations, in which objects go by `names`.
    pub(crate) fn for_equation(
        figure: &'a Construction,
        names: HashMap<String, Vec<ObjectId>>,
        scope: &Scope,
    ) -> Self {
        Self {
            names,
            equation: Some(scope.functions.clone()),
            space: Space::default(),
            ..Self::new(figure)
        }
    }

    /// The figure with everything that was asked for, the questions, and where objects were named.
    pub(crate) fn finish(self) -> (Construction, Vec<Ask>, Vec<Reference>) {
        (self.asked, self.asks, self.references)
    }

    /// Whether `word` calls a function in an equation, or `x` or `y` is multiplied by a bracket. `distance(x, y)` is a
    /// function of the language and `distance(A, B)` a measurement; `x(a + 1)` is a product and `x(A)` a coordinate.
    fn calls(&self, word: &str, arguments: &[(String, usize)]) -> bool {
        let names = |(name, _): &(String, usize)| {
            let chars: Vec<char> = name.chars().collect();
            !chars.is_empty() && word_at(&chars, 0) == chars.len() && !self.known(name)
        };
        self.equation.as_ref().is_some_and(|functions| {
            functions.iter().any(|f| f == word)
                || (matches!(word, "x" | "y") || is_reserved(word)) && !arguments.iter().all(names)
        })
    }

    /// Whether `word` means something in an equation without the figure.
    fn known(&self, word: &str) -> bool {
        self.equation.as_ref().is_some_and(|functions| {
            matches!(word, "x" | "y" | "if" | "If" | INTEGRAL)
                || is_reserved(word)
                || functions.iter().any(|f| f == word)
                || self.figure.parameters.iter().any(|p| p.name == word)
        })
    }

    /// Whether `word`, which starts at `at`, is a derivative such as `f'`. An object may have such a name too; only the
    /// derivative is called with a bracket.
    fn derives(&mut self, word: &str, at: usize, called: bool) -> bool {
        let name = word.trim_end_matches('\'');
        if name == word || !called && self.names.contains_key(word) {
            return false;
        }
        if let Some(functions) = &self.equation {
            return functions.iter().any(|f| f == name);
        }
        let function = |id: &&ObjectId| matches!(self.kind(**id), ObjectKind::Function { .. });
        let Some(id) = self
            .names
            .get(name)
            .and_then(|ids| ids.iter().find(function))
        else {
            return false;
        };
        let end = at + name.chars().count();
        self.references.push((at, end, *id));
        true
    }

    fn kind(&self, id: ObjectId) -> &'a ObjectKind {
        &self.figure.get(id).expect("a named object exists").kind
    }

    /// The object called exactly `word`.
    fn exact(&self, word: &str) -> Result<Option<ObjectId>, String> {
        let slider = self.figure.parameters.iter().any(|p| p.name == word);
        match self.names.get(word).map_or(&[][..], Vec::as_slice) {
            [] => Ok(None),
            [id] if !slider => Ok(Some(*id)),
            _ => Err(format!("more than one object is called {word}")),
        }
    }

    /// `word`, which starts at `at`, as the names of points one after the other; the number of them must be `wanted`.
    fn points(
        &mut self,
        word: &str,
        at: usize,
        wanted: impl Fn(usize) -> bool,
    ) -> Result<Vec<ObjectId>, String> {
        let parts =
            split(word, |name| self.is_point(name), wanted).map_err(|error| error.said(word))?;
        let mut found = Vec::new();
        for (from, name) in parts {
            let [id] = self.names[&name][..] else {
                return Err(format!("more than one object is called {name}"));
            };
            found.push((at + from, at + from + name.chars().count(), id));
        }
        self.references.extend(&found);
        Ok(found.into_iter().map(|(.., id)| id).collect())
    }

    /// Whether `name` is that of points of the plane.
    fn is_point(&self, name: &str) -> bool {
        let ids = self.names.get(name);
        ids.is_some_and(|ids| ids.iter().all(|id| self.kind(*id).is_point()))
    }

    fn add(&mut self, kind: ObjectKind) -> ObjectId {
        let id = ObjectId(self.asked.next_id);
        self.asked.next_id += 1;
        self.asked.objects.push(GeometryObject {
            id,
            kind,
            label: None,
            hidden: false,
            layer: 0,
            style: None,
            folds: Vec::new(),
        });
        id
    }

    /// Keeps a question and gives the name its answer will have in the formula.
    fn ask(&mut self, ask: Ask) -> String {
        self.asks.push(ask);
        format!(" {} ", answer_name(self.asks.len() - 1))
    }

    fn measure(&mut self, quantity: Quantity, targets: Vec<ObjectId>) -> Result<String, String> {
        self.asked
            .check_measure(quantity, &targets)
            .map_err(|e| match e {
                GeometryError::InvalidProject(message) => message,
                e => e.to_string(),
            })?;
        let id = self.add(ObjectKind::Measure { quantity, targets });
        Ok(self.ask(Ask::Measured(id)))
    }

    fn angle(&mut self, points: &[ObjectId]) -> Result<String, String> {
        let [a, vertex, b] = *points else {
            return Err("an angle needs three points, the vertex in the middle: ∠BAC".into());
        };
        if a == vertex || b == vertex {
            return Err("an angle needs three different points".into());
        }
        let id = self.add(ObjectKind::Angle {
            a,
            vertex,
            b,
            inner: true,
        });
        Ok(self.ask(Ask::Angle(id)))
    }

    /// The value of a single object: the length of a segment, a measurement, an angle.
    fn value(&mut self, id: ObjectId, name: &str) -> Result<String, String> {
        match self.kind(id) {
            ObjectKind::Segment { .. } | ObjectKind::PaperEdge { .. } => {
                self.measure(Quantity::Length, vec![id])
            }
            ObjectKind::Measure { .. } | ObjectKind::GraphArea(_) => {
                Ok(self.ask(Ask::Measured(id)))
            }
            ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. } => Ok(self.ask(Ask::Angle(id))),
            // The formula language knows the functions.
            ObjectKind::Function { .. } => Ok(name.into()),
            kind if kind.is_point() => Err(format!(
                "{name} is a point: write x({name}), y({name}) or a distance"
            )),
            kind if kind.is_circle() || matches!(kind, ObjectKind::Polygon { .. }) => {
                Err(format!("write area({name}) or perimeter({name})"))
            }
            _ => Err(format!("{name} has no value")),
        }
    }

    /// `word(arguments)`, when `word` measures something. Each argument is a word and where it starts.
    fn call(
        &mut self,
        word: &str,
        arguments: &[(String, usize)],
    ) -> Option<Result<String, String>> {
        let quantity = match word {
            "x" | "y" | "angle" => None,
            "distance" | "length" | "perimeter" | "area" | "radius" | "slope" | "dot" => {
                Some(Quantity::parse(word)?)
            }
            _ => return None,
        };
        // Each argument names an object, or a single one names several points.
        let exact: Result<Vec<Option<ObjectId>>, String> =
            arguments.iter().map(|(name, _)| self.exact(name)).collect();
        let targets = match (exact, arguments) {
            (Err(error), _) => return Some(Err(error)),
            (Ok(ids), _) if ids.iter().all(Option::is_some) => {
                for (id, (name, at)) in ids.iter().flatten().zip(arguments) {
                    let to = at + name.chars().count();
                    self.references.push((*at, to, *id));
                }
                ids.into_iter().flatten().collect()
            }
            (Ok(_), [(name, at)]) => match self.points(name, *at, space::corners(word)) {
                Ok(points) => points,
                Err(error) => return Some(Err(error)),
            },
            (Ok(ids), _) => {
                let at = ids.iter().position(Option::is_none).expect("one is none");
                return Some(Err(format!("there is nothing called {}", arguments[at].0)));
            }
        };
        let points = targets.iter().all(|id| self.kind(*id).is_point());
        Some(match (quantity, targets.as_slice()) {
            (None, [id]) if word != "angle" && points => Ok(self.ask(if word == "x" {
                Ask::X(*id)
            } else {
                Ask::Y(*id)
            })),
            (None, _) if word != "angle" => Err(format!("write {word}(A) for a point A")),
            (None, [id]) if !points => self.value(*id, &arguments[0].0),
            (None, ids) if points => self.angle(ids),
            (None, _) => self.angle(&[]),
            (Some(Quantity::Length), [_, _]) if points => self.measure(Quantity::Distance, targets),
            (Some(Quantity::Area | Quantity::Perimeter), ids) if points && ids.len() > 2 => {
                let different: BTreeSet<_> = ids.iter().collect();
                if different.len() < ids.len() {
                    return Some(Err("a polygon needs different points".into()));
                }
                let polygon = self.add(ObjectKind::Polygon { vertices: targets });
                self.measure(quantity.expect("a quantity"), vec![polygon])
            }
            (Some(quantity), _) => self.measure(quantity, targets),
        })
    }

    /// The formula `chars`, which starts at `at` in the text, in the words of the formula language.
    pub(crate) fn translate(&mut self, chars: &[char], at: usize) -> Result<String, String> {
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            let end = word_at(chars, i);
            if chars[i] == '∠' {
                let from = i + 1;
                let to = word_at(chars, from);
                let word: String = chars[from..to].iter().collect();
                if let Some(answer) = self.space_angle(&word, at + from)? {
                    out += &answer;
                    i = to;
                    continue;
                }
                let points = self.points(&word, at + from, |n| n == 3).map_err(|e| {
                    format!("{e}; an angle needs three points, the vertex in the middle: ∠BAC")
                })?;
                out += &self.angle(&points)?;
                i = to;
                continue;
            }
            if end == i {
                // A number takes its exponent with it: 1e5 is not a name.
                out.push(chars[i]);
                i += 1;
                if chars[i - 1].is_ascii_digit() && matches!(chars.get(i), Some('e' | 'E')) {
                    let digit = i + 1 + usize::from(matches!(chars.get(i + 1), Some('+' | '-')));
                    if chars.get(digit).is_some_and(char::is_ascii_digit) {
                        out.extend(&chars[i..=digit]);
                        i = digit + 1;
                    }
                }
                continue;
            }
            let word: String = chars[i..end].iter().collect();
            if chars.get(end) == Some(&'(') {
                let close = chars[end..].iter().position(|c| *c == ')');
                let close = end + close.ok_or("missing ')'")?;
                let inside = &chars[end + 1..close];
                let mut arguments = Vec::new();
                let mut from = 0;
                for part in inside.split(|c| *c == ',') {
                    let lead = part.iter().take_while(|c| c.is_whitespace()).count();
                    let name: String = part.iter().collect();
                    arguments.push((name.trim().to_string(), at + end + 1 + from + lead));
                    from += part.len() + 1;
                }
                if !self.calls(&word, &arguments) {
                    if let Some(answer) = self.space_call(&word, &arguments)? {
                        out += &answer;
                        i = close + 1;
                        continue;
                    }
                    if let Some(answer) = self.call(&word, &arguments) {
                        out += &answer?;
                        i = close + 1;
                        continue;
                    }
                }
            }
            if self.known(&word) || self.derives(&word, at + i, chars.get(end) == Some(&'(')) {
                out += &word;
                i = end;
                continue;
            }
            if let Some(answer) = self.space_word(&word, at + i)? {
                out += &answer;
                i = end;
                continue;
            }
            out += &match self.exact(&word)? {
                Some(id) => {
                    self.references.push((at + i, at + end, id));
                    self.value(id, &word)?
                }
                None if self.figure.parameters.iter().any(|p| p.name == word)
                    || is_reserved(&word)
                    || matches!(word.as_str(), "x" | INTEGRAL) =>
                {
                    word
                }
                None => {
                    let ends = self.points(&word, at + i, |n| n == 2)?;
                    self.measure(Quantity::Distance, ends)?
                }
            };
            i = end;
        }
        Ok(out)
    }

    /// The formula `chars` with, after a colon, how many decimals to write.
    fn read(&mut self, chars: &[char], at: usize) -> Result<Reading, String> {
        let (chars, decimals) = match chars.iter().rposition(|c| *c == ':') {
            None => (chars, None),
            Some(colon) => {
                let places: String = chars[colon + 1..].iter().collect();
                match places.trim().parse::<usize>() {
                    Ok(n) if n <= MOST_DECIMALS => (&chars[..colon], Some(n)),
                    _ => {
                        return Err(format!(
                            "after ':' stands how many decimals to write, 0 to {MOST_DECIMALS}"
                        ))
                    }
                }
            }
        };
        let lead = chars.iter().take_while(|c| c.is_whitespace()).count();
        let name: String = chars.iter().collect();
        let name = name.trim();
        if name.is_empty() {
            return Err("write a value between { and }".into());
        }
        if let Some(place) = self.space_place(name, at + lead, decimals)? {
            return Ok(place);
        }
        if let Some(id) = self.exact(name).unwrap_or_default() {
            if self.kind(id).is_point() {
                let from = at + lead;
                self.references
                    .push((from, from + name.chars().count(), id));
                return Ok(Reading::Place(id, decimals));
            }
        }
        let known = self.asks.len();
        let source = self.translate(chars, at)?;
        let (mut scope, _) = self.figure.expr_context(None);
        scope
            .params
            .extend((known..self.asks.len()).map(answer_name));
        let formula = Expr::parse_in(source.trim(), &scope).map_err(|e| e.message)?;
        Ok(Reading::Value(formula, decimals))
    }

    /// The parts of what is written in a text, with formulas of LaTeX if `math`. `\{` and `\}` are plain braces.
    fn pieces(&mut self, content: &str, math: bool) -> Vec<Piece> {
        let chars: Vec<char> = content.chars().collect();
        let mut formulas = if math { formulas(&chars) } else { Vec::new() }
            .into_iter()
            .peekable();
        let mut pieces = Vec::new();
        let (mut words, mut i) = (String::new(), 0);
        while i < chars.len() {
            if let Some((from, to)) = formulas.next_if(|(from, _)| *from == i) {
                // There braces are LaTeX, and a value stands in `\val{…}`.
                while i < to {
                    let after = &chars[i..to];
                    let value = after
                        .starts_with(&VALUE)
                        .then(|| after.iter().position(|c| *c == '}'));
                    if let Some(Some(long)) = value {
                        let start = i + VALUE.len();
                        pieces.push(Piece::Words(std::mem::take(&mut words)));
                        pieces.push(Piece::InTex(self.read(&chars[start..i + long], start)));
                        i += long + 1;
                    } else {
                        // `\\` and `\{` stay whole.
                        let whole = if chars[i] == '\\' { 2 } else { 1 }.min(to - i);
                        words.extend(&chars[i..i + whole]);
                        i += whole;
                    }
                }
                debug_assert!(from <= to);
                continue;
            }
            match (chars[i], chars.get(i + 1)) {
                ('\\', Some(brace @ ('{' | '}'))) => {
                    words.push(*brace);
                    i += 2;
                }
                ('{', _) => {
                    let end = formulas.peek().map_or(chars.len(), |(from, _)| from - 1);
                    let Some(long) = chars[i..end].iter().position(|c| *c == '}') else {
                        // Not closed: it is taken as it stands.
                        words.extend(&chars[i..end]);
                        i = end;
                        continue;
                    };
                    pieces.push(Piece::Words(std::mem::take(&mut words)));
                    pieces.push(Piece::Formula(self.read(&chars[i + 1..i + long], i + 1)));
                    i += long + 1;
                }
                (c, _) => {
                    words.push(c);
                    i += 1;
                }
            }
        }
        pieces.push(Piece::Words(words));
        pieces
    }
}

/// The name the answer to a question has in a formula.
pub(crate) fn answer_name(k: usize) -> String {
    format!("_live{k}")
}

/// What the figure `asked` answers to each question, NaN where it has no answer, and whether that is an angle, which
/// is written in degrees.
pub(crate) fn answers(
    asked: &Construction,
    asks: &[Ask],
    positions: &HashMap<ObjectId, Vec2>,
) -> Vec<(f64, bool)> {
    let measured: HashMap<ObjectId, f64> = if asks.iter().any(|a| matches!(a, Ask::Measured(_))) {
        asked
            .view_measurements(asked.view_map(), PIXELS_PER_UNIT)
            .into_iter()
            .filter_map(|m| Some((m.id, m.value?)))
            .collect()
    } else {
        HashMap::new()
    };
    // Spacetime measures an angle as a rapidity, which is a plain number.
    let plain = asked.is_minkowski() || asked.ck_spacetime();
    let turned: HashMap<ObjectId, f64> = if asks.iter().any(|a| matches!(a, Ask::Angle(..))) {
        asked
            .view_angles(asked.view_map())
            .into_iter()
            .map(|(id, .., size)| (id, size))
            .collect()
    } else {
        HashMap::new()
    };
    asks.iter()
        .map(|ask| {
            let value = match ask {
                Ask::Measured(id) => measured.get(id).copied(),
                Ask::X(id) => positions.get(id).map(|p| asked.counted(*p).x),
                Ask::Y(id) => positions.get(id).map(|p| asked.counted(*p).y),
                Ask::Angle(id) => turned.get(id).copied(),
                Ask::Known(value, angle) => return (*value, *angle),
            };
            let angle = matches!(ask, Ask::Angle(..)) && !plain;
            (value.unwrap_or(f64::NAN), angle)
        })
        .collect()
}

/// Whether `e` is an angle, when the names in `angles` are.
fn unit(e: &Expr, angles: &BTreeSet<String>) -> Result<Unit, String> {
    Ok(match e {
        Expr::Var(name) if angles.contains(name) => Unit::Angle,
        Expr::Number(v) if [0.0, PI, TAU].contains(v) => Unit::Either,
        // `30°`.
        Expr::Binary(Op::Mul, _, by) if **by == Expr::Number(PI / 180.0) => Unit::Angle,
        Expr::Neg(e) => unit(e, angles)?,
        Expr::Binary(op @ (Op::Add | Op::Sub | Op::Mul | Op::Div), left, right) => {
            match (op, unit(left, angles)?, unit(right, angles)?) {
                (Op::Add | Op::Sub, a, Unit::Either) | (Op::Add | Op::Sub, Unit::Either, a) => a,
                (Op::Add | Op::Sub, a, b) if a == b => a,
                (Op::Add | Op::Sub, ..) => {
                    return Err("an angle and a plain number do not add up: write 180°".into())
                }
                (_, a, Unit::Plain) => a,
                (Op::Mul, Unit::Plain, b) => b,
                _ => Unit::Plain,
            }
        }
        Expr::Call("abs" | "min" | "max", of) if !of.is_empty() => {
            let units = of
                .iter()
                .map(|e| unit(e, angles))
                .collect::<Result<Vec<_>, _>>()?;
            if units.iter().all(|u| *u == units[0]) {
                units[0]
            } else {
                Unit::Plain
            }
        }
        _ => Unit::Plain,
    })
}

/// A number as measurements are written, or with so many decimals.
fn written_number(value: f64, decimals: Option<usize>) -> String {
    let Some(n) = decimals else {
        return number(value);
    };
    let text = format!("{value:.n$}");
    match text.strip_prefix('-') {
        // What rounds to zero has no sign.
        Some(size) if size.chars().all(|c| matches!(c, '0' | '.')) => size.into(),
        Some(size) => format!("−{size}"),
        None => text,
    }
}

/// `value` as LaTeX writes it.
fn in_tex(value: &str) -> String {
    value.replace('−', "-").replace('°', "^\\circ")
}

/// Whether a text of this content has values or plain braces in it.
pub(crate) fn is_live(content: &str) -> bool {
    content.contains(['{', '}'])
}

impl GeometryObject {
    /// The name an object goes by: its own, or, for a point, the one it is drawn with.
    fn written_name(&self) -> Option<String> {
        self.label
            .clone()
            .or_else(|| self.kind.is_point().then(|| format!("P{}", self.id.0)))
    }

    /// The name that stands beside a point: none when it is hidden.
    pub(crate) fn drawn_name(&self) -> Option<String> {
        let hidden = self.style.as_ref().is_some_and(|s| s.name_hidden);
        self.written_name().filter(|_| !hidden)
    }
}

impl Construction {
    /// The texts with values in them, whether they have formulas too, and whether they were written with something in space.
    fn live_contents(&self) -> impl Iterator<Item = (ObjectId, &str, bool, bool)> {
        self.objects.iter().filter_map(|o| match &o.kind {
            ObjectKind::Text {
                content,
                live: true,
                math,
                space,
                ..
            } => Some((o.id, content.as_str(), *math, *space)),
            _ => None,
        })
    }

    /// A slider with a step stands on a number of few digits, which a text writes in full.
    fn written_in_full(&self, formula: &Expr) -> Option<String> {
        let Expr::Var(name) = formula else {
            return None;
        };
        let slider = self.parameters.iter().find(|p| p.name == *name)?;
        let digits = slider.value.abs().to_string();
        let after = digits.split_once('.').map_or(0, |(_, after)| after.len());
        (slider.step.is_some() && after <= MOST_DECIMALS)
            .then(|| written_number(slider.value, Some(after)))
    }

    /// What every text with values in it says now.
    pub fn live_texts(&self) -> BTreeMap<ObjectId, LiveText> {
        if self.live_contents().next().is_none() {
            return BTreeMap::new();
        }
        let mut reader = Reader::new(self);
        let texts: Vec<(ObjectId, Vec<Piece>, bool)> = self
            .live_contents()
            .map(|(id, content, math, strict)| {
                (reader.space.strict, reader.space.used) = (strict, false);
                let pieces = reader.pieces(content, math);
                (id, pieces, reader.space.used)
            })
            .collect();
        let Reader { asked, asks, .. } = reader;
        let positions = self.positions();
        let (_, earlier) = self.expr_context(None);
        let mut env = self.expr_env(&earlier);
        let names: Vec<String> = (0..asks.len()).map(answer_name).collect();
        let mut in_degrees = BTreeSet::new();
        for (name, (value, angle)) in names.iter().zip(answers(&asked, &asks, &positions)) {
            if angle {
                in_degrees.insert(name.clone());
            }
            env.params.insert(name, value);
        }
        let say = |reading: Result<Reading, String>| -> Result<String, String> {
            let gone = || "it is not defined now".to_string();
            match reading? {
                Reading::Place(id, decimals) => {
                    let p = positions.get(&id).ok_or_else(gone)?;
                    let [x, y] = [p.x, p.y].map(|v| written_number(v, decimals));
                    Ok(format!("({x}, {y})"))
                }
                Reading::Spot(place) => place.ok_or_else(gone),
                Reading::Value(formula, decimals) => {
                    let degrees = unit(&formula, &in_degrees)? == Unit::Angle;
                    let value = formula.eval_in(f64::NAN, &env);
                    if !value.is_finite() {
                        return Err(gone());
                    }
                    let full = self.written_in_full(&formula);
                    Ok(if degrees {
                        format!("{}°", written_number(value.to_degrees(), decimals))
                    } else if let (None, Some(full)) = (decimals, full) {
                        full
                    } else {
                        written_number(value, decimals)
                    })
                }
            }
        };
        texts
            .into_iter()
            .map(|(id, pieces, space)| {
                let mut text = LiveText {
                    shown: String::new(),
                    problem: None,
                    space,
                };
                for piece in pieces {
                    let (reading, tex) = match piece {
                        Piece::Words(words) => {
                            text.shown += &words;
                            continue;
                        }
                        Piece::Formula(reading) => (reading, false),
                        Piece::InTex(reading) => (reading, true),
                    };
                    let value = say(reading).unwrap_or_else(|problem| {
                        text.problem.get_or_insert(problem);
                        "?".into()
                    });
                    text.shown += &if tex {
                        format!("\\val{{{}}}", in_tex(&value))
                    } else {
                        value
                    };
                }
                (id, text)
            })
            .collect()
    }

    /// Whether some text writes a value of the object `id`, or some formula names it.
    pub(crate) fn is_written(&self, id: ObjectId) -> bool {
        !self.formulas_with(id).is_empty() || !self.references_to(id).is_empty()
    }

    /// The equations and the areas with a formula that names the object `id`.
    fn formulas_with(&self, id: ObjectId) -> Vec<ObjectId> {
        let named = |kind: &ObjectKind| match kind {
            ObjectKind::Implicit { refs, .. } | ObjectKind::PointAt { refs, .. } => {
                refs.iter().any(|(_, of)| *of == id)
            }
            ObjectKind::GraphArea(area) => area.refs.iter().any(|(_, of)| *of == id),
            _ => false,
        };
        let users = self.objects.iter().filter(|o| named(&o.kind));
        users.map(|o| o.id).collect()
    }

    /// Where the texts name an object, as `found` picks from what a reader noted: each text with the stretches of its
    /// content, in order.
    fn places_in_texts(
        &self,
        found: impl Fn(&Reader) -> Vec<(usize, usize)>,
    ) -> Vec<(ObjectId, Vec<(usize, usize)>)> {
        if self.live_contents().next().is_none() {
            return Vec::new();
        }
        let mut reader = Reader::new(self);
        self.live_contents()
            .filter_map(|(text, content, math, strict)| {
                reader.references.clear();
                reader.space.references.clear();
                reader.space.strict = strict;
                reader.pieces(content, math);
                let mut at = found(&reader);
                at.sort_unstable();
                at.dedup();
                (!at.is_empty()).then_some((text, at))
            })
            .collect()
    }

    fn references_to(&self, id: ObjectId) -> Vec<(ObjectId, Vec<(usize, usize)>)> {
        self.places_in_texts(|reader| {
            let named = reader.references.iter().filter(|(.., of)| *of == id);
            named.map(|(from, to, _)| (*from, *to)).collect()
        })
    }

    /// The same of an object of space.
    pub(crate) fn references_to_solid(&self, id: SolidId) -> Vec<(ObjectId, Vec<(usize, usize)>)> {
        self.places_in_texts(|reader| {
            let named = reader.space.references.iter().filter(|(.., of)| *of == id);
            named.map(|(from, to, _)| (*from, *to)).collect()
        })
    }

    /// Writes `name` in the texts at `places`. A name such as `my point` cannot stand in a formula; they keep the old one then.
    pub(crate) fn rename_in_texts(
        &mut self,
        places: Vec<(ObjectId, Vec<(usize, usize)>)>,
        name: Option<String>,
    ) {
        let Some(name) = name.filter(|name| is_word(name)) else {
            return;
        };
        for (text, at) in places {
            let object = self.objects.iter_mut().find(|o| o.id == text);
            if let Some(ObjectKind::Text { content, .. }) = object.map(|o| &mut o.kind) {
                let mut chars: Vec<char> = content.chars().collect();
                for (from, to) in at.into_iter().rev() {
                    chars.splice(from..to, name.chars());
                }
                if chars.len() <= drawn::MAX_TEXT_CHARS {
                    *content = chars.into_iter().collect();
                }
            }
        }
    }

    /// Names an object, and changes its name in the texts that write a value of it and in the equations that use it.
    pub fn set_label(&mut self, id: ObjectId, label: Option<String>) -> Result<(), GeometryError> {
        if let Some(text) = &label {
            crate::check_label(text)?;
        }
        let name = label.clone().unwrap_or_default();
        // Formulas call a function by its new name (see [`crate::calls`]).
        let function = |o: &&GeometryObject| matches!(o.kind, ObjectKind::Function { .. });
        let old = self.get(id).filter(function).and_then(|o| o.label.clone());
        let renamed = old.zip(label.clone());
        self.keeping_equations(&name, renamed, |c| {
            c.renaming_calls(id, |c| c.rename(id, label))?;
            for user in c.formulas_with(id) {
                c.rename_in_formulas(user);
            }
            Ok(())
        })
    }

    fn rename(&mut self, id: ObjectId, label: Option<String>) -> Result<(), GeometryError> {
        let places = self.references_to(id);
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or(GeometryError::UnknownObject(id))?;
        object.label = label;
        let name = word_for(object);
        self.rename_in_texts(places, name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{History, Parameter, Vec2};

    /// A 3-4-5 triangle: B at the right angle, AB = 3, BC = 4.
    fn triangle() -> (Construction, [ObjectId; 3]) {
        let mut c = Construction::new();
        let ids = [("A", 0.0, 3.0), ("B", 0.0, 0.0), ("C", 4.0, 0.0)].map(|(name, x, y)| {
            let id = c.add_point(Vec2::new(x, y)).unwrap();
            c.set_label(id, Some(name.into())).unwrap();
            id
        });
        (c, ids)
    }

    fn arrow(c: &mut Construction, from: ObjectId, to: ObjectId) -> ObjectId {
        let id = c.add_segment(from, to).unwrap();
        let style = crate::Style {
            arrow: true,
            ..Default::default()
        };
        c.set_style(id, Some(style)).unwrap();
        id
    }

    fn slider(c: &mut Construction, name: &str, value: f64) {
        c.set_parameter(Parameter {
            name: name.into(),
            value,
            min: -100.0,
            max: 100.0,
            step: None,
        })
        .unwrap();
    }

    fn read(c: &Construction, content: &str) -> LiveText {
        let mut c = c.clone();
        let id = c.add_text(content, Vec2::ZERO, None).unwrap();
        c.live_texts().remove(&id).unwrap_or(LiveText {
            shown: content.into(),
            problem: None,
            space: false,
        })
    }

    fn says(c: &Construction, content: &str) -> String {
        let text = read(c, content);
        assert_eq!(text.problem, None, "{content}");
        text.shown
    }

    #[test]
    fn both_ways_of_writing_give_the_same_values() {
        let (mut c, [a, b, d]) = triangle();
        slider(&mut c, "k", 1.5);
        let side = arrow(&mut c, b, d);
        c.set_label(side, Some("a".into())).unwrap();
        let polygon = c.add_polygon(&[a, b, d]).unwrap();
        c.set_label(polygon, Some("T".into())).unwrap();
        c.add_function("x^2 + k").unwrap();
        let f = c.objects().last().unwrap().id;
        c.set_label(f, Some("f".into())).unwrap();
        let circle = c.add_circle(b, d).unwrap();
        c.set_label(circle, Some("c".into())).unwrap();
        let hypotenuse = c.add_line(a, d).unwrap();
        c.set_label(hypotenuse, Some("h".into())).unwrap();
        let other = arrow(&mut c, b, a);
        c.set_label(other, Some("v".into())).unwrap();
        for (content, wanted) in [
            ("{radius(c)}, {area(c)}", "4, 50.27"),
            ("{slope(h)}, {dot(a, v)}", "−0.75, 0"),
            ("{BC}", "4"),
            ("{distance(B, C)}", "4"),
            ("{distance(BC)}", "4"),
            ("{length(a)}", "4"),
            ("{a}", "4"),
            ("a² = {BC^2}", "a² = 16"),
            ("{AB² + BC²} = {AC²}", "25 = 25"),
            ("{∠BAC}", "53.13°"),
            ("{angle(BAC)}", "53.13°"),
            ("{angle(B, A, C)}", "53.13°"),
            ("{∠CAB:0}", "53°"),
            ("{∠BAC + ∠ABC + ∠ACB}", "180°"),
            ("{180° - ∠ABC}", "90°"),
            ("{pi/2 - ∠BAC:2}", "36.87°"),
            ("{∠ABC/2}", "45°"),
            ("{cos(∠BAC)}", "0.6"),
            ("{∠ABC / ∠ABC}", "1"),
            ("{area(ABC)}", "6"),
            ("{area(A, B, C)}", "6"),
            ("{area(T)}", "6"),
            ("{perimeter(ABC)}", "12"),
            ("{perimeter(T)}", "12"),
            ("{A}", "(0, 3)"),
            ("{C:2}", "(4.00, 0.00)"),
            ("{x(C)} and {y(A)}", "4 and 3"),
            ("{k}, {2k + 1}, {f(3)}", "1.5, 4, 10.5"),
            ("{2BC*k}", "12"),
            ("{BC/3}", "1.333"),
            ("{BC/3:5}", "1.33333"),
            ("{-BC/3:1}", "−1.3"),
            ("{0 - 1/1000:2}", "0.00"),
            ("{1e3 + 1}", "1001"),
            ("\\{BC\\} is {BC}", "{BC} is 4"),
            ("nothing here", "nothing here"),
            ("open {BC", "open {BC"),
        ] {
            assert_eq!(says(&c, content), wanted, "{content}");
        }
    }

    #[test]
    fn the_law_of_cosines_holds_however_the_triangle_is_dragged() {
        let (mut c, [a, ..]) = triangle();
        for (x, y) in [(1.0, 2.0), (-3.0, 1.0), (2.0, -4.0)] {
            c.move_point(a, Vec2::new(x, y)).unwrap();
            let left = says(&c, "{BC^2:6}");
            assert_eq!(left, says(&c, "{AC^2 + AB^2 - 2*AC*AB*cos(∠BAC):6}"));
        }
    }

    #[test]
    fn what_has_no_value_is_a_question_mark_with_a_reason() {
        let (mut c, [a, b, d]) = triangle();
        slider(&mut c, "k", 0.0);
        let line = c.add_line(a, b).unwrap();
        let other = c.add_line(b, d).unwrap();
        let meet = c.add_intersection(line, other, 0).unwrap();
        c.set_label(meet, Some("M".into())).unwrap();
        assert_eq!(says(&c, "{AM}"), "3");
        for (content, reason) in [
            ("{AZ}", "called AZ"),
            ("{1/k}", "not defined"),
            ("{A + 1}", "is a point"),
            ("{∠AB}", "three points"),
            ("{180 - ∠ABC}", "write 180°"),
            ("{BC:x}", "decimals"),
            ("{}", "between"),
            ("{BC +}", "missing"),
            ("{area(AB)}", "called AB"),
            ("{x(2)}", "called 2"),
            ("{dot(AB, BC)}", "called AB"),
            ("{distance(B, C}", "missing ')'"),
        ] {
            let text = read(&c, content);
            assert_eq!(text.shown, "?", "{content}");
            let problem = text.problem.unwrap();
            assert!(problem.contains(reason), "{content}: {problem}");
        }
        // The lines become parallel: the point is not defined, and the rest of the text stays.
        c.move_point(a, Vec2::new(4.0, 0.0)).unwrap();
        assert_eq!(read(&c, "AM = {AM}, BC = {BC}").shown, "AM = ?, BC = 4");
        // Two objects of one name.
        c.set_label(d, Some("B".into())).unwrap();
        assert!(read(&c, "{AB}").problem.unwrap().contains("more than one"));
    }

    #[test]
    fn names_that_can_be_split_in_two_ways_are_refused() {
        let mut c = Construction::new();
        for (name, x) in [("A", 0.0), ("AB", 1.0), ("BC", 3.0), ("C", 6.0)] {
            let id = c.add_point(Vec2::new(x, 0.0)).unwrap();
            c.set_label(id, Some(name.into())).unwrap();
        }
        let text = read(&c, "{ABC}");
        assert!(text.problem.unwrap().contains("more than one way"));
        assert_eq!(says(&c, "{distance(A, BC)}"), "3");
        // A point without a name goes by the one it is drawn with.
        let id = c.add_point(Vec2::new(10.0, 0.0)).unwrap();
        assert_eq!(says(&c, &format!("{{CP{}}}", id.0)), "4");
        let long = format!("{{{}}}", "A".repeat(1500));
        assert_eq!(read(&c, &long).shown, "?");
    }

    #[test]
    fn a_new_name_is_carried_into_the_texts_and_undone_with_them() {
        let (mut c, [a, b, _]) = triangle();
        let mut history = History::new();
        let id = c
            .add_text(
                "AB = {AB}, {∠BAC}, {area(A, B, C)}, {A}",
                Vec2::ZERO,
                Some(a),
            )
            .unwrap();
        let content = |c: &Construction| match &c.get(id).unwrap().kind {
            ObjectKind::Text { content, .. } => content.clone(),
            _ => panic!("a text"),
        };
        let before = c.to_json().unwrap();
        let said = c.live_texts();
        history.record_label(&mut c, a, Some("M'".into())).unwrap();
        assert_eq!(content(&c), "AB = {M'B}, {∠BM'C}, {area(M', B, C)}, {M'}");
        assert_eq!(c.live_texts(), said);
        assert!(history.undo(&mut c));
        assert_eq!(c.to_json().unwrap(), before);
        c.set_label(b, None).unwrap();
        assert!(content(&c).starts_with("AB = {AP2}"));
        // A name no formula can hold, and an object that goes.
        c.set_label(a, Some("the top".into())).unwrap();
        assert!(content(&c).starts_with("AB = {AP2}"));
        assert!(c.live_texts()[&id].shown.starts_with("AB = ?"));
        assert!(!history.can_undo());
    }

    #[test]
    fn an_old_text_with_braces_says_what_it_said() {
        let (mut c, _) = triangle();
        c.add_text("{BC}", Vec2::ZERO, None).unwrap();
        let new = c.to_json().unwrap();
        assert!(new.contains("\"live\""));
        let mut file: serde_json::Value = serde_json::from_str(&new).unwrap();
        for object in file["objects"].as_array_mut().unwrap() {
            object["kind"]["data"]
                .as_object_mut()
                .unwrap()
                .remove("live");
        }
        let old = Construction::from_json(&file.to_string()).unwrap();
        assert!(old.live_texts().is_empty());
        assert!(old.to_svg().unwrap().contains(">{BC}</text>"));
        assert!(!old.to_json().unwrap().contains("\"live\""));
    }

    #[test]
    fn a_text_writes_derivatives_and_integrals() {
        let (mut c, [a, ..]) = triangle();
        slider(&mut c, "k", 2.0);
        let f = c.add_formula("f(x) = x^2").unwrap();
        for (content, shown) in [
            ("{f(3)}", "9"),
            ("{f'(3)}", "6"),
            ("{f''(k)}", "2"),
            ("{f'(x(C)) + k}", "10"),
            ("{integral(f, 0, 3)}", "9"),
            ("{integral(f, y(A), x(B))}", "−9"),
            ("{integral(f', 0, k):1}", "4.0"),
            ("{integral(x^3 + k, 0, 2)}", "8"),
            ("{integral(sin, 0, pi)}", "2"),
        ] {
            assert_eq!(says(&c, content), shown, "{content}");
        }
        for (content, problem) in [
            ("{integral(1/x, -1, 1)}", "it is not defined now"),
            ("{h'(1)}", "there is nothing called h'"),
        ] {
            let text = read(&c, content);
            assert_eq!(text.shown, "?", "{content}");
            assert_eq!(text.problem.as_deref(), Some(problem), "{content}");
        }
        let texts = ["{f'(3)}, {integral(f', 0, k)} and {integral(f, 0, 1)}"];
        let id = c.add_text(texts[0], Vec2::ZERO, None).unwrap();
        c.set_label(f, Some("g".into())).unwrap();
        let ObjectKind::Text { content, .. } = &c.get(id).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(
            content,
            "{g'(3)}, {integral(g', 0, k)} and {integral(g, 0, 1)}"
        );
        // An equation too may take the ends of an integral from the figure.
        let curve = c
            .add_formula("y = integral(g, y(A), x) + g'(y(A))")
            .unwrap();
        c.move_point(a, Vec2::new(0.0, 1.0)).unwrap();
        let runs = c.implicit_runs(
            curve,
            (Vec2::new(-3.0, -3.0), Vec2::new(3.0, 12.0)),
            (100, 100),
        );
        let near = |x: f64| x.powi(3) / 3.0 - 1.0 / 3.0 + 2.0;
        let (mut most, mut count) = (0.0_f64, 0);
        for p in runs.unwrap().into_iter().flatten() {
            (most, count) = (most.max((p.y - near(p.x)).abs()), count + 1);
        }
        assert!(count > 50 && most < 1e-3, "{count} places, {most} off");
        c.set_label(curve, Some("q".into())).unwrap();
        c.set_label(f, Some("h".into())).unwrap();
        let ObjectKind::Implicit { expression, .. } = &c.get(curve).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(expression, "y = integral(h, y(A), x) + h'(y(A))");
    }

    #[test]
    fn formulas_write_values_in_their_own_way() {
        let (mut c, [a, b, corner]) = triangle();
        let square = c
            .add_text(r"so $a^2 = \val{BC^2:2}$ and {BC}", Vec2::ZERO, None)
            .unwrap();
        let sine = r"$\frac{BC}{\sin A} = \val{BC/sin(∠BAC):2}$";
        let sines = c.add_text(sine, Vec2::ZERO, None).unwrap();
        let said = |c: &Construction, id| c.live_texts()[&id].shown.clone();
        assert_eq!(said(&c, square), r"so $a^2 = \val{16.00}$ and 4");
        assert_eq!(said(&c, sines), r"$\frac{BC}{\sin A} = \val{5.00}$");
        c.move_point(corner, Vec2::new(5.0, 0.0)).unwrap();
        assert_eq!(said(&c, square), r"so $a^2 = \val{25.00}$ and 5");
        // Another name: the values take it over, and what LaTeX says is left alone.
        let mut history = History::default();
        history.record_label(&mut c, a, Some("M".into())).unwrap();
        history.record_label(&mut c, b, Some("O".into())).unwrap();
        let content = |id| match &c.get(id).unwrap().kind {
            ObjectKind::Text { content, .. } => content.clone(),
            _ => panic!("a text"),
        };
        assert_eq!(
            content(sines),
            r"$\frac{BC}{\sin A} = \val{OC/sin(∠OMC):2}$"
        );
        assert_eq!(content(square), r"so $a^2 = \val{OC^2:2}$ and {OC}");
        // Signs, degrees, points, and what is not defined.
        for (text, shown) in [
            (r"$\val{x(M) - 1.5}$", r"$\val{-1.5}$"),
            (r"$\val{∠MOC}$", r"$\val{90^\circ}$"),
            (r"$M\val{M:1}$", r"$M\val{(0.0, 3.0)}$"),
            (r"$\frac{1}{\val{QQ}}$", r"$\frac{1}{\val{?}}$"),
            // Braces of LaTeX are no values, and a brace that is not closed does not reach into a formula.
            (
                r"{ $\{\frac{a}{b}\}\\val{OC}$",
                r"{ $\{\frac{a}{b}\}\\val{OC}$",
            ),
            (
                r"it costs \$5 and {OC}, not $$",
                r"it costs \$5 and 5, not $$",
            ),
        ] {
            c.set_text(square, text).unwrap();
            assert_eq!(said(&c, square), shown, "{text}");
        }
    }

    #[test]
    fn an_old_text_keeps_its_dollar_signs() {
        let old = r#"{"schema_version":2,"next_id":2,"metadata":{},"objects":[{"id":1,"kind":{"type":"text","data":{"content":"Cost: $5 and $7","position":{"x":0.0,"y":0.0}}}}]}"#;
        let mut c = Construction::from_json(old).unwrap();
        let saved = c.to_json().unwrap();
        assert!(!saved.contains("\"math\""));
        assert_eq!(
            Construction::from_json(&saved).unwrap().to_json().unwrap(),
            saved
        );
        assert!(c.to_svg().unwrap().contains(">Cost: $5 and $7</text>"));
        // Written anew, the same words have a formula in them, unless the signs are said to be dollars.
        let id = c.objects()[0].id;
        c.set_text(id, "Cost: $5 and $7").unwrap();
        assert!(c.to_json().unwrap().contains("\"math\": true"));
        c.set_text(id, r"Cost: \$5 and \$7").unwrap();
        assert!(c.to_svg().unwrap().contains(">Cost: $5 and $7</text>"));
    }

    #[test]
    fn the_examples_of_the_guide_say_what_they_should() {
        let said = |file: &str, set: Option<(&str, f64)>| {
            let mut c = Construction::from_json(file).unwrap();
            if let Some((name, value)) = set {
                slider(&mut c, name, value);
            }
            let text = c.live_texts().into_values().next().unwrap();
            assert_eq!(text.problem, None);
            text.shown
        };
        let tangent = include_str!("../../../examples/tangent.pnm.json");
        assert_eq!(
            said(tangent, None),
            "slope of the tangent: 1.00\nslope of the secant: 2.00"
        );
        assert_eq!(
            said(tangent, Some(("a", -1.0))),
            "slope of the tangent: −2.00\nslope of the secant: −4.00"
        );
        let system = include_str!("../../../examples/inequalities.pnm.json");
        assert_eq!(
            said(system, None),
            "F = 3x + 4y\nF(A) = 15, F(B) = 18, F(C) = 16"
        );
        assert_eq!(
            said(system, Some(("m", 5.0))),
            "F = 3x + 4y\nF(A) = 15, F(B) = 15, F(C) = 10"
        );
        // An ellipse, a parabola and a hyperbola, by where M is. N stays on it, and F where the equation has it.
        let conic = include_str!("../../../examples/conic.pnm.json");
        assert_eq!(said(conic, None), "e = MF/MH = 0.60\nNF/NK = 0.60");
        let mut c = Construction::from_json(conic).unwrap();
        for (x, y, e) in [
            (1.5, 6f64.sqrt() + 0.1, "0.85"),
            (0.0, 2.0, "1.00"),
            (-1.0, 1.0, "1.41"),
        ] {
            c.move_point(ObjectId(5), Vec2::new(x, y)).unwrap();
            let shown = c.live_texts().into_values().next().unwrap().shown;
            assert_eq!(shown, format!("e = MF/MH = {e}\nNF/NK = {e}"));
        }
        assert!(c.move_point(ObjectId(1), Vec2::new(1.0, 0.0)).is_err());
    }

    #[test]
    fn every_picture_has_the_numbers_of_the_screen() {
        let (mut c, _) = triangle();
        c.add_text("BC = {BC}, {∠ABC}", Vec2::ZERO, None).unwrap();
        let options = crate::export::ExportOptions::default();
        assert!(c.to_svg().unwrap().contains(">BC = 4, 90°</text>"));
        let tikz = crate::export::to_tikz(&c, &options).unwrap();
        assert!(tikz.contains("BC = 4, 90$^\\circ$"), "{tikz}");
        let pdf = crate::export::to_pdf(&c, &options).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("(BC = 4, 90"));
        // Signs of geometry are not lost to a font that lacks them.
        c.add_text("∠ABC ≤ {∠ABC}, a² = {BC²}", Vec2::ZERO, None)
            .unwrap();
        let tikz = crate::export::to_tikz(&c, &options).unwrap();
        assert!(tikz.contains("$\\angle$ABC $\\le$ 90$^\\circ$, a$^2$ = 16"));
        let pdf = crate::export::to_pdf(&c, &options).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("(angle ABC <= 90"));
    }

    #[test]
    fn values_are_those_of_the_geometry_that_is_open() {
        let mut c = Construction::new_hyperbolic();
        let [a, b, _] = [("A", 0.0, 0.0), ("B", 0.5, 0.0), ("C", 0.0, 0.5)].map(|(name, x, y)| {
            let id = c.add_point(Vec2::new(x, y)).unwrap();
            c.set_label(id, Some(name.into())).unwrap();
            id
        });
        let distance = read(&c, "{AB}").shown;
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let measured = c.measurements(PIXELS_PER_UNIT)[0].value.unwrap();
        assert_eq!(distance, number(measured));
        // The angles of a triangle add up to less there.
        assert_eq!(says(&c, "{∠BAC}"), "90°");
        assert_ne!(says(&c, "{∠BAC + ∠ABC + ∠ACB}"), "180°");
    }

    /// The cube ABCD.A'B'C'D' of side 2 with what the lessons ask about it.
    fn cube() -> Construction {
        use crate::solid::SolidKind;
        let mut c = Construction::new();
        let mut at = HashMap::new();
        for (name, x, y, z) in [
            ("A", 0.0, 0.0, 0.0),
            ("B", 2.0, 0.0, 0.0),
            ("C", 2.0, 2.0, 0.0),
            ("D", 0.0, 2.0, 0.0),
            ("A'", 0.0, 0.0, 2.0),
            ("B'", 2.0, 0.0, 2.0),
            ("C'", 2.0, 2.0, 2.0),
            ("D'", 0.0, 2.0, 2.0),
        ] {
            let id = c.add_solid_point(crate::space::Vec3::new(x, y, z)).unwrap();
            c.set_solid_label(id, Some(name.into())).unwrap();
            at.insert(name, id);
        }
        let mut add = |name: &str, kind: SolidKind| {
            let id = c.add_solid(kind).unwrap();
            c.set_solid_label(id, Some(name.into())).unwrap();
        };
        let line = |a, b| SolidKind::Line { a: at[a], b: at[b] };
        let plane = |a, b, c| SolidKind::Plane {
            a: at[a],
            b: at[b],
            c: at[c],
        };
        add("d", line("A", "C'"));
        add("e", line("A", "B'"));
        // A segment stands for its whole line.
        add(
            "g",
            SolidKind::Segment {
                a: at["B"],
                b: at["C'"],
            },
        );
        add("h", line("A'", "B'"));
        add("P", plane("A", "B", "C"));
        add("Q", plane("A'", "B", "D"));
        add("R", plane("A'", "B'", "C'"));
        add(
            "T",
            SolidKind::Cube {
                a: at["A"],
                b: at["B"],
                c: at["C"],
            },
        );
        add(
            "S",
            SolidKind::Sphere {
                center: at["A"],
                through: at["B"],
            },
        );
        c
    }

    #[test]
    fn a_text_measures_a_cube() {
        let c = cube();
        for (text, said) in [
            ("{angle(d, P):3}", "35.264°"),
            ("{angle(P, d):3}", "35.264°"),
            ("{angle(e, g)}", "60°"),
            ("{distance(e, g):4}", "1.1547"),
            ("{angle(Q, P):3}", "54.736°"),
            ("{distance(A, Q):4}", "1.1547"),
            ("{AC'^2}", "12"),
            ("{∠BAC}, {angle(B, A, C)}", "45°, 45°"),
            ("{C'} {x(C')} {y(B')} {z(B')}", "(2, 2, 2) 2 0 2"),
            ("{area(ABC)} {area(ABCD)} {perimeter(ABCD)}", "2 4 8"),
            ("{area(T)} {volume(T)}", "24 8"),
            ("{radius(S)} {volume(S)/pi:3}", "2 10.667"),
            // Parallel things, and things that meet.
            (
                "{distance(h, P)} {distance(P, R)} {distance(C, h)}",
                "2 2 2.828",
            ),
            (
                "{distance(d, P)} {distance(P, Q)} {distance(d, e)}",
                "0 0 0",
            ),
            ("{angle(h, P)} {angle(P, R)} {angle(d, Q)}", "0° 0° 90°"),
            ("{g} {length(g)} {2g^2}", "2.828 2.828 16"),
        ] {
            assert_eq!(says(&c, text), said, "{text}");
        }
        for (text, reason) in [
            ("{AX}", "there is nothing called AX"),
            ("{area(d)}", "d has no area"),
            ("{volume(P)}", "P has no volume"),
            ("{radius(T)}", "T has no radius"),
            (
                "{distance(A, T)}",
                "a distance is between two points, lines or planes",
            ),
            (
                "{angle(A, P)}",
                "an angle is that of three points, or between two lines or planes",
            ),
            (
                "{A + 1}",
                "A is a point: write x(A), y(A), z(A) or a distance",
            ),
            ("{T}", "write area(T) or volume(T)"),
            ("{z(X)}", "there is nothing called X"),
            ("{slope(d)}", "there is no slope in space"),
        ] {
            let text = read(&c, text);
            assert!(text.shown.contains('?'), "{}", text.shown);
            assert_eq!(text.problem.as_deref(), Some(reason));
        }
    }

    #[test]
    fn a_new_name_in_space_is_carried_into_the_texts() {
        let mut c = cube();
        let text = c
            .add_text("{AB'} {∠BAC} {angle(d, P):1} {z(A)} {A}", Vec2::ZERO, None)
            .unwrap();
        let said = c.live_texts()[&text].shown.clone();
        let before = (c.solids.clone(), c.next_solid_id);
        c.set_solid_label(1, Some("M'".into())).unwrap();
        // Undone and done again, the texts go with it.
        let after = c.swap_solids(before.0, before.1);
        let written = |c: &Construction| match &c.get(text).unwrap().kind {
            ObjectKind::Text { content, .. } => content.clone(),
            _ => panic!(),
        };
        assert!(written(&c).starts_with("{AB'} {∠BAC}"));
        c.swap_solids(after.0, after.1);
        assert!(written(&c).starts_with("{M'B'} {∠BM'C}"));
        let line = c.solids.iter().find(|s| s.label.as_deref() == Some("d"));
        c.set_solid_label(line.unwrap().id, Some("m_1".into()))
            .unwrap();
        assert_eq!(written(&c), "{M'B'} {∠BM'C} {angle(m_1, P):1} {z(M')} {M'}");
        assert_eq!(c.live_texts()[&text].shown, said);
        // What is not defined now is a question mark, and so is what has gone.
        c.move_solid_point(3, crate::space::Vec3::new(4.0, 0.0, 0.0))
            .unwrap();
        let text = c.live_texts()[&text].clone();
        assert!(text.shown.starts_with("2.828 0° ?"), "{}", text.shown);
        assert_eq!(text.problem.as_deref(), Some("it is not defined now"));
    }

    #[test]
    fn a_name_of_the_plane_and_of_space_is_not_guessed_at() {
        // Written while there was nothing in space: the plane.
        let (mut c, _) = triangle();
        let old = c.add_text("{AB}, {∠ABC}, {A}", Vec2::ZERO, None).unwrap();
        let before = c.live_texts()[&old].clone();
        assert_eq!(before.shown, "3, 90°, (0, 3)");
        for (name, x) in [("A", 1.0), ("B", 2.0), ("E", 7.0)] {
            let id = c
                .add_solid_point(crate::space::Vec3::new(x, 0.0, 0.0))
                .unwrap();
            c.set_solid_label(id, Some(name.into())).unwrap();
        }
        assert_eq!(c.live_texts()[&old], before);
        let kept = c.to_json().unwrap();
        assert!(!kept.contains("\"space\": true"));
        // Written now: both are told, and nothing is guessed.
        let new = read(&c, "{AB}");
        assert_eq!(new.shown, "?");
        let reason = new.problem.unwrap();
        assert!(
            reason.starts_with("AB means something in the plane and in space"),
            "{reason}"
        );
        assert!(read(&c, "{A}")
            .problem
            .unwrap()
            .starts_with("A means something"));
        assert_eq!(says(&c, "{AE}, {BC}, {x(E)}, {x(C)}"), "6, 4, 7, 4");
        assert_eq!(
            read(&c, "{z(C)}").problem.as_deref(),
            Some("C is in the plane, and only space has a z")
        );
        // Written again, the old text is a new one.
        c.set_text(old, "{AB}").unwrap();
        assert_eq!(c.live_texts()[&old].shown, "?");
        assert!(c.to_json().unwrap().contains("\"space\": true"));
    }

    #[test]
    fn a_text_measures_hyperbolic_space() {
        use crate::solid::{SolidKind, SolidQuantity};
        let mut c = Construction::new_hyperbolic();
        let mut ids = Vec::new();
        for (name, x, y, z) in [
            ("A", 0.0, 0.0, 0.0),
            ("B", 0.5, 0.0, 0.0),
            ("C", 0.0, 0.0, 0.5),
        ] {
            let id = c.add_solid_point(crate::space::Vec3::new(x, y, z)).unwrap();
            c.set_solid_label(id, Some(name.into())).unwrap();
            ids.push(id);
        }
        // The distance from the middle of the ball is 2 artanh r.
        assert_eq!(says(&c, "{AB:6} {∠BAC}"), "1.098612 90°");
        let triangle = c.add_solid(SolidKind::Polygon { vertices: ids }).unwrap();
        c.set_solid_label(triangle, Some("T".into())).unwrap();
        c.add_solid(SolidKind::Measure {
            quantity: SolidQuantity::Area,
            targets: vec![triangle],
        })
        .unwrap();
        assert_eq!(says(&c, "{area(ABC) - area(T)}"), "0");
    }
}
