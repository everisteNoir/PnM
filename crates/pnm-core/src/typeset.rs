//! Texts with formulas as the page has typeset them, for the exports that draw: words with their places, and the outlines
//! of the letters, lines and roots of the formulas.

use serde::Deserialize;

use crate::export::{Scene, SceneText};
use crate::{ObjectId, Vec2};

/// A text of the figure, typeset. Lengths are in sizes of its letters, from its lower left corner, y downwards.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typeset {
    pub id: ObjectId,
    pub words: Vec<Words>,
    pub shapes: Vec<Shape>,
}

/// Plain words that begin at `x` on the base line `y`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub text: String,
    pub x: f64,
    pub y: f64,
    /// Set for letters of a formula that its font does not have: how large they are.
    #[serde(default)]
    pub serif: Option<f64>,
}

/// A filled outline: SVG path data, moved by the matrix `[a, b, c, d, e, f]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub d: String,
    pub matrix: [f64; 6],
    /// Only what is within `[x, y, width, height]` shows.
    #[serde(default)]
    pub clip: Option<[f64; 4]>,
    /// `#rrggbb`, where the formula says one.
    #[serde(default)]
    pub color: Option<String>,
}

/// A piece of an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stroke {
    Move([f64; 2]),
    Line([f64; 2]),
    Curve([[f64; 2]; 3]),
    Close,
}

impl Stroke {
    pub fn map(self, f: impl Fn([f64; 2]) -> [f64; 2]) -> Self {
        match self {
            Self::Move(p) => Self::Move(f(p)),
            Self::Line(p) => Self::Line(f(p)),
            Self::Curve(p) => Self::Curve(p.map(f)),
            Self::Close => Self::Close,
        }
    }

    /// The curve with one control point from `from` to `to`.
    pub(crate) fn bend(from: [f64; 2], by: [f64; 2], to: [f64; 2]) -> Self {
        let near = |p: [f64; 2]| [0, 1].map(|i| p[i] + (by[i] - p[i]) * 2.0 / 3.0);
        Self::Curve([near(from), near(to), to])
    }
}

/// A shape of a scene, `corner` being where the text it belongs to stands.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneShape {
    pub corner: Vec2,
    pub outline: Vec<Stroke>,
    pub clip: Option<[f64; 4]>,
    pub color: Option<String>,
}

/// How far above the base line the middle of a line of words is, in sizes of its letters.
const MIDDLE: f64 = 0.35;

impl Scene {
    /// Puts what the page has typeset in the place of the plain words of those texts. `size` is that of their letters, in
    /// units of the world.
    pub(crate) fn typeset(&mut self, texts: &[Typeset], size: f64) {
        for text in texts {
            let of = |t: &SceneText| t.of.filter(|(id, _)| *id == text.id);
            let Some((id, corner)) = self.texts.iter().find_map(of) else {
                continue;
            };
            self.texts.retain(|t| of(t).is_none());
            for words in &text.words {
                self.texts.push(SceneText {
                    of: Some((id, corner)),
                    name: false,
                    position: corner
                        + Vec2::new(words.x, MIDDLE * words.serif.unwrap_or(1.0) - words.y) * size,
                    rotation: 0.0,
                    text: words.text.clone(),
                    tex: None,
                    from_left: true,
                    serif: words.serif.is_some(),
                    scale: words.serif.unwrap_or(1.0),
                });
            }
            for shape in &text.shapes {
                let Some(outline) = outline(&shape.d) else {
                    continue;
                };
                let [a, b, c, d, e, f] = shape.matrix;
                let moved = |[x, y]: [f64; 2]| [a * x + c * y + e, b * x + d * y + f];
                self.shapes.push(SceneShape {
                    corner,
                    outline: outline.into_iter().map(|s| s.map(moved)).collect(),
                    clip: shape.clip,
                    color: shape.color.clone().filter(|c| crate::style::is_color(c)),
                });
            }
        }
    }
}

