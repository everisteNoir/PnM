//! The sheet of an origami document while it is folded: its faces, and what is drawn on them, in space and as seen from
//! above.
//!
//! The part of the paper on one side of a crease turns about it, from lying flat (`share` 0) to lying on the other part (1).
//! What is on it keeps its place on the paper. Seen from above, the turning part is as wide as its shadow, and past the
//! upright it shows its back.

use std::f64::consts::PI;

use crate::layers::{point_item, stroke_item};
use crate::origami::{Crease, Sheet};
use crate::pattern::FoldWay;
use crate::polyhedron::Frame;
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};

/// How far a part folded flat lies above the other, as a share of the size of the sheet, so that the two do not mix in 3D.
pub(crate) const THICKNESS: f64 = 0.004;

/// The table the sheet lies on.
const FLAT: Frame = Frame {
    origin: Vec3::new(0.0, 0.0, 0.0),
    x: Vec3::new(1.0, 0.0, 0.0),
    y: Vec3::new(0.0, 1.0, 0.0),
};

/// A fold on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Folding {
    /// Its normal points to the part that turns.
    crease: Crease,
    share: f64,
}

/// A stroke or a point as it is seen, on top (`false`) or through the paper (`true`).
pub(crate) type Seen<T> = (ObjectId, bool, T);

/// The sheet and the figure on it as they are seen from above.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoldedView {
    /// The parts of the sheet, the last on top.
    pub faces: Vec<Face>,
    /// The parts of creases that are folded for good.
    pub creases: Vec<(FoldWay, Seen<Vec<f64>>)>,
    /// `[x0, y0, ...]`, with NaN between two runs.
    pub strokes: Vec<Seen<Vec<f64>>>,
    pub points: Vec<Seen<Vec2>>,
    /// The insides of polygons and sectors, as rings, each with the number of the face it is on.
    pub fills: Vec<(usize, Seen<Vec<Vec2>>)>,
}

/// A part of the sheet as it is seen from above.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Face {
    pub ring: Vec<Vec2>,
    /// Whether its back is seen.
    pub back: bool,
    /// Whether it has the second of two colours, in which no two faces along a crease are alike.
    pub other: bool,
    /// How much lighter (up to 1) or darker (down to -1) it is than the table, being tilted.
    pub shade: f64,
}

/// Where a piece of a stroke is: on the part of the paper that turns, or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Still,
    Under,
    Moving,
}

impl Folding {
    /// How far it is folded, 0 to 1.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// What it is folded along.
    pub(crate) fn crease(&self) -> Crease {
        self.crease
    }

    /// The same fold when it has gone all the way.
    pub(crate) fn whole(self) -> Self {
        Self { share: 1.0, ..self }
    }

    /// The fold about `crease` with the part of the paper that `toward` is on turning, or else the smaller part.
    pub(crate) fn new(sheet: &Sheet, crease: Crease, toward: Option<Vec2>, share: f64) -> Self {
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let lies = toward.map(|p| crease.side(p)).filter(|d| d.abs() > slack);
        let turns = lies.unwrap_or_else(|| {
            let area = |ring: &[Vec2]| crate::norm::polygon_area(ring).abs();
            let whole = area(&sheet.outline);
            whole - 2.0 * area(&part_of(&sheet.outline, &crease, 1.0))
        });
        let crease = if turns < 0.0 { crease.turned() } else { crease };
        Self {
            crease,
            share: share.clamp(0.0, 1.0),
        }
    }

    /// How wide the turning part looks from above; negative when its back is seen.
    fn width(&self) -> f64 {
        if self.share >= 1.0 {
            -1.0
        } else {
            (PI * self.share).cos()
        }
    }

    /// Where the turning part has taken the place `p` of the sheet, seen from above.
    pub(crate) fn seen_from_above(&self, p: Vec2) -> Vec2 {
        p + self.crease.normal * ((self.width() - 1.0) * self.crease.side(p))
    }

