//! Cutting the paper as it lies folded, all of its layers at once along a straight line.
//!
//! The line goes through two points of the figure, where the folded paper has brought them. What is on one side of it is gone.
//! On the sheet that is a part of each layer, with straight sides, and the crease between two layers has the cut on both of its
//! sides alike: so a few folds and one cut make a star.

use crate::origami::{no_longer, Crease};
use crate::repeat::uncovered;
use crate::stack::{beyond, Stack};
use crate::{Construction, Figure, GeometryError, ObjectId, ObjectKind, Vec2};

/// What has been cut off the sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cuts {
    /// The parts that are gone, none with a corner that goes in.
    pub gone: Vec<Vec<Vec2>>,
    /// The edges that the scissors left, by the cut.
    pub edges: Vec<(ObjectId, [Vec2; 2])>,
    /// The creases that the paper was folded along: whether they still are folded or not, the parts of it hold together there.
    pub creases: Vec<[Vec2; 2]>,
}

/// What is there of the figure on a sheet that has been cut and lies open.
pub(crate) struct Left {
    pub points: std::collections::HashSet<ObjectId>,
    pub strokes: std::collections::HashMap<ObjectId, Vec<Vec<Vec2>>>,
    /// The insides of polygons and sectors, in parts.
    pub fills: Vec<(ObjectId, Vec<Vec2>)>,
}

/// A cut that is only shown yet, on the paper as it lies: from where to where it goes, and what falls off.
#[derive(Debug, Clone)]
pub struct CutOff {
    pub ends: [Vec2; 2],
    pub rings: Vec<Vec<Vec2>>,
}

impl Stack {
    /// What a cut takes off each layer, on the side its normal points to, and the edge it leaves there.
    fn cut(&self, line: &Crease) -> Vec<(Vec<Vec2>, Option<[Vec2; 2]>)> {
        let (foot, along) = (line.foot(Vec2::ZERO), line.along());
        let of = |layer: &crate::stack::Layer| {
            let side = |p: Vec2| line.side(layer.motion.go(p));
            let gone = beyond(&layer.ring, side, 1.0, self.slack());
            let stays = beyond(&layer.ring, side, -1.0, self.slack());
            let edge = (!gone.is_empty() && !stays.is_empty())
                .then(|| {
                    let from = layer.motion.back(foot);
                    let way = layer.motion.back(foot + along) - from;
                    let (low, high) = self.run(layer, from, way)?;
                    let (a, b) = (from + way * low, from + way * high);
                    Some([self.on_rim(a, b), self.on_rim(b, a)])
                })
                .flatten();
            (gone, edge)
        };
        self.layers.iter().map(of).collect()
    }
}