/// SVG path data without arcs, all of it from the origin. `None` if it cannot be read.
pub(crate) fn outline(d: &str) -> Option<Vec<Stroke>> {
    let mut out = Vec::new();
    let mut rest = d.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    let (mut at, mut start) = ([0.0; 2], [0.0; 2]);
    // The last control point, which `S` and `T` go on from.
    let (mut control, mut last) = ([0.0; 2], ' ');
    let mut command = ' ';
    while let Some(c) = rest.chars().next() {
        let repeated = !c.is_ascii_alphabetic();
        if !repeated {
            command = c;
            rest = &rest[1..];
        } else if matches!(command, ' ' | 'Z' | 'z') {
            return None;
        } else if command.eq_ignore_ascii_case(&'m') {
            // Further pairs after a move are lines.
            command = if command == 'm' { 'l' } else { 'L' };
        }
        let kind = command.to_ascii_uppercase();
        let count = match kind {
            'Z' => 0,
            'H' | 'V' => 1,
            'M' | 'L' | 'T' => 2,
            'S' | 'Q' => 4,
            'C' => 6,
            _ => return None,
        };
        let mut n = [0.0; 6];
        for value in n.iter_mut().take(count) {
            (*value, rest) = number(rest)?;
        }
        let base = if command.is_ascii_lowercase() {
            at
        } else {
            [0.0; 2]
        };
        let p = |i: usize| [base[0] + n[i], base[1] + n[i + 1]];
        let mirrored = |of: &str| {
            if of.contains(last) {
                [2.0 * at[0] - control[0], 2.0 * at[1] - control[1]]
            } else {
                at
            }
        };
        let to = match kind {
            'Z' => start,
            'H' => [base[0] + n[0], at[1]],
            'V' => [at[0], base[1] + n[0]],
            'M' | 'L' | 'T' => p(0),
            'S' | 'Q' => p(2),
            _ => p(4),
        };
        out.push(match kind {
            'Z' => Stroke::Close,
            'M' => {
                start = to;
                Stroke::Move(to)
            }
            'C' => {
                control = p(2);
                Stroke::Curve([p(0), control, to])
            }
            'S' => {
                let first = mirrored("CS");
                control = p(0);
                Stroke::Curve([first, control, to])
            }
            'Q' | 'T' => {
                control = if kind == 'Q' { p(0) } else { mirrored("QT") };
                Stroke::bend(at, control, to)
            }
            _ => Stroke::Line(to),
        });
        (at, last) = (to, kind);
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }
    Some(out)
}

/// The number `text` begins with, and what follows it. `1-2` and `.5.5` are two numbers each.
fn number(text: &str) -> Option<(f64, &str)> {
    let text = text.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    let (mut dot, mut end) = (false, text.len());
    let mut before = ' ';
    for (i, c) in text.char_indices() {
        let more = match c {
            '0'..='9' => true,
            '-' | '+' => i == 0 || matches!(before, 'e' | 'E'),
            '.' => !std::mem::replace(&mut dot, true),
            'e' | 'E' => before.is_ascii_digit() || before == '.',
            _ => false,
        };
        if !more {
            end = i;
            break;
        }
        before = c;
    }
    let value: f64 = text[..end].parse().ok()?;
    value.is_finite().then_some((value, &text[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_data_is_read_from_the_origin() {
        let read = |d: &str| outline(d).unwrap();
        assert_eq!(
            read("M1 2h3v-4H0z"),
            [
                Stroke::Move([1.0, 2.0]),
                Stroke::Line([4.0, 2.0]),
                Stroke::Line([4.0, -2.0]),
                Stroke::Line([0.0, -2.0]),
                Stroke::Close
            ]
        );
        // Numbers run together, commands are repeated, and `s` goes on smoothly.
        let curve = read("m1-1c.5.5 1 1 2 1s1,0,2-1");
        assert_eq!(
            curve[1],
            Stroke::Curve([[1.5, -0.5], [2.0, 0.0], [3.0, 0.0]])
        );
        assert_eq!(
            curve[2],
            Stroke::Curve([[4.0, 0.0], [4.0, 0.0], [5.0, -1.0]])
        );
        assert_eq!(read("M0 0 1 1 2 0").len(), 3);
        assert_eq!(
            read("M0 0Q3 3 6 0")[1],
            Stroke::Curve([[2.0, 2.0], [4.0, 2.0], [6.0, 0.0]])
        );
        for wrong in ["1 2", "M1", "M0 0A1 1 0 0 0 2 2", "M0 0z3", "Mé"] {
            assert!(outline(wrong).is_none(), "{wrong}");
        }
    }
}