    /// The place of the sheet that the turning part has brought over `p`, whether there is paper or not.
    fn over(&self, p: Vec2) -> Option<Vec2> {
        let (width, side) = (self.width(), self.crease.side(p));
        (width.abs() > PARAMETER_TOLERANCE).then(|| p + self.crease.normal * (side / width - side))
    }

    /// The turning part as a frame in space.
    fn frame(&self, reach: f64) -> Frame {
        let n = self.crease.normal;
        let (flat, up) = (self.width() - 1.0, (PI * self.share).sin());
        let turn = |along: f64| Vec3::new(n.x * flat * along, n.y * flat * along, up * along);
        let away = turn(-self.crease.offset);
        Frame {
            origin: away.add(Vec3::new(0.0, 0.0, THICKNESS * reach * self.share)),
            x: turn(n.x).add(Vec3::new(1.0, 0.0, 0.0)),
            y: turn(n.y).add(Vec3::new(0.0, 1.0, 0.0)),
        }
    }
}

/// The part of a ring on one side of the crease: where `sign` times the distance from it is not below 0.
fn part_of(ring: &[Vec2], crease: &Crease, sign: f64) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(ring.len() + 2);
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let (from, to) = (sign * crease.side(*a), sign * crease.side(b));
        if from >= 0.0 {
            out.push(*a);
        }
        if from * to < 0.0 {
            out.push(*a + (b - *a) * (from / (from - to)));
        }
    }
    out
}

/// The strokes of one object, part by part, each a list of runs.
#[derive(Default)]
struct Pieces {
    runs: Vec<(Part, Vec<Vec2>)>,
}

impl Pieces {
    fn add(&mut self, part: Part, a: Vec2, b: Vec2) {
        match self.runs.last_mut() {
            Some((last, run)) if *last == part && run.last() == Some(&a) => run.push(b),
            _ => self.runs.push((part, vec![a, b])),
        }
    }

    /// The runs of the parts that `wanted` takes, laid by `lay`, with NaN between them.
    fn flat(&self, wanted: Part, lay: impl Fn(Vec2) -> Vec2) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for (_, run) in self.runs.iter().filter(|(part, _)| *part == wanted) {
            if !out.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend(run.iter().map(|p| lay(*p)).flat_map(|p| [p.x, p.y]));
        }
        out
    }
}

/// Cuts a stroke where it changes from part to part of the folded sheet.
fn cut(sheet: &Sheet, folding: Option<&Folding>, run: &[f64]) -> Pieces {
    let mut out = Pieces::default();
    let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
    let slack = PARAMETER_TOLERANCE * sheet.reach();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let way = b - a;
        // A gap in the stroke is no way at all.
        if !way.is_valid() || way.length() <= 0.0 {
            continue;
        }
        let Some(folding) = folding else {
            out.add(Part::Still, a, b);
            continue;
        };
        let paper = sheet.chord(a, way);
        let covered = folding.over(a).zip(folding.over(b)).and_then(|(p, q)| {
            // Only the paper beyond the crease turns.
            sheet.chord(p, q - p)
        });
        let (from, to) = (folding.crease.side(a), folding.crease.side(b));
        let mut stops = vec![0.0, 1.0];
        stops.extend(paper.into_iter().flat_map(|(low, high)| [low, high]));
        stops.extend(covered.into_iter().flat_map(|(low, high)| [low, high]));
        if from != to {
            stops.push(from / (from - to));
        }
        stops.retain(|t| (0.0..=1.0).contains(t));
        stops.sort_by(f64::total_cmp);
        let within = |span: Option<(f64, f64)>, t: f64| {
            span.is_some_and(|(low, high)| (low..=high).contains(&t))
        };
        for ends in stops.windows(2) {
            if (ends[1] - ends[0]) * way.length() <= slack {
                continue;
            }
            let middle = (ends[0] + ends[1]) / 2.0;
            let side = from + (to - from) * middle;
            let part = if side > slack && within(paper, middle) {
                Part::Moving
            } else if side * folding.width() > slack && within(covered, middle) {
                Part::Under
            } else {
                Part::Still
            };
            let at = |t: f64| if t == 1.0 { b } else { a + way * t };
            out.add(part, at(ends[0]), at(ends[1]));
        }
    }
    out
}

