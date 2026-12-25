//! Values of the objects of space in a text: `{AB}`, `{angle(d, P)}`, `{volume(T)}`.
//!
//! A value is read in the plane or in space, never across the two. In a text written while the figure had objects in
//! space, a name that means something in both is not guessed at; an older text keeps to the plane.

use super::{written_number, Ask, Reader, Reading, Split};
use crate::solid::{Solid, SolidId, SolidKind, SolidQuantity, Solved};
use std::collections::{BTreeSet, HashMap};

/// What a reader knows of space.
#[derive(Default)]
pub(super) struct Space {
    names: HashMap<String, Vec<SolidId>>,
    points: BTreeSet<SolidId>,
    /// Everything worked out, once something of it is asked for.
    solved: Option<Solved>,
    /// Whether the text was written when there was something in space.
    pub strict: bool,
    /// Whether something was read in space.
    pub used: bool,
    pub references: Vec<(usize, usize, SolidId)>,
}

impl Space {
    pub fn of(solids: &[Solid]) -> Self {
        let mut space = Self::default();
        for solid in solids {
            if solid.kind.is_point() {
                space.points.insert(solid.id);
            }
            if let Some(name) = solid.written_name() {
                space.names.entry(name).or_default().push(solid.id);
            }
        }
        space
    }

    fn named(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    fn is_point(&self, name: &str) -> bool {
        let ids = self.names.get(name);
        ids.is_some_and(|ids| ids.iter().all(|id| self.points.contains(id)))
    }

    fn splits(&self, word: &str, wanted: impl Fn(usize) -> bool) -> bool {
        !matches!(
            super::split(word, |name| self.is_point(name), wanted),
            Err(Split::Nothing)
        )
    }
}

/// How many points one word may stand for as the argument of `word`.
pub(super) fn corners(word: &str) -> fn(usize) -> bool {
    match word {
        "angle" => |n| n == 3,
        "distance" | "length" => |n| n == 2,
        _ => |n| n > 2,
    }
}

impl Reader<'_> {
    /// Whether `name` is read in space, given what it means in the plane and there.
    fn in_space(&self, name: &str, plane: bool, space: bool) -> Result<bool, String> {
        if plane && space && self.space.strict {
            return Err(format!(
                "{name} means something in the plane and in space: give one of the objects another name"
            ));
        }
        Ok(space && !plane)
    }

    fn splits(&self, word: &str, wanted: impl Fn(usize) -> bool) -> bool {
        !matches!(
            super::split(word, |name| self.is_point(name), wanted),
            Err(Split::Nothing)
        )
    }

    /// `∠word`, if it is an angle of space.
    pub(super) fn space_angle(&mut self, word: &str, at: usize) -> Result<Option<String>, String> {
        let three = |n| n == 3;
        let there = self.space.splits(word, three);
        if !self.in_space(word, there && self.splits(word, three), there)? {
            return Ok(None);
        }
        let points = self.space_points(word, at, three)?;
        self.space_measure("angle", points, word).map(Some)
    }

    /// `word` by itself, if it names something of space.
    pub(super) fn space_word(&mut self, word: &str, at: usize) -> Result<Option<String>, String> {
        let two = |n| n == 2;
        let named = self.space.named(word);
        if !named && !self.space.splits(word, two) {
            return Ok(None);
        }
        let plane = self.names.contains_key(word)
            || self.figure.parameters.iter().any(|p| p.name == word)
            || word == "x"
            || (crate::expr::is_reserved(word) && !self.space.strict)
            || self.splits(word, two);
        if !self.in_space(word, plane, true)? {
            return Ok(None);
        }
        if !named {
            let ends = self.space_points(word, at, two)?;
            return self.space_measure("distance", ends, word).map(Some);
        }
        let id = self.space_exact(word, at)?;
        let kind = &self.solid(id).kind;
        match kind {
            SolidKind::Segment { .. } => self.space_measure("length", vec![id], word),
            SolidKind::Measure { quantity, targets } => {
                let (quantity, targets) = (*quantity, targets.clone());
                Ok(self.space_value(quantity, &targets))
            }
            kind if kind.is_point() => Err(format!(
                "{word} is a point: write x({word}), y({word}), z({word}) or a distance"
            )),
            _ => {
                let has = [
                    ("area", SolidQuantity::Area),
                    ("volume", SolidQuantity::Volume),
                    ("radius", SolidQuantity::Radius),
                    ("length", SolidQuantity::Length),
                ];
                let solved = self.solved();
                let has: Vec<String> = has
                    .iter()
                    .filter(|(_, quantity)| solved.measure(*quantity, &[id]).is_some())
                    .map(|(name, _)| format!("{name}({word})"))
                    .collect();
                Err(if has.is_empty() {
                    format!("{word} has no value")
                } else {
                    format!("write {}", has.join(" or "))
                })
            }
        }
        .map(Some)
    }

