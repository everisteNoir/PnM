//! A crease that is drawn by hand across the paper as it lies. Each end is caught by what is on the paper near it, so that the
//! crease goes through the very corner, crossing or middle that was meant and stays there when the figure changes.

use crate::origami::{no_longer, Crease, FoldCondition, Sheet};
use crate::stack::Keep;
use crate::{
    cross, curve_of, dot, Construction, Curve, Figure, GeometryError, ObjectId, ObjectKind, Vec2,
    PARAMETER_TOLERANCE,
};
use std::collections::HashMap;

/// How much farther away a crossing and a middle are taken to be than a point, which comes before them.
const CROSSING: f64 = 1.15;
const MIDDLE: f64 = 1.4;

/// A place that the figure tells: a point, or where two lines cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Point(ObjectId),
    Crossing(ObjectId, ObjectId),
}

/// What caught an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catch {
    Place(Place),
    /// Half way between two places of one line.
    Middle(Place, Place),
    /// A line or a circle, anywhere.
    Curve(ObjectId),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caught {
    /// Where it is on the paper as it lies, and on the sheet.
    pub lies: Vec2,
    pub at: Vec2,
    pub what: Catch,
}

/// A line on the sheet, from where to where it goes there.
struct Line {
    id: ObjectId,
    from: Vec2,
    to: Vec2,
}

impl Line {
    /// The place of it nearest to `p`.
    fn nearest(&self, p: Vec2) -> Vec2 {
        let along = self.to - self.from;
        let t = dot(p - self.from, along) / dot(along, along);
        self.from + along * t.clamp(0.0, 1.0)
    }

    fn crossing(&self, other: &Self, slack: f64) -> Option<Vec2> {
        let (u, v) = (self.to - self.from, other.to - other.from);
        let turn = cross(u, v);
        if turn.abs() <= PARAMETER_TOLERANCE * u.length() * v.length() {
            return None;
        }
        let at = self.from + u * (cross(other.from - self.from, v) / turn);
        let on = |line: &Self| line.nearest(at).distance(at) <= slack;
        (on(self) && on(other)).then_some(at)
    }

    /// The places on it that the figure tells, one after another.
    fn places(
        &self,
        points: &[(ObjectId, Vec2)],
        lines: &[Self],
        slack: f64,
    ) -> Vec<(Vec2, Place)> {
        let along = self.to - self.from;
        let own = points
            .iter()
            .filter(|(_, p)| self.nearest(*p).distance(*p) <= slack)
            .map(|(id, p)| (*p, Place::Point(*id)));
        let crossed = lines.iter().filter(|other| other.id != self.id);
        let crossed = crossed.filter_map(|other| {
            Some((
                self.crossing(other, slack)?,
                Place::Crossing(self.id, other.id),
            ))
        });
        // A point that is there already comes before the crossing in its place: the order of equal ones is kept.
        let mut all: Vec<(Vec2, Place)> = own.chain(crossed).collect();
        all.sort_by(|a, b| dot(a.0, along).total_cmp(&dot(b.0, along)));
        let mut out: Vec<(Vec2, Place)> = Vec::new();
        for next in all {
            match out.last_mut() {
                Some(last) if last.0.distance(next.0) <= slack => {
                    if matches!(next.1, Place::Point(_)) {
                        *last = next;
                    }
                }
                _ => out.push(next),
            }
        }
        out
    }
}