impl Construction {
    /// The fold about `crease` on its way, or `None` where there is no paper across it.
    pub fn folding(&self, crease: Crease, toward: Option<Vec2>, share: f64) -> Option<Folding> {
        let sheet = self.paper_sheet()?;
        (sheet.is_cut_by(&crease)).then(|| Folding::new(&sheet, crease, toward, share))
    }

    /// The curves of the figure. A crease runs from its middle to both ends, so that the dashes of two in one place lie on each other.
    pub(crate) fn paper_outlines(&self) -> Vec<(ObjectId, Vec<f64>)> {
        let mut out = self.flat_outlines();
        for (id, run) in &mut out {
            let crease = self.get(*id).is_some_and(|o| {
                matches!(
                    o.kind,
                    ObjectKind::Fold { .. } | ObjectKind::FoldLayer { .. }
                )
            });
            if let (true, &[ax, ay, bx, by]) = (crease, run.as_slice()) {
                let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
                *run = vec![x, y, ax, ay, f64::NAN, f64::NAN, x, y, bx, by];
            }
        }
        out
    }

    /// The sheet and what is on it as they are seen from above, folded or not.
    pub fn folded_view(&self, folding: Option<&Folding>) -> FoldedView {
        let Some(sheet) = self.paper_sheet() else {
            return FoldedView::default();
        };
        let mut out = FoldedView {
            faces: vec![Face {
                ring: sheet.outline.clone(),
                ..Face::default()
            }],
            ..FoldedView::default()
        };
        let mut turned = false;
        if let Some(f) = folding {
            let moving = part_of(&sheet.outline, &f.crease, 1.0);
            turned = f.width() < 0.0;
            out.faces[0].ring = part_of(&sheet.outline, &f.crease, -1.0);
            out.faces.push(Face {
                ring: moving.iter().map(|p| f.seen_from_above(*p)).collect(),
                back: turned,
                ..Face::default()
            });
        }
        let lay = |p: Vec2| folding.map_or(p, |f| f.seen_from_above(p));
        for drawn in self.drawn_on_paper() {
            let (id, object, run) = (drawn.object.id, drawn.object, drawn.flat());
            let pieces = cut(&sheet, folding, &run);
            let mut add = |under: bool, run: Vec<f64>| {
                if run.is_empty() {
                    return;
                }
                let known = match drawn.way {
                    None => (out.strokes.iter_mut()).find(|(i, u, _)| *i == id && *u == under),
                    Some(way) => {
                        let same = |(w, (i, u, _)): &&mut (FoldWay, Seen<Vec<f64>>)| {
                            *w == way && *i == id && *u == under
                        };
                        out.creases.iter_mut().find(same).map(|(_, seen)| seen)
                    }
                };
                match (known, drawn.way) {
                    (Some((.., known)), _) => {
                        known.extend([f64::NAN, f64::NAN]);
                        known.extend(run);
                    }
                    (None, None) => out.strokes.push((id, under, run)),
                    (None, Some(way)) => out.creases.push((way, (id, under, run))),
                }
            };
            // The creases and sides of the paper are seen on its back too; what is drawn on it shines through.
            let behind = turned && !Self::is_crease(object);
            add(false, pieces.flat(Part::Still, |p| p));
            add(true, pieces.flat(Part::Under, |p| p));
            add(behind, pieces.flat(Part::Moving, lay));
            if matches!(
                object.kind,
                ObjectKind::Polygon { .. } | ObjectKind::Sector { .. }
            ) && run.iter().all(|v| v.is_finite())
            {
                let ring: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
                match folding {
                    None => out.fills.push((0, (id, false, ring))),
                    Some(f) => {
                        let still = part_of(&ring, &f.crease, -1.0);
                        let moving = part_of(&ring, &f.crease, 1.0);
                        let moving = moving.into_iter().map(lay).collect();
                        out.fills.push((0, (id, false, still)));
                        out.fills.push((1, (id, behind, moving)));
                    }
                }
            }
        }
        out.fills.retain(|(_, (.., ring))| ring.len() > 2);
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        for (id, p) in self.positions() {
            let Some(object) = self.get(id) else {
                continue;
            };
            let place = match folding {
                Some(f) if f.crease.side(p) > slack && sheet.holds(p) => {
                    (id, turned && !Self::is_crease(object), f.seen_from_above(p))
                }
                Some(f) => {
                    let covered = f.crease.side(p) * f.width() > slack
                        && f.over(p).is_some_and(|q| sheet.holds(q));
                    (id, covered, p)
                }
                None => (id, false, p),
            };
            out.points.push(place);
        }
        out.points.sort_by_key(|(id, ..)| *id);
        out
    }