    /// `{word}`, if it is a point of space: where that is.
    pub(super) fn space_place(
        &mut self,
        word: &str,
        at: usize,
        decimals: Option<usize>,
    ) -> Result<Option<Reading>, String> {
        let plane =
            self.names.contains_key(word) || self.figure.parameters.iter().any(|p| p.name == word);
        if !self.space.is_point(word) || !self.in_space(word, plane, true)? {
            return Ok(None);
        }
        let id = self.space_exact(word, at)?;
        let place = self.solved().point(id);
        Ok(Some(Reading::Spot(place.map(|p| {
            let parts = [p.x, p.y, p.z].map(|v| written_number(v, decimals));
            format!("({})", parts.join(", "))
        }))))
    }

    /// `word(arguments)`, if it measures something of space.
    pub(super) fn space_call(
        &mut self,
        word: &str,
        arguments: &[(String, usize)],
    ) -> Result<Option<String>, String> {
        let only_here = matches!(word, "z" | "volume") && !self.names.contains_key(word);
        let measures = matches!(
            word,
            "x" | "y" | "angle" | "distance" | "length" | "perimeter" | "area" | "radius"
        );
        let there = |name: &str| self.space.named(name) && !self.names.contains_key(name);
        if matches!(word, "slope" | "dot") && arguments.iter().all(|(name, _)| there(name)) {
            return Err(format!("there is no {word} in space"));
        }
        if self.equation.is_some() || !(measures || only_here) {
            return Ok(None);
        }
        let wanted = corners(word);
        let single = |name: &str, splits: bool| arguments.len() == 1 && !name.is_empty() && splits;
        let all_named = |known: &dyn Fn(&str) -> bool| arguments.iter().all(|(n, _)| known(n));
        let first = arguments[0].0.as_str();
        let named = all_named(&|name| self.space.named(name));
        let space = named || single(first, self.space.splits(first, wanted));
        let plane = all_named(&|name| self.names.contains_key(name))
            || single(first, self.splits(first, wanted));
        let list: Vec<&str> = arguments.iter().map(|(name, _)| name.as_str()).collect();
        let list = list.join(", ");
        if only_here && !space {
            let known = |name: &str| self.space.named(name) || self.names.contains_key(name);
            return Err(match arguments.iter().find(|(name, _)| !known(name)) {
                Some((name, _)) => format!("there is nothing called {name}"),
                None => format!("{list} is in the plane, and only space has a {word}"),
            });
        }
        if !self.in_space(&list, plane && !only_here, space)? {
            return Ok(None);
        }
        let targets = if named {
            arguments
                .iter()
                .map(|(name, at)| self.space_exact(name, *at))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            self.space_points(first, arguments[0].1, wanted)?
        };
        self.space_measure(word, targets, &list).map(Some)
    }

    fn solid(&self, id: SolidId) -> &Solid {
        let solid = self.figure.solids.iter().find(|s| s.id == id);
        solid.expect("a named object exists")
    }

    fn solved(&mut self) -> &mut Solved {
        self.space
            .solved
            .get_or_insert_with(|| self.figure.solved_solids())
    }