impl Construction {
    fn lines_on(
        &self,
        index: &Figure,
        positions: &HashMap<ObjectId, Vec2>,
        sheet: &Sheet,
    ) -> Vec<Line> {
        let shown = self.objects.iter().filter(|o| !o.hidden);
        shown
            .filter_map(|o| match curve_of(index, o.id, positions, false)? {
                Curve::Straight {
                    origin,
                    direction,
                    min,
                    max,
                } => {
                    let (low, high) = sheet.chord(origin, direction)?;
                    let (low, high) = (low.max(min), high.min(max));
                    (low < high).then_some(Line {
                        id: o.id,
                        from: origin + direction * low,
                        to: origin + direction * high,
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// What is on the paper, as the folds `on` have left it, within `reach` of a place there: a point, a crossing or a middle, and
    /// else a line or a circle.
    pub fn caught(&self, on: &[ObjectId], p: Vec2, reach: f64) -> Option<Caught> {
        let sheet = self.paper_sheet()?;
        let (index, positions) = (Figure::of(self), self.positions());
        let paper = index.folded_on(on, &positions)?;
        let slack = paper.stack.slack();
        let lines = self.lines_on(&index, &positions, &sheet);
        let points: Vec<(ObjectId, Vec2)> = (self.objects.iter().filter(|o| !o.hidden))
            .filter_map(|o| Some((o.id, *positions.get(&o.id)?)))
            .collect();
        let mut best: Option<(f64, Caught)> = None;
        // The highest layer first: what lies lower is only taken where it is nearer.
        for layer in paper.stack.layers.iter().rev() {
            let q = layer.motion.back(p);
            let mut offer = |weight: f64, at: Vec2, what: Catch| {
                let (away, lies) = (at.distance(q), layer.motion.go(at));
                let nearer = best.is_none_or(|(least, _)| away * weight < least - slack);
                if away <= reach && nearer && paper.stack.holds(layer, at) {
                    best = Some((away * weight, Caught { lies, at, what }));
                }
            };
            for (id, at) in &points {
                offer(1.0, *at, Catch::Place(Place::Point(*id)));
            }
            let near: Vec<&Line> = (lines.iter())
                .filter(|line| line.nearest(q).distance(q) <= reach)
                .collect();
            for (i, line) in near.iter().enumerate() {
                for other in &near[i + 1..] {
                    if let Some(at) = line.crossing(other, slack) {
                        let what = Place::Crossing(line.id, other.id);
                        offer(CROSSING, at, Catch::Place(what));
                    }
                }
                let places = line.places(&points, &lines, slack);
                let whole = (places.len() > 2).then(|| [places[0], places[places.len() - 1]]);
                let parts = places.windows(2).map(|w| [w[0], w[1]]);
                for [(a, first), (b, second)] in parts.chain(whole) {
                    offer(MIDDLE, (a + b) * 0.5, Catch::Middle(first, second));
                }
            }
        }
        if best.is_some() {
            return best.map(|(_, caught)| caught);
        }
        let circles = self.objects.iter().filter(|o| !o.hidden).filter_map(|o| {
            match curve_of(&index, o.id, &positions, false)? {
                Curve::Circle { center, radius } => Some((o.id, center, radius)),
                _ => None,
            }
        });
        let circles: Vec<_> = circles.collect();
        for layer in paper.stack.layers.iter().rev() {
            let q = layer.motion.back(p);
            let straight = lines.iter().map(|line| (line.id, line.nearest(q)));
            let round = circles.iter().filter_map(|(id, center, radius)| {
                let out = q - *center;
                (out.length() > 0.0).then(|| (*id, *center + out * (radius / out.length())))
            });
            for (id, at) in straight.chain(round) {
                let away = at.distance(q);
                let nearer = best.is_none_or(|(least, _)| away < least - slack);
                if away <= reach && nearer && paper.stack.holds(layer, at) {
                    let (lies, what) = (layer.motion.go(at), Catch::Curve(id));
                    best = Some((away, Caught { lies, at, what }));
                }
            }
        }
        best.map(|(_, caught)| caught)
    }

    /// Whether a point is a corner of the sheet.
    pub fn is_paper_corner(&self, id: ObjectId) -> bool {
        self.get(id)
            .is_some_and(|o| matches!(o.kind, ObjectKind::PaperCorner { .. }))
    }

    /// The crease through two places of the paper as it lies, and from where to where it goes over the paper. Its normal is to
    /// the part that turns: the one with the place `toward`, or else the smaller one.
    pub fn drawn_crease(
        &self,
        on: &[ObjectId],
        a: Vec2,
        b: Vec2,
        toward: Option<Vec2>,
    ) -> Option<(Crease, [Vec2; 2])> {
        let paper = Figure::of(self).folded_on(on, &self.positions())?;
        let crease = paper.stack.turning(Crease::through(a, b)?, toward);
        let (low, high) = paper.stack.chord(&crease)?;
        let (foot, along) = (crease.foot(Vec2::ZERO), crease.along());
        Some((crease, [low, high].map(|t| foot + along * t)))
    }

    /// The point at a place that the figure tells; one that is made only to have something to do with it is `hidden`.
    fn point_at(&mut self, place: Place, hidden: bool) -> Result<ObjectId, GeometryError> {
        match place {
            Place::Point(id) => Ok(id),
            Place::Crossing(a, b) => {
                let id = self.add_intersection(a, b, 0)?;
                if let Some(point) = self.objects.last_mut().filter(|o| o.id == id) {
                    point.hidden = hidden;
                }
                Ok(id)
            }
        }
    }

    /// Folds the paper, as the folds `on` have left it, along the line drawn between two places, each caught within the reach
    /// beside it (see [`Self::caught`]). The rest is as in [`Self::add_folded`], whose creases it returns, and then the
    /// points it made.
    pub fn draw_fold(
        &mut self,
        ends: [(Vec2, f64); 2],
        on: Vec<ObjectId>,
        keep: Option<Keep>,
        toward: Option<Vec2>,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        let refuse = |why: &str| GeometryError::Refused(why.into());
        let caught = ends.map(|(p, reach)| self.caught(&on, p, reach));
        let [a, b] = [0, 1].map(|i| caught[i].map_or(ends[i].0, |c| c.lies));
        let (_, chord) = (self.drawn_crease(&on, a, b, toward))
            .ok_or_else(|| refuse("this line does not go across the paper"))?;
        let mut places = [Vec2::ZERO; 2];
        {
            let paper =
                (Figure::of(self).folded_on(&on, &self.positions())).ok_or_else(no_longer)?;
            let sheet_at = |p: Vec2| paper.stack.at(p).next().map(|l| l.motion.back(p));
            for (place, p) in places.iter_mut().zip([a, b]) {
                // Beside the paper the crease begins at the edge.
                let edge = if chord[0].distance(p) <= chord[1].distance(p) {
                    chord[0]
                } else {
                    chord[1]
                };
                *place = (sheet_at(p).or_else(|| sheet_at(edge)))
                    .ok_or_else(|| refuse("a crease goes through places on the paper"))?;
            }
        }
        let before = self.objects.len();
        let mut ids = [ObjectId(0); 2];
        for ((id, caught), place) in ids.iter_mut().zip(caught).zip(places) {
            *id = match caught.map(|c| (c.what, c.at)) {
                Some((Catch::Place(place), _)) => self.point_at(place, false)?,
                Some((Catch::Middle(from, to), _)) => {
                    let from = self.point_at(from, true)?;
                    let to = self.point_at(to, true)?;
                    self.add_midpoint(from, to)?
                }
                Some((Catch::Curve(curve), at)) => self.add_point_on(curve, at)?,
                None => self.add_point(place)?,
            };
        }
        let conditions: Vec<FoldCondition> = ids
            .iter()
            .map(|point| FoldCondition::Through { point: *point })
            .collect();
        let choice = self.fold_choices_on(&conditions, &on, &[])?;
        let choice = (choice.iter().find(|c| c.cuts))
            .ok_or_else(|| refuse("this crease does not go across the paper"))?;
        let points = before..self.objects.len();
        let mut made = self.add_folded(conditions, choice.index, on, Vec::new(), keep, toward)?;
        let points = self.objects[points].iter().filter(|o| !o.hidden);
        made.extend(points.map(|o| o.id));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::FoldWay;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// Half the side of the square sheet.
    fn half(c: &Construction) -> f64 {
        c.paper_sheet().unwrap().outline[0].x.abs()
    }

    fn what(c: &Construction, on: &[ObjectId], p: Vec2) -> &'static str {
        match c.caught(on, p, 0.3).map(|c| c.what) {
            Some(Catch::Place(Place::Point(id))) if c.is_paper_corner(id) => "corner",
            Some(Catch::Place(Place::Point(_))) => "point",
            Some(Catch::Place(Place::Crossing(..))) => "crossing",
            Some(Catch::Middle(..)) => "middle",
            Some(Catch::Curve(_)) => "edge",
            None => "nothing",
        }
    }

    #[test]
    fn an_end_is_caught_by_what_is_nearest() {
        let mut c = Construction::new_origami();
        let h = half(&c);
        assert_eq!(what(&c, &[], at(h - 0.1, h + 0.1)), "corner");
        assert_eq!(what(&c, &[], at(0.1, h - 0.1)), "middle");
        assert_eq!(what(&c, &[], at(0.4 * h, h - 0.1)), "edge");
        assert_eq!(what(&c, &[], at(0.4 * h, 0.4 * h)), "nothing");
        // Both ends are caught by the middles, so the crease halves the sheet.
        let made = c
            .draw_fold(
                [(at(0.1, h - 0.1), 0.3), (at(-0.1, -h), 0.3)],
                vec![],
                None,
                None,
            )
            .unwrap();
        assert_eq!(made.len(), 3);
        let crease = c.crease(made[0]).unwrap();
        assert!(crease.normal.y.abs() < 1e-12 && crease.offset.abs() < 1e-12);
        assert_eq!(what(&c, &[], at(0.1, h)), "point");
        // The parts of the side have middles of their own, and the creases cross.
        assert_eq!(what(&c, &[], at(0.5 * h + 0.1, h)), "middle");
        c.draw_fold([(at(-h, 0.0), 0.3), (at(h, 0.0), 0.3)], vec![], None, None)
            .unwrap();
        assert_eq!(what(&c, &[], at(0.1, 0.1)), "crossing");
        assert_eq!(what(&c, &[], at(0.0, 0.5 * h)), "middle");
        // Of a crossing that has no point yet the middle is told by a hidden one.
        let before = c.objects.len();
        let ends = [(at(0.0, 0.5 * h), 0.3), (at(h, h), 0.3)];
        c.draw_fold(ends, vec![], None, None).unwrap();
        let hidden = c.objects[before..].iter().filter(|o| o.hidden).count();
        assert_eq!((c.objects.len() - before, hidden), (3, 1));
        c.validate().unwrap();
    }

    #[test]
    fn without_reach_the_ends_are_free_and_beside_the_paper_they_are_at_its_edge() {
        let mut c = Construction::new_origami();
        let h = half(&c);
        let made = c
            .draw_fold(
                [(at(-2.0 * h, 0.3), 0.0), (at(0.2, 0.3), 0.0)],
                vec![],
                None,
                None,
            )
            .unwrap();
        let positions = c.positions();
        assert!(positions[&made[1]].distance(at(-h, 0.3)) < 1e-9);
        assert!(positions[&made[2]].distance(at(0.2, 0.3)) < 1e-9);
        for ends in [
            [(at(0.1, 0.1), 0.0), (at(0.1, 0.1), 0.0)],
            [(at(-h, 2.0 * h), 0.0), (at(h, 2.0 * h), 0.0)],
        ] {
            let before = c.clone();
            assert!(c.clone().draw_fold(ends, vec![], None, None).is_err());
            assert_eq!(c.objects, before.objects);
        }
    }

    #[test]
    fn folded_paper_is_folded_again_through_its_layers() {
        let mut c = Construction::new_origami();
        let h = half(&c);
        let keep = Some(Keep {
            way: FoldWay::Valley,
            layers: None,
            other: false,
        });
        let ends = [(at(0.0, h), 0.2), (at(0.0, -h), 0.2)];
        c.draw_fold(ends, vec![], keep, Some(at(h, 0.0))).unwrap();
        let on = c.kept();
        assert_eq!(on.len(), 1);
        // The right half lies on the left one: at its side now are the corners of both.
        assert_eq!(what(&c, &on, at(-h, h)), "corner");
        assert_eq!(what(&c, &on, at(-h, 0.1)), "middle");
        assert_eq!(what(&c, &on, at(h, 0.0)), "nothing");
        let (_, chord) = c
            .drawn_crease(&on, at(-h, 0.0), at(0.0, 0.0), None)
            .unwrap();
        assert!((chord[0].distance(chord[1]) - h).abs() < 1e-9);
        let ends = [(at(-h, 0.0), 0.2), (at(0.0, 0.0), 0.2)];
        let made = c.draw_fold(ends, on, keep, Some(at(0.0, h))).unwrap();
        assert_eq!(c.kept().len(), 2);
        // A crease in each of the two layers.
        let creases = made.iter().filter(|id| c.crease(**id).is_some()).count();
        assert!(creases >= 1 && made.len() >= 3);
        c.validate().unwrap();
    }
}