    /// The sheet as 3D items, folded or not, with what is drawn on it. One unit of space is one of the plane.
    pub fn paper_items(&self, folding: Option<&Folding>) -> Vec<Item> {
        let Some(sheet) = self.paper_sheet() else {
            return Vec::new();
        };
        let turned = folding.map(|f| f.frame(sheet.reach()));
        let mut out = Vec::new();
        let mut face = |ring: Vec<Vec2>, frame: &Frame| {
            out.push(Item {
                id: None,
                label: Some("paper".into()),
                hidden: false,
                color: None,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Polygon {
                    ring: ring.iter().map(|p| frame.lay(*p)).collect(),
                },
            });
        };
        match (folding, &turned) {
            (Some(f), Some(frame)) => {
                face(part_of(&sheet.outline, &f.crease, -1.0), &FLAT);
                face(part_of(&sheet.outline, &f.crease, 1.0), frame);
            }
            _ => face(sheet.outline.clone(), &FLAT),
        }
        // The fold itself is an edge of the paper as long as it is folded.
        if let Some((a, b)) = folding.and_then(|f| {
            let along = Vec2::new(-f.crease.normal.y, f.crease.normal.x);
            let foot = f.crease.normal * f.crease.offset;
            let (low, high) = sheet.chord(foot, along)?;
            Some((foot + along * low, foot + along * high))
        }) {
            let mut edge = Item::polyline(None, vec![vec![FLAT.lay(a), FLAT.lay(b)]]);
            edge.opacity = 0.5;
            out.push(edge);
        }
        for drawn in self.drawn_on_paper().iter().filter(|d| !d.object.hidden) {
            let runs = cut(&sheet, folding, &drawn.flat())
                .runs
                .into_iter()
                .map(|(part, run)| {
                    let frame = match (&turned, part) {
                        (Some(frame), Part::Moving) => frame,
                        _ => &FLAT,
                    };
                    run.iter().map(|p| frame.lay(*p)).collect()
                })
                .collect();
            out.push(stroke_item(drawn.object, drawn.way, runs));
        }
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let place = |p: Vec2| match (folding, &turned) {
            (Some(f), Some(frame)) if f.crease.side(p) > slack && sheet.holds(p) => frame.lay(p),
            _ => FLAT.lay(p),
        };
        let positions = self.positions();
        for object in self.objects.iter().filter(|o| !o.hidden) {
            let Some(at) = positions.get(&object.id) else {
                continue;
            };
            out.push(point_item(object, place(*at)));
        }
        out
    }

    /// The place of the plane under a ray in space, whether there is paper or not.
    pub fn table_under(origin: Vec3, direction: Vec3) -> Option<Vec2> {
        FLAT.met(origin, direction).map(|(_, p)| p)
    }

