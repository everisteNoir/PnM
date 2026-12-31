//! A cell of a crease pattern repeated over the paper.
//!
//! The cell is a parallelogram: one of its corners and the two beside that are points of the figure. What is folded inside it
//! is carried along its two sides, as many steps as are asked for or as the paper takes. The copies are no objects of their own.
//! They follow the cell, and where a line of the figure is folded already nothing is laid over it.

use crate::origami::Sheet;
use crate::pattern::{Bend, MAX_FOLDED};
use crate::{
    cross, dot, Construction, GeometryError, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE,
};

/// How many columns or rows can be asked for.
pub const MAX_STEPS: u16 = 64;

/// A crease that is folded, from one end to the other.
pub(crate) type Crease = (Vec2, Vec2, Bend);

/// The parallelogram with the corner `at` and the sides `along` and `up`.
#[derive(Debug, Clone, Copy)]
struct Cell {
    at: Vec2,
    along: Vec2,
    up: Vec2,
}

impl Cell {
    /// How many steps along each side it is to a place, from the corner.
    fn steps(&self, p: Vec2) -> [f64; 2] {
        let (v, whole) = (p - self.at, cross(self.along, self.up));
        [cross(v, self.up) / whole, cross(self.along, v) / whole]
    }

    /// What of a crease belongs to the cell, and whether that lies along one of its sides, where the next cell may have it too:
    /// all of a crease that is not longer than the cell and has its middle there, and of another one the part inside.
    fn part(&self, (a, b, way): Crease, slack: f64) -> Option<(Crease, bool)> {
        let (from, to) = (self.steps(a), self.steps(b));
        // As far as `slack` beside a side is still on it.
        let area = cross(self.along, self.up).abs();
        let near = [
            slack * self.up.length() / area,
            slack * self.along.length() / area,
        ];
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        if (0..2).any(|i| (to[i] - from[i]).abs() > 1.0 + near[i]) {
            for i in 0..2 {
                let step = to[i] - from[i];
                if step.abs() > near[i] {
                    let ends = [-from[i] / step, (1.0 - from[i]) / step];
                    low = low.max(ends[0].min(ends[1]));
                    high = high.min(ends[0].max(ends[1]));
                }
            }
        }
        let at = |t: f64| a + (b - a) * t;
        let middle = self.steps(at((low + high) / 2.0));
        let inside = (0..2).all(|i| (-near[i]..=1.0 + near[i]).contains(&middle[i]));
        let side = (0..2).any(|i| middle[i] <= near[i] || middle[i] >= 1.0 - near[i]);
        (inside && (high - low) * a.distance(b) > slack).then(|| ((at(low), at(high), way), side))
    }
}

/// The parts of a stroke that lie on none of `others`.
pub(crate) fn uncovered(
    [a, b]: [Vec2; 2],
    others: impl Iterator<Item = [Vec2; 2]>,
    slack: f64,
) -> Vec<[Vec2; 2]> {
    let long = a.distance(b);
    let along = (b - a) * (1.0 / long);
    let mut left: Vec<(f64, f64)> = vec![(0.0, long)];
    for ends in others {
        if ends.iter().any(|p| cross(along, *p - a).abs() > slack) {
            continue;
        }
        let ends = ends.map(|p| dot(along, p - a));
        let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        left = (left.into_iter())
            .flat_map(|(from, to)| [(from, to.min(low)), (from.max(high), to)])
            .filter(|(from, to)| to - from > slack)
            .collect();
    }
    left.into_iter()
        .map(|(from, to)| [a + along * from, a + along * to])
        .collect()
}

/// The parts of a crease that lie on none of `others`.
fn new_in((a, b, way): Crease, others: &[Crease], slack: f64) -> Vec<Crease> {
    let ends = others.iter().map(|(a, b, _)| [*a, *b]);
    let parts = uncovered([a, b], ends, slack).into_iter();
    parts.map(|[a, b]| (a, b, way)).collect()
}