impl Construction {
    /// Whether anything has been cut off the paper.
    pub fn is_cut(&self) -> bool {
        self.objects
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::Cut { .. }) && !o.hidden)
    }

    pub(crate) fn cuts(&self) -> Cuts {
        let mut out = Cuts::default();
        if !self.is_cut() {
            return out;
        }
        let (index, positions) = (Figure::of(self), self.positions());
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let ObjectKind::Cut {
                from,
                to,
                on,
                other,
            } = &object.kind
            else {
                continue;
            };
            let line = || {
                let paper = index.folded_on(on, &positions)?;
                let [a, b] = [from, to].map(|id| paper.stack.place(*positions.get(id)?));
                let line = Crease::through(a?, b?)?;
                let line = if *other { line.turned() } else { line };
                Some((paper, line))
            };
            let Some((paper, line)) = line() else {
                continue;
            };
            for (gone, edge) in paper.stack.cut(&line) {
                if !gone.is_empty() {
                    out.gone.push(gone);
                }
                out.edges.extend(edge.map(|edge| (object.id, edge)));
            }
            for fold in on.iter().filter_map(|id| index.after(*id, &positions)) {
                out.creases.extend(fold.marks.iter().map(|mark| mark.ends));
            }
        }
        out
    }

    /// What a cut has left of the figure; `None` when the sheet is whole.
    pub(crate) fn cut_paper(&self) -> Option<Left> {
        let laid = (self.is_cut()).then(|| self.folded_all(&mut None, 0.0, true))??;
        let view = self.laid_view(&laid);
        let runs = |run: &Vec<f64>| -> Vec<Vec<Vec2>> {
            let places: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            let runs = places.split(|p| !p.is_valid());
            runs.map(<[Vec2]>::to_vec).collect()
        };
        Some(Left {
            points: view.points.iter().map(|(id, ..)| *id).collect(),
            strokes: (view.strokes.iter())
                .map(|(id, _, run)| (*id, runs(run)))
                .collect(),
            fills: (view.fills.into_iter())
                .map(|(_, (id, _, ring))| (id, ring))
                .collect(),
        })
    }

    /// What a cut through two places of the paper, as the folds `on` have left it, would take off: the smaller part.
    pub fn cut_off(&self, on: &[ObjectId], a: Vec2, b: Vec2) -> Option<CutOff> {
        let paper = Figure::of(self).folded_on(on, &self.positions())?;
        let line = paper.stack.turning(Crease::through(a, b)?, None);
        let (low, high) = paper.stack.chord(&line)?;
        let (foot, along) = (line.foot(Vec2::ZERO), line.along());
        let layers = paper.stack.layers.iter().zip(paper.stack.cut(&line));
        let fallen = layers.map(|(layer, (gone, _))| {
            let ring = gone.into_iter().map(|p| layer.motion.go(p));
            ring.collect::<Vec<Vec2>>()
        });
        Some(CutOff {
            ends: [foot + along * low, foot + along * high],
            rings: fallen.filter(|ring| !ring.is_empty()).collect(),
        })
    }

    pub(crate) fn check_cut(&self, on: &[ObjectId]) -> Result<(), GeometryError> {
        if !self.is_origami() || !self.is_row_of_kept(on) {
            return Err(GeometryError::InvalidProject(
                "paper is cut as folds have left it that were not made".into(),
            ));
        }
        Ok(())
    }

    /// Cuts the paper, as the folds `on` have left it, along the line through two points, and takes the smaller part away.
    pub fn add_cut(
        &mut self,
        from: ObjectId,
        to: ObjectId,
        on: Vec<ObjectId>,
    ) -> Result<ObjectId, GeometryError> {
        let refuse = |why: &str| Err(GeometryError::Refused(why.into()));
        if !self.is_origami() {
            return refuse("there is no paper to cut here");
        }
        let other = {
            let (index, positions) = (Figure::of(self), self.positions());
            let paper = index.folded_on(&on, &positions).ok_or_else(no_longer)?;
            let [a, b] = [from, to].map(|id| paper.stack.place(*positions.get(&id)?));
            let Some(line) = a.zip(b).and_then(|(a, b)| Crease::through(a, b)) else {
                return refuse("a cut goes through two places");
            };
            if paper.stack.chord(&line).is_none() {
                return refuse("this line does not go across the paper");
            }
            paper.stack.turning(line, None) != line
        };
        self.push_object(ObjectKind::Cut {
            from,
            to,
            on,
            other,
        })
    }

    /// The same between two places of the paper as it lies, or at points that are there already. Where a place is beside the
    /// paper the cut begins at the edge.
    pub fn cut_between(
        &mut self,
        ends: [(Option<ObjectId>, Vec2); 2],
        on: Vec<ObjectId>,
    ) -> Result<ObjectId, GeometryError> {
        let refuse = |why: &str| GeometryError::Refused(why.into());
        let places = {
            let (index, positions) = (Figure::of(self), self.positions());
            let paper = index.folded_on(&on, &positions).ok_or_else(no_longer)?;
            let mut lies = [Vec2::ZERO; 2];
            for (lie, (id, p)) in lies.iter_mut().zip(ends) {
                *lie = match id {
                    Some(id) => {
                        let on = positions.get(&id).and_then(|p| paper.stack.place(*p));
                        on.ok_or_else(|| refuse("a cut goes through places on the paper"))?
                    }
                    None => p,
                };
            }
            let off = (self.cut_off(&on, lies[0], lies[1]))
                .ok_or_else(|| refuse("this line does not go across the paper"))?;
            let sheet_at = |p: Vec2| paper.stack.at(p).next().map(|l| l.motion.back(p));
            let nearest = |p: Vec2| {
                let [a, b] = off.ends;
                if a.distance(p) <= b.distance(p) {
                    a
                } else {
                    b
                }
            };
            let mut found = [Vec2::ZERO; 2];
            for (place, lie) in found.iter_mut().zip(lies) {
                *place = sheet_at(lie)
                    .or_else(|| sheet_at(nearest(lie)))
                    .ok_or_else(|| refuse("a cut goes through places on the paper"))?;
            }
            found
        };
        let mut ids = [ObjectId(0); 2];
        for ((id, (known, _)), place) in ids.iter_mut().zip(ends).zip(places) {
            *id = match known {
                Some(known) => known,
                None => self.add_point(place)?,
            };
        }
        self.add_cut(ids[0], ids[1], on)
    }

    /// The parts of a stroke on the sheet that have not been cut off: those that have paper on one side at least.
    pub(crate) fn left_of(cuts: &Cuts, [a, b]: [Vec2; 2], slack: f64) -> Vec<[Vec2; 2]> {
        if cuts.gone.is_empty() {
            return vec![[a, b]];
        }
        let long = a.distance(b);
        let beside = Vec2::new(a.y - b.y, b.x - a.x) * (2.0 * slack / long);
        let [mut left, right] = [beside, beside * -1.0].map(|by| {
            let mut left = vec![(0.0, 1.0)];
            for ring in &cuts.gone {
                let (mut low, mut high) = (0.0_f64, 1.0_f64);
                for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    let [from, to] = [a, b].map(|v| crate::cross(*q - *p, v + by - *p));
                    if from.max(to) <= 0.0 {
                        (low, high) = (1.0, 0.0);
                    } else if from < 0.0 {
                        low = low.max(from / (from - to));
                    } else if to < 0.0 {
                        high = high.min(from / (from - to));
                    }
                }
                if low < high {
                    left = (left.into_iter())
                        .flat_map(|(from, to): (f64, f64)| {
                            [(from, to.min(low)), (from.max(high), to)]
                        })
                        .filter(|(from, to)| (to - from) * long > slack)
                        .collect();
                }
            }
            let ends = |(from, to): (f64, f64)| [a + (b - a) * from, a + (b - a) * to];
            left.into_iter().map(ends).collect::<Vec<_>>()
        });
        for part in right {
            let new = uncovered(part, left.iter().copied(), slack);
            left.extend(new);
        }
        left
    }

    /// Keeps what a cut took away, and takes the rest away.
    pub fn turn_cut(&mut self, id: ObjectId) -> Result<(), GeometryError> {
        let object = self.objects.iter_mut().find(|o| o.id == id);
        match object.map(|o| &mut o.kind) {
            Some(ObjectKind::Cut { other, .. }) => {
                *other = !*other;
                Ok(())
            }
            _ => Err(GeometryError::UnknownObject(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::origami::FoldCondition;
    use crate::pattern::FoldWay;
    use crate::stack::Keep;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn named(c: &Construction, name: &str) -> ObjectId {
        let object = c.objects.iter().find(|o| o.label.as_deref() == Some(name));
        object.unwrap().id
    }

    /// The square folded to a quarter: A and B on D and C, and then those two on each other.
    fn quarter() -> Construction {
        let mut c = Construction::new_origami();
        let keep = Some(Keep {
            way: FoldWay::Valley,
            ..Keep::THROUGH
        });
        for (from, to) in [("A", "D"), ("D", "C")] {
            let onto = vec![FoldCondition::Onto {
                point: named(&c, from),
                target: named(&c, to),
            }];
            let on = c.kept();
            c.add_folded(onto, 0, on, vec![], keep, None).unwrap();
        }
        c
    }

    fn area(c: &Construction) -> f64 {
        let pattern = c.pattern().unwrap();
        let ring = |face: &Vec<usize>| face.iter().map(|i| pattern.corners[*i]).collect::<Vec<_>>();
        let faces = pattern.faces.iter();
        faces.map(|f| crate::norm::polygon_area(&ring(f))).sum()
    }

    #[test]
    fn a_cut_across_the_closed_corner_leaves_a_hole() {
        let mut c = quarter();
        // The folded paper is the square from the middle to C; its closed corner is the middle of the sheet.
        let [p, q] = [at(1.0, 0.0), at(0.0, 2.0)].map(|p| c.add_point(p).unwrap());
        let on = c.kept();
        let shown = c.cut_off(&on, at(1.0, 0.0), at(0.0, 2.0)).unwrap();
        assert_eq!(shown.rings.len(), 4);
        let id = c.add_cut(p, q, on.clone()).unwrap();
        // A rhombus with the diagonals 2 and 4 is missing.
        assert!((area(&c) - 60.0).abs() < 1e-9, "{}", area(&c));
        assert_eq!(c.kept(), on);
        let pattern = c.pattern().unwrap();
        assert_eq!(pattern.faces.len(), 4);
        assert!(pattern.loose.is_empty() && pattern.stiff().is_empty());
        // Opened, the sheet is seen through there, and four edges go round it.
        for share in [0.0, 0.3, 1.0] {
            let laid = c.stacked(&on, share, None).unwrap();
            let view = c.laid_view(&laid);
            assert_eq!(view.faces.len(), 4);
            if share == 0.0 {
                assert!(laid.beneath(at(0.2, 0.2)).is_none());
                assert!(laid.beneath(at(1.2, 1.2)).is_some());
                let edge = |run: &Vec<f64>| -> f64 {
                    let on: Vec<Vec2> = run.chunks(2).map(|p| at(p[0], p[1])).collect();
                    let long = on.windows(2).map(|p| p[0].distance(p[1]));
                    long.filter(|d| d.is_finite()).sum()
                };
                let own = view.strokes.iter().filter(|(o, ..)| *o == id);
                let edge: f64 = own.map(|(_, _, run)| edge(run)).sum();
                assert!((edge - 4.0 * 5.0_f64.sqrt()).abs() < 1e-9, "{edge}");
            }
        }
        // It is a hole also when nothing is folded any more, and the other side can be kept instead.
        for id in c.objects.iter().map(|o| o.id).collect::<Vec<_>>() {
            if !c.get(id).unwrap().folds.is_empty() {
                c.fold_line(id, None).unwrap();
            }
        }
        assert!((area(&c) - 60.0).abs() < 1e-9);
        let laid = c.folded_all(&mut None, 0.0, true).unwrap();
        assert!(laid.beneath(at(0.2, 0.2)).is_none() && laid.beneath(at(-3.0, 1.0)).is_some());
        c.turn_cut(id).unwrap();
        assert!((area(&c) - 4.0).abs() < 1e-9);
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        // Drawn in a file, the sides of the sheet are gone with the rest of it, and the four edges of the rhombus are there.
        let scene = crate::export::build_scene(&c).unwrap();
        let long = |runs: &Vec<Vec<Vec2>>| -> f64 {
            let steps = runs.iter().flat_map(|run| run.windows(2));
            steps.map(|p| p[0].distance(p[1])).sum()
        };
        let drawn: f64 = scene.paths.iter().map(|path| long(&path.runs)).sum();
        // So are the two creases that meet in the middle of it.
        assert!((drawn - 4.0 * 5.0_f64.sqrt() - 6.0).abs() < 1e-9, "{drawn}");
        assert!(scene.points.iter().all(|p| p.label != "A"));
    }

    #[test]
    fn a_cut_begins_at_the_edge_where_the_hand_was_beside_the_paper() {
        let mut c = quarter();
        let on = c.kept();
        let id = c.cut_between([(None, at(-3.0, 1.0)), (None, at(1.0, 3.0))], on.clone());
        let ObjectKind::Cut { from, to, .. } = c.get(id.unwrap()).unwrap().kind.clone() else {
            panic!()
        };
        let index = Figure::of(&c);
        let paper = index.folded_on(&on, &c.positions()).unwrap();
        let lies = |id| paper.stack.place(c.point_position(id).unwrap()).unwrap();
        assert!(lies(from).distance(at(0.0, 2.5)) < 1e-9, "{:?}", lies(from));
        assert!(lies(to).distance(at(1.0, 3.0)) < 1e-9);
        // What a mark on the sheet loses is what lay in the part that is gone.
        let gone = c.cuts();
        let left = Construction::left_of(&gone, [at(-4.0, 0.0), at(4.0, 0.0)], 1e-9);
        assert_eq!(left.len(), 1);
        let left = Construction::left_of(&gone, [at(0.0, -4.0), at(0.0, 4.0)], 1e-9);
        let long: f64 = left.iter().map(|[a, b]| a.distance(*b)).sum();
        assert!((long - 5.0).abs() < 1e-7, "{long}");
        let count = c.objects.len();
        let ends = [(None, at(-3.0, -1.0)), (None, at(1.0, -3.0))];
        assert!(c.cut_between(ends, on).is_err() && c.objects.len() == count);
    }

    #[test]
    fn what_is_cut_off_follows_the_points_and_is_gone_from_the_drawing() {
        let mut c = Construction::new_origami();
        let [p, q] = [at(-4.0, 2.0), at(4.0, 2.0)].map(|p| c.add_point(p).unwrap());
        let above = c.add_point(at(1.0, 3.0)).unwrap();
        c.add_cut(p, q, vec![]).unwrap();
        assert!((area(&c) - 48.0).abs() < 1e-9);
        c.move_point(q, at(4.0, 0.0)).unwrap();
        assert!((area(&c) - 40.0).abs() < 1e-9);
        let laid = c.folded_all(&mut None, 0.0, true).unwrap();
        let view = c.laid_view(&laid);
        assert!(view.points.iter().all(|(id, ..)| *id != above));
        assert!(view.points.iter().any(|(id, ..)| *id == p));
        // The upper side of the paper is gone, and a part of the left and the right one.
        let long = |i: u8| -> f64 {
            let side = (c.objects.iter()).find(|o| o.kind == ObjectKind::PaperEdge { index: i });
            let id = side.unwrap().id;
            let runs = view.strokes.iter().filter(|(o, ..)| *o == id);
            runs.map(|(_, _, run)| at(run[0], run[1]).distance(at(run[2], run[3])))
                .sum()
        };
        assert_eq!([0, 1, 2, 3].map(|i| long(i).round()), [8.0, 4.0, 0.0, 6.0]);
        assert!(c.add_cut(p, p, vec![]).is_err());
    }

    #[test]
    fn a_polygon_on_cut_paper_is_filled_as_far_as_it_is_there() {
        let mut c = Construction::new_origami();
        let corners = [at(-2.0, 0.0), at(2.0, 0.0), at(2.0, 3.0), at(-2.0, 3.0)];
        let corners = corners.map(|p| c.add_point(p).unwrap());
        c.add_polygon(&corners).unwrap();
        let [p, q] = [at(-4.0, 2.0), at(4.0, 2.0)].map(|p| c.add_point(p).unwrap());
        c.add_cut(p, q, vec![]).unwrap();
        let scene = crate::export::build_scene(&c).unwrap();
        let filled: f64 = (scene.regions.iter().flat_map(|r| &r.rings))
            .map(|ring| crate::norm::polygon_area(ring).abs())
            .sum();
        assert!((filled - 8.0).abs() < 1e-9, "{filled}");
        assert!(scene.polygons.is_empty());
    }

    #[test]
    fn whatever_is_cut_the_pieces_are_whole_and_go_on_folding() {
        let mut seed = 11_u64;
        let mut dice = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        for _ in 0..40 {
            let mut c = quarter();
            let on = c.kept();
            let mut gone = 0.0;
            let mut place = || at(4.0 * dice(), 4.0 * dice());
            let (a, b) = (place(), place());
            let Some(shown) = c.cut_off(&on, a, b) else {
                continue;
            };
            gone += shown
                .rings
                .iter()
                .map(|r| crate::norm::polygon_area(r).abs())
                .sum::<f64>();
            let [p, q] = [a, b].map(|p| c.add_point(p).unwrap());
            c.add_cut(p, q, on.clone()).unwrap();
            assert!((area(&c) + gone - 64.0).abs() < 1e-6, "{} {gone}", area(&c));
            let pattern = c.pattern().unwrap();
            assert!(pattern.stiff().is_empty() && pattern.loose.is_empty());
            for share in [0.2, 0.7, 1.0] {
                assert!(c.stacked(&on, share, None).is_some());
            }
            assert!(c.folded_all(&mut None, 1.0, false).is_some());
        }
    }
}