    /// The place of the sheet under a ray in space, on the nearest part it meets.
    pub fn paper_under(
        &self,
        origin: Vec3,
        direction: Vec3,
        folding: Option<&Folding>,
    ) -> Option<Vec2> {
        let sheet = self.paper_sheet()?;
        let on = |frame: &Frame, moving: bool| {
            let (t, p) = frame.met(origin, direction)?;
            let here = folding.is_none_or(|f| (f.crease.side(p) > 0.0) == moving);
            (here && sheet.holds(p)).then_some((t, p))
        };
        let still = on(&FLAT, false);
        let moving = folding.and_then(|f| on(&f.frame(sheet.reach()), true));
        [still, moving]
            .into_iter()
            .flatten()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dot;
    use crate::geometry::{PaperConfig, PaperKind};
    use crate::origami::FoldCondition;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn area(ring: &[Vec2]) -> f64 {
        crate::norm::polygon_area(ring).abs()
    }

    fn halved() -> (Construction, Crease) {
        // The right half goes over the left one.
        let crease = Crease::between(at(3.0, 0.0), at(-1.0, 0.0)).unwrap();
        (Construction::new_origami(), crease)
    }

    #[test]
    fn a_line_by_its_equation_folds_with_the_paper_and_ends_with_it() {
        let (mut c, crease) = halved();
        let line = c.add_formula("y = -1").unwrap();
        let sheet = c.paper_sheet().unwrap();
        let f = Folding::new(&sheet, crease, Some(at(3.0, 0.0)), 0.8);
        let view = c.folded_view(Some(&f));
        let strokes: Vec<_> = view.strokes.iter().filter(|s| s.0 == line).collect();
        assert!(!strokes.is_empty());
        for (_, _, run) in strokes {
            for p in run.chunks(2).filter(|p| p[0].is_finite()) {
                assert!(
                    p[0].abs() <= 4.0 + 1e-9 && (p[1] + 1.0).abs() < 1e-9,
                    "{p:?}"
                );
            }
        }
    }

    #[test]
    fn a_fold_keeps_every_length_on_the_paper() {
        let (c, crease) = halved();
        let sheet = c.paper_sheet().unwrap();
        for step in 0..=20 {
            let f = Folding::new(&sheet, crease, Some(at(3.0, 0.0)), f64::from(step) / 20.0);
            let frame = f.frame(0.0);
            let places = [at(1.0, -4.0), at(4.0, -4.0), at(4.0, 4.0), at(2.5, 1.0)];
            for a in places {
                for b in places {
                    let there = frame.lay(a).sub(frame.lay(b)).length();
                    assert!((there - a.distance(b)).abs() < 1e-12);
                }
                // From above it is where its shadow falls, and it never goes under the table.
                let laid = frame.lay(a);
                assert!(f.seen_from_above(a).distance(at(laid.x, laid.y)) < 1e-12 && laid.z >= 0.0);
            }
            // The crease stays where it is.
            assert!(
                frame
                    .lay(at(1.0, 2.0))
                    .sub(Vec3::new(1.0, 2.0, 0.0))
                    .length()
                    < 1e-12
            );
        }
    }

    #[test]
    fn the_parts_of_the_sheet_make_up_all_of_it() {
        for kind in [PaperKind::Square, PaperKind::Pentagon, PaperKind::Circle] {
            let mut c = Construction::new_origami();
            c = c.on_paper(PaperConfig::of(kind), true).unwrap().unwrap();
            let whole = area(&c.paper_sheet().unwrap().outline);
            let crease = Crease::between(at(2.0, 1.0), at(-0.5, 0.3)).unwrap();
            let open = c.folding(crease, Some(at(2.0, 1.0)), 0.0).unwrap();
            let shut = c.folding(crease, Some(at(2.0, 1.0)), 1.0).unwrap();
            for f in [open, shut] {
                let faces = c.folded_view(Some(&f)).faces;
                assert!((area(&faces[0].ring) + area(&faces[1].ring) - whole).abs() < 1e-9);
            }
            assert!(!c.folded_view(Some(&open)).faces[1].back);
            assert!(c.folded_view(Some(&shut)).faces[1].back);
        }
    }

    #[test]
    fn a_point_that_is_folded_lands_where_the_crease_sends_it() {
        let (mut c, _) = halved();
        let p = c.add_point(at(3.0, 1.0)).unwrap();
        let q = c.add_point(at(-2.0, 2.0)).unwrap();
        let onto = vec![FoldCondition::Onto {
            point: p,
            target: q,
        }];
        let crease = c.fold_choices(&onto).unwrap()[0].crease;
        let f = c.folding(crease, Some(at(3.0, 1.0)), 1.0).unwrap();
        let view = c.folded_view(Some(&f));
        let of = |id| view.points.iter().find(|(i, ..)| *i == id).unwrap();
        assert!(of(p).2.distance(at(-2.0, 2.0)) < 1e-12);
        assert!(of(p).1 && of(q).1, "both are under paper");
        // Not asked which part turns, it is the smaller one.
        let free = c.folding(crease, None, 1.0).unwrap();
        assert!(free.crease.side(at(3.0, 1.0)) > 0.0);
        // Beside the paper there is nothing to fold.
        let beside = Crease::between(at(20.0, 0.0), at(22.0, 0.0)).unwrap();
        assert!(c.folding(beside, None, 1.0).is_none());
    }

    #[test]
    fn strokes_are_cut_where_the_paper_is_and_none_is_lost() {
        let (mut c, crease) = halved();
        let a = c.add_point(at(-3.0, 0.5)).unwrap();
        let b = c.add_point(at(3.0, 0.5)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        let long = |run: &[f64]| -> f64 {
            run.chunks(2)
                .collect::<Vec<_>>()
                .windows(2)
                .map(|w| at(w[0][0], w[0][1]).distance(at(w[1][0], w[1][1])))
                .filter(|d| d.is_finite())
                .sum()
        };
        let shut = c.folding(crease, Some(at(3.0, 0.0)), 1.0).unwrap();
        let view = c.folded_view(Some(&shut));
        let of = |under: bool| {
            let found = view.strokes.iter().find(|(i, u, _)| *i == s && *u == under);
            long(&found.unwrap().2)
        };
        // Two units turn; of the four that stay, three are under the part 3 wide that was folded over.
        assert!((of(false) - 1.0).abs() < 1e-9, "{}", of(false));
        assert!((of(true) - 5.0).abs() < 1e-9, "{}", of(true));
        // Upright, the turning part is only a line from above, and nothing is under it.
        let up = c.folding(crease, Some(at(3.0, 0.0)), 0.5).unwrap();
        let view = c.folded_view(Some(&up));
        assert!(view.strokes.iter().all(|(i, u, _)| *i != s || !*u));
        // The sides of the paper are seen on its back as well.
        let sides = c.folded_view(Some(&shut)).strokes;
        let edges = |under: bool| -> f64 {
            sides
                .iter()
                .filter(|(i, u, _)| c.get(*i).unwrap().kind.is_paper() && *u == under)
                .map(|(.., run)| long(run))
                .sum()
        };
        assert!((edges(false) + edges(true) - 32.0).abs() < 1e-9);
        assert!(
            (edges(false) - (8.0 + 4.0 + 14.0)).abs() < 1e-9,
            "{}",
            edges(false)
        );
    }

    #[test]
    fn a_ray_finds_its_place_on_the_folded_paper() {
        let (c, crease) = halved();
        let down = Vec3::new(0.0, 0.0, -1.0);
        let above = |x: f64, y: f64| Vec3::new(x, y, 20.0);
        let find = |o: Vec3, share: f64| {
            let f = c.folding(crease, Some(at(3.0, 0.0)), share).unwrap();
            c.paper_under(o, down, Some(&f))
        };
        let near = |p: Option<Vec2>, q: Vec2| p.is_some_and(|p| p.distance(q) < 1e-9);
        assert!(near(find(above(3.0, 1.0), 0.0), at(3.0, 1.0)));
        assert!(near(find(above(-1.0, 1.0), 1.0), at(3.0, 1.0)));
        assert!(near(find(above(-3.0, 1.0), 1.0), at(-3.0, 1.0)));
        assert!(find(above(3.0, 1.0), 1.0).is_none());
        assert!(near(
            c.paper_under(above(3.0, 1.0), down, None),
            at(3.0, 1.0)
        ));
        assert!(dot(crease.normal, at(1.0, 0.0)) < 0.0);
    }
}