impl Construction {
    /// The cell of an object that repeats one; `None` when its corners are on a line, or one of them is nowhere.
    fn cell(&self, corners: &[ObjectId; 3]) -> Option<Cell> {
        let [at, p, q] = corners.map(|id| self.point_position(id));
        let at = at?;
        let (along, up) = (p? - at, q? - at);
        let wide = cross(along, up).abs();
        (wide > PARAMETER_TOLERANCE * along.length() * up.length()).then_some(Cell {
            at,
            along,
            up,
        })
    }

    /// The creases that repeated cells add to `own`, those that are folded on lines of the figure, by the object that
    /// repeats them.
    pub(crate) fn repeated(&self, sheet: &Sheet, own: &[Crease]) -> Vec<(ObjectId, Vec<Crease>)> {
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let mut known = own.to_vec();
        let mut out = Vec::new();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let ObjectKind::Repeat {
                corners,
                columns,
                rows,
            } = &object.kind
            else {
                continue;
            };
            let copies = self.copies(sheet, own, corners, [*columns, *rows]);
            let new: Vec<Crease> = (copies.unwrap_or_default().into_iter())
                .flat_map(|crease| new_in(crease, &known, slack))
                .collect();
            known.extend(&new);
            out.push((object.id, new));
        }
        out
    }

    /// Everything in the cell, carried to every other one; `None` when there are too many.
    fn copies(
        &self,
        sheet: &Sheet,
        own: &[Crease],
        corners: &[ObjectId; 3],
        asked: [u16; 2],
    ) -> Option<Vec<Crease>> {
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let cell = self.cell(corners)?;
        let inside: Vec<(Crease, bool)> =
            (own.iter().filter_map(|c| cell.part(*c, slack))).collect();
        let steps: Vec<[f64; 2]> = sheet.outline.iter().map(|p| cell.steps(*p)).collect();
        let reach = |i: usize| {
            if asked[i] > 0 {
                return 0..i64::from(asked[i]);
            }
            let (low, high) = (steps.iter().map(|s| s[i]))
                .fold((f64::INFINITY, f64::NEG_INFINITY), |m, s| {
                    (m.0.min(s), m.1.max(s))
                });
            // Creases may stick out of their cell.
            low.floor() as i64 - 1..high.ceil() as i64 + 1
        };
        let (columns, rows) = (reach(0), reach(1));
        let many = |of: &std::ops::Range<i64>| (of.end - of.start) as f64;
        // Cells at the border lie beside the paper with a part of what is in them.
        if many(&columns) * many(&rows) * inside.len() as f64 > 4.0 * MAX_FOLDED as f64 {
            return None;
        }
        let (mut out, mut sides) = (Vec::new(), Vec::new());
        for i in columns {
            for j in rows.clone() {
                let by = cell.along * i as f64 + cell.up * j as f64;
                for ((a, b, way), side) in &inside {
                    let (a, b) = (*a + by, *b + by);
                    if let Some((low, high)) = sheet.chord(a, b - a) {
                        let (low, high) = (low.max(0.0), high.min(1.0));
                        if (high - low) * a.distance(b) <= slack {
                            continue;
                        }
                        let crease = (a + (b - a) * low, a + (b - a) * high, *way);
                        if *side {
                            let new = new_in(crease, &sides, slack);
                            sides.extend(new);
                        } else {
                            out.push(crease);
                        }
                    }
                }
            }
        }
        out.append(&mut sides);
        Some(out)
    }

    /// The corners of the cell that an object repeats, in order round it.
    pub fn repeated_cell(&self, id: ObjectId) -> Option<[Vec2; 4]> {
        let ObjectKind::Repeat { corners, .. } = &self.get(id)?.kind else {
            return None;
        };
        let Cell { at, along, up } = self.cell(corners)?;
        Some([at, at + along, at + along + up, at + up])
    }

    pub(crate) fn check_repeat(&self, columns: u16, rows: u16) -> Result<(), GeometryError> {
        if !self.is_origami() || columns.max(rows) > MAX_STEPS {
            return Err(GeometryError::InvalidProject(
                "a cell of creases is repeated only on paper, and in a limited number of steps"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Repeats what is folded in the parallelogram with these corners, the first one beside the two others, over the paper.
    pub fn add_repeat(&mut self, corners: [ObjectId; 3]) -> Result<ObjectId, GeometryError> {
        let refuse = |why: &str| Err(GeometryError::Refused(why.into()));
        let Some(sheet) = self.paper_sheet() else {
            return refuse("there is no paper to fold here");
        };
        if self.cell(&corners).is_none() {
            return refuse("these three points are on a line: they are no corners of a cell");
        }
        let own = self.marked_creases();
        match self.copies(&sheet, &own, &corners, [0, 0]) {
            Some(copies) if copies.is_empty() => {
                refuse("nothing is folded in this cell yet: mark its creases first")
            }
            None => refuse("this cell is too small to be repeated over all of the paper"),
            Some(_) => self.push_object(ObjectKind::Repeat {
                corners,
                columns: 0,
                rows: 0,
            }),
        }
    }

    /// Says how many columns and rows of the cell there are, 0 for as many as the paper takes.
    pub fn set_repeat(
        &mut self,
        id: ObjectId,
        columns: u16,
        rows: u16,
    ) -> Result<(), GeometryError> {
        self.check_repeat(columns, rows)?;
        let object = self.objects.iter_mut().find(|o| o.id == id);
        match object.map(|o| &mut o.kind) {
            Some(ObjectKind::Repeat {
                columns: c,
                rows: r,
                ..
            }) => {
                (*c, *r) = (columns, rows);
                Ok(())
            }
            _ => Err(GeometryError::UnknownObject(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::FoldWay::{self, Mountain, Valley};

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn segment(c: &mut Construction, p: Vec2, q: Vec2, way: FoldWay) -> ObjectId {
        let (p, q) = (c.add_point(p).unwrap(), c.add_point(q).unwrap());
        let id = c.add_segment(p, q).unwrap();
        c.fold_line(id, Some(way)).unwrap();
        id
    }

    /// One cell of Miura's pattern, 2 wide and 2 high: a zigzag of a mountain and a valley across it, and two that go up.
    fn miura() -> (Construction, ObjectId) {
        let mut c = Construction::new_origami();
        let (p, q) = (at(-4.0, -4.0), at(-3.0, -3.5));
        let up = at(0.0, 1.0);
        for (from, to, way) in [
            (p, q, Mountain),
            (q, at(-2.0, -4.0), Mountain),
            (p + up, q + up, Valley),
            (q + up, at(-2.0, -3.0), Valley),
            (p, p + up, Valley),
            (p + up, p + up * 2.0, Mountain),
            (q, q + up, Mountain),
            (q + up, q + up * 2.0, Valley),
        ] {
            segment(&mut c, from, to, way);
        }
        let corners = [p, at(-2.0, -4.0), at(-4.0, -2.0)].map(|p| c.add_point(p).unwrap());
        let id = c.add_repeat(corners).unwrap();
        (c, id)
    }

    #[test]
    fn a_cell_of_miuras_pattern_fills_the_sheet_and_folds_flat() {
        let (mut c, id) = miura();
        let pattern = c.pattern().unwrap();
        assert!(pattern.loose.is_empty(), "{:?}", pattern.loose);
        assert!(pattern.stiff().is_empty());
        // Eight strips up and in each of them nine parts, the zigzags coming in half a step higher at every other place.
        assert_eq!(pattern.faces.len(), 8 * 9);
        let laid = c.folded_all(&mut None, 1.0, false).unwrap();
        assert!(laid.rings.iter().flatten().all(|p| p.z.abs() < 1e-6));
        // Two columns and one row leave the rest of the sheet as it is.
        c.set_repeat(id, 2, 1).unwrap();
        let creases = c.marked_creases();
        let sheet = c.paper_sheet().unwrap();
        let copies = c.repeated(&sheet, &creases)[0].1.clone();
        assert!(copies
            .iter()
            .all(|(a, b, _)| a.x.max(b.x) <= 0.0 && a.y.max(b.y) <= -1.5));
        let long: f64 = copies.iter().map(|(a, b, _)| a.distance(*b)).sum();
        // One cell more: four parts of a zigzag and four that go up.
        let zig = at(1.0, 0.5).length();
        assert!((long - (4.0 * zig + 4.0)).abs() < 1e-9, "{long} {zig}");
        assert!(c.set_repeat(id, 65, 0).is_err());
    }

    #[test]
    fn the_copies_follow_the_cell_and_go_with_it() {
        let mut c = Construction::new_origami();
        let line = segment(&mut c, at(-4.0, 0.0), at(4.0, 0.0), Valley);
        let corners = [at(0.0, -1.0), at(1.0, -1.0), at(0.0, 1.0)].map(|p| c.add_point(p).unwrap());
        assert!(c.add_repeat([corners[0], corners[1], corners[1]]).is_err());
        let id = c.add_repeat(corners).unwrap();
        // At heights -4 to 4 in steps of two, those on the border folding nothing.
        assert_eq!(c.pattern().unwrap().faces.len(), 4);
        // The cell is as high as half the sheet.
        c.move_point(corners[2], at(0.0, 3.0)).unwrap();
        assert_eq!(c.pattern().unwrap().faces.len(), 2);
        c.fold_line(line, Some(Mountain)).unwrap();
        c.move_point(corners[2], at(0.0, 1.0)).unwrap();
        let ways: Vec<FoldWay> = (c.pattern().unwrap().edges.iter())
            .filter_map(|e| e.way)
            .collect();
        assert!(ways.len() >= 3 && ways.iter().all(|way| *way == Mountain));
        assert_eq!(c.pattern().unwrap().faces.len(), 4);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        c.remove_object(corners[0]).unwrap();
        assert!(c.get(id).is_none());
        assert_eq!(c.pattern().unwrap().faces.len(), 2);
    }

    #[test]
    fn a_cell_with_nothing_in_it_or_too_small_is_refused() {
        let mut c = Construction::new_origami();
        let corners = [at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0)].map(|p| c.add_point(p).unwrap());
        assert!(c.add_repeat(corners).is_err());
        segment(&mut c, at(0.0, 0.0), at(0.01, 0.01), Valley);
        let small = [at(0.0, 0.0), at(0.02, 0.0), at(0.0, 0.02)].map(|p| c.add_point(p).unwrap());
        assert!(c.add_repeat(small).is_err());
    }

    #[test]
    fn a_crease_along_a_side_of_the_cell_is_not_laid_twice() {
        let mut c = Construction::new_origami();
        // Both sides of the cell are marked, the far one by hand.
        segment(&mut c, at(0.0, 0.0), at(0.0, 2.0), Valley);
        segment(&mut c, at(2.0, 0.0), at(2.0, 2.0), Valley);
        let corners = [at(0.0, 0.0), at(2.0, 0.0), at(0.0, 2.0)].map(|p| c.add_point(p).unwrap());
        c.add_repeat(corners).unwrap();
        let (sheet, own) = (c.paper_sheet().unwrap(), c.marked_creases());
        let copies = &c.repeated(&sheet, &own)[0].1;
        let long: f64 = copies.iter().map(|(a, b, _)| a.distance(*b)).sum();
        // Upright lines at -4, -2, 0, 2 and 4, eight long, but for the two that were there.
        assert!((long - (5.0 * 8.0 - 4.0)).abs() < 1e-9, "{long}");
    }
}