    /// The object of space called `word`, which stands at `at`.
    fn space_exact(&mut self, word: &str, at: usize) -> Result<SolidId, String> {
        self.space.used = true;
        match self.space.names.get(word).map_or(&[][..], Vec::as_slice) {
            [id] => {
                let to = at + word.chars().count();
                self.space.references.push((at, to, *id));
                Ok(*id)
            }
            [] => Err(format!("there is nothing called {word}")),
            _ => Err(format!("more than one object is called {word}")),
        }
    }

    fn space_points(
        &mut self,
        word: &str,
        at: usize,
        wanted: impl Fn(usize) -> bool,
    ) -> Result<Vec<SolidId>, String> {
        self.space.used = true;
        let parts = super::split(word, |name| self.space.is_point(name), wanted)
            .map_err(|error| error.said(word))?;
        parts
            .into_iter()
            .map(|(from, name)| self.space_exact(&name, at + from))
            .collect()
    }

    /// Keeps a number that is known already, and gives the name it will have in the formula.
    fn known_number(&mut self, value: Option<f64>, angle: bool) -> String {
        self.ask(Ask::Known(value.unwrap_or(f64::NAN), angle))
    }

    fn space_value(&mut self, quantity: SolidQuantity, targets: &[SolidId]) -> String {
        let measured = self.solved().measure(quantity, targets);
        self.known_number(measured, quantity == SolidQuantity::Angle)
    }

    /// `word` of the objects `targets`, which the text calls `names`.
    fn space_measure(
        &mut self,
        word: &str,
        targets: Vec<SolidId>,
        names: &str,
    ) -> Result<String, String> {
        let points = targets.iter().all(|id| self.space.points.contains(id));
        let different = targets.iter().collect::<BTreeSet<_>>().len();
        if matches!(word, "x" | "y" | "z") {
            let ([id], true) = (targets.as_slice(), points) else {
                return Err(format!("write {word}(A) for a point A"));
            };
            let place = self.solved().point(*id).map(|p| match word {
                "x" => p.x,
                "y" => p.y,
                _ => p.z,
            });
            return Ok(self.known_number(place, false));
        }
        let quantity = match word {
            "distance" => SolidQuantity::Distance,
            "length" if points && targets.len() == 2 => SolidQuantity::Distance,
            "length" => SolidQuantity::Length,
            "angle" => SolidQuantity::Angle,
            "area" => SolidQuantity::Area,
            "perimeter" => SolidQuantity::Perimeter,
            "radius" => SolidQuantity::Radius,
            _ => SolidQuantity::Volume,
        };
        let mut targets = targets;
        match quantity {
            // The size of an angle that is drawn.
            SolidQuantity::Angle if targets.len() == 1 => {
                if let SolidKind::Measure {
                    quantity: SolidQuantity::Angle,
                    targets,
                } = &self.solid(targets[0]).kind
                {
                    let of = targets.clone();
                    return Ok(self.space_value(SolidQuantity::Angle, &of));
                }
            }
            SolidQuantity::Angle if points && targets.len() == 3 && different < 3 => {
                return Err("an angle needs three different points".into());
            }
            SolidQuantity::Area | SolidQuantity::Perimeter if points && targets.len() > 2 => {
                if different < targets.len() {
                    return Err("a polygon needs different points".into());
                }
                targets = vec![self.solved().polygon(targets)];
            }
            _ => {}
        }
        let solved = self.solved();
        let measured = solved.measure(quantity, &targets);
        let there = targets.iter().all(|id| solved.defined(*id));
        if measured.is_none() && there && !(points && targets.len() == 3) {
            return Err(match quantity {
                SolidQuantity::Distance if solved.is_flat() => {
                    "a distance is between two points, lines or planes".into()
                }
                SolidQuantity::Angle if solved.is_flat() => {
                    "an angle is that of three points, or between two lines or planes".into()
                }
                SolidQuantity::Distance => "here a distance is between two points".into(),
                SolidQuantity::Angle => "here an angle is that of three points".into(),
                _ => format!("{names} has no {word}"),
            });
        }
        Ok(self.known_number(measured, quantity == SolidQuantity::Angle))
    }
}
