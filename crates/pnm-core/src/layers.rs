//! A sheet of paper folded along all its creases at once ([`crate::simulate`]): what is seen of it and of the figure on it,
//! from above and in space, and which place of the sheet something points at.

use std::collections::HashMap;
use std::rc::Rc;

use crate::fold::{Face, FoldedView, Seen, THICKNESS};
use crate::pattern::{FoldWay, Pattern};
use crate::repeat::uncovered;
use crate::simulate::{apart, bounds, shares, Laid, Spot};
use crate::space::{Item, ItemKind, Vec3};
use crate::{cross, Construction, GeometryObject, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE};

/// The thickest a stack of layers gets, as a share of the size of the sheet.
const STACK: f64 = 0.06;
/// From which share on the layers are drawn apart from each other.
const APART: f64 = 0.9;
/// Where the light comes from.
const LIGHT: Vec3 = Vec3::new(-0.35, 0.45, 0.82);

/// A stroke of the figure on the flat sheet. A part of a line that is folded has its way.
pub(crate) struct Drawn<'a> {
    pub object: &'a GeometryObject,
    pub way: Option<FoldWay>,
    pub runs: Vec<Vec<Vec2>>,
}

impl Drawn<'_> {
    /// All of it as `[x0, y0, ...]`, with NaN between two runs.
    pub(crate) fn flat(&self) -> Vec<f64> {
        let mut out = Vec::new();
        for run in &self.runs {
            if !out.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend(run.iter().flat_map(|p| [p.x, p.y]));
        }
        out
    }
}

/// What is drawn on the paper, cut at its creases, and on which of its pieces that is. All of it is the same however far the
/// paper is folded, so it is worked out once for a drawing. Objects are told by their places in the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnSheet {
    of: Construction,
    strokes: Vec<(usize, Option<FoldWay>, Vec<Bit>)>,
    /// The part of an inside that is on a piece of the paper, and the face of that piece.
    fills: Vec<(usize, usize, Vec<Spot>)>,
    points: Vec<(usize, Vec2, On<Spot>)>,
    /// Which faces have the second of two colours.
    other: Vec<bool>,
}

/// Where something is on each of the faces it lies on: more than one along a crease, none beside the paper.
type On<T> = Vec<(usize, T)>;

/// The part of a stroke between two creases.
#[derive(Debug, Clone, PartialEq)]
struct Bit {
    ends: [Vec2; 2],
    on: On<[Spot; 2]>,
}

/// The highest of the faces something lies on.
fn top<T: Copy>(on: &On<T>, ranks: &[usize]) -> Option<(usize, T)> {
    on.iter().copied().max_by_key(|(face, _)| ranks[*face])
}

/// What the paper hides of a stroke: from where to where along it, under how many layers.
pub(crate) fn hidden(
    ends: [Vec2; 2],
    rings: &[(&Vec<Vec2>, [f64; 4])],
    slack: f64,
) -> Vec<(f64, f64, usize)> {
    let [a, b] = ends;
    let (way, long) = (b - a, a.distance(b));
    let mut stops = vec![0.0, 1.0];
    let own = bounds(ends.into_iter());
    let near: Vec<&Vec<Vec2>> = (rings.iter())
        .filter(|(_, reach)| !apart(own, *reach, -slack))
        .map(|(ring, _)| *ring)
        .filter(|ring| {
            // Those with a corner on each side, or whose sides the stroke goes along.
            let on = |v: Vec2| cross(way, v - a) / long;
            let (low, high) = ring
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| {
                    (m.0.min(on(*p)), m.1.max(on(*p)))
                });
            low < slack && high > -slack
        })
        .collect();
    for ring in &near {
        for (i, p) in ring.iter().enumerate() {
            let side = ring[(i + 1) % ring.len()] - *p;
            let across = cross(way, side);
            if across.abs() <= PARAMETER_TOLERANCE * long * side.length() {
                continue;
            }
            let (t, u) = (cross(*p - a, side) / across, cross(*p - a, way) / across);
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&t) {
                stops.push(t);
            }
        }
    }
    stops.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64, usize)> = Vec::new();
    for ends in stops.windows(2) {
        if (ends[1] - ends[0]) * long <= slack {
            continue;
        }
        let middle = a + way * ((ends[0] + ends[1]) / 2.0);
        let count = near
            .iter()
            .filter(|ring| inside(ring, middle, slack))
            .count();
        match out.last_mut() {
            Some(last) if last.2 == count => last.1 = ends[1],
            _ => out.push((ends[0], ends[1], count)),
        }
    }
    out
}

/// Whether `p` is inside the ring and not on it.
fn inside(ring: &[Vec2], p: Vec2, slack: f64) -> bool {
    let mut within = false;
    for (i, a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let (side, long) = (b - *a, a.distance(b));
        if long > slack {
            let along = crate::dot(p - *a, side) / long;
            let away = cross(side, p - *a).abs() / long;
            if away <= slack && (-slack..=long + slack).contains(&along) {
                return false;
            }
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            within = !within;
        }
    }
    within
}

/// The straight parts of a stroke between the creases of the pattern.
fn between_creases(pattern: &Pattern, a: Vec2, b: Vec2, slack: f64) -> Vec<(Vec2, Vec2)> {
    let (way, long) = (b - a, a.distance(b));
    let mut stops = vec![0.0, 1.0];
    for edge in &pattern.edges {
        let [p, q] = edge.ends.map(|i| pattern.corners[i]);
        let across = cross(way, q - p);
        if across.abs() <= PARAMETER_TOLERANCE * long * p.distance(q) {
            continue;
        }
        let (t, u) = (cross(p - a, q - p) / across, cross(p - a, way) / across);
        if (0.0..=1.0).contains(&t) && (-slack..=1.0 + slack).contains(&u) {
            stops.push(t);
        }
    }
    stops.sort_by(f64::total_cmp);
    let at = |t: f64| if t == 1.0 { b } else { a + way * t };
    stops
        .windows(2)
        .filter(|ends| (ends[1] - ends[0]) * long > slack)
        .map(|ends| (at(ends[0]), at(ends[1])))
        .collect()
}

/// Adds a piece of a stroke to flat runs, on from the last one if it ends where this begins.
fn lengthen(run: &mut Vec<f64>, a: Vec2, b: Vec2, slack: f64) {
    let goes_on = matches!(run[..], [.., x, y] if Vec2::new(x, y).distance(a) <= slack);
    if !goes_on {
        if !run.is_empty() {
            run.extend([f64::NAN, f64::NAN]);
        }
        run.extend([a.x, a.y]);
    }
    run.extend([b.x, b.y]);
}

impl Laid {
    fn ranks(&self) -> Vec<usize> {
        let mut out = vec![0; self.order.len()];
        for (rank, face) in self.order.iter().enumerate() {
            out[*face] = rank;
        }
        out
    }

    fn seen_above(&self) -> Vec<Vec<Vec2>> {
        let flat = |ring: &Vec<Vec3>| ring.iter().map(|p| Vec2::new(p.x, p.y)).collect();
        self.rings.iter().map(flat).collect()
    }

    /// The highest of the faces that the place `p` of the sheet is on.
    fn top_at(&self, ranks: &[usize], p: Vec2, slack: f64) -> Option<usize> {
        self.faces_at(p, slack)
            .into_iter()
            .max_by_key(|f| ranks[*f])
    }

    /// Where the place `p` of the sheet has come to, seen from above.
    pub fn carried(&self, p: Vec2) -> Option<Vec2> {
        let face = self.top_at(&self.ranks(), p, PARAMETER_TOLERANCE * self.reach)?;
        let at = self.lay(face, p);
        Some(Vec2::new(at.x, at.y))
    }

    /// The place of the sheet that is seen at `p` from above.
    pub fn beneath(&self, p: Vec2) -> Option<Vec2> {
        self.order.iter().rev().find_map(|face| {
            let own = self.pieces.iter().filter(|piece| piece.face == *face);
            own.filter_map(|piece| {
                let seen = piece.seen_above();
                let whole = cross(seen[1] - seen[0], seen[2] - seen[0]);
                let k = shares(seen, p);
                let on = whole != 0.0 && k.iter().all(|k| *k >= -PARAMETER_TOLERANCE);
                on.then(|| (0..3).fold(Vec2::ZERO, |sum, i| sum + piece.on[i] * k[i]))
            })
            .next()
        })
    }

    /// The place of the sheet that a ray in space meets first.
    pub fn met(&self, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        let mut best: Option<(f64, Vec2)> = None;
        for piece in &self.pieces {
            let up = self.raised(piece.face);
            let [a, b, c] = piece.at.map(|p| p.add(up));
            let (u, v) = (b.sub(a), c.sub(a));
            let up = u.cross(v);
            let t = a.sub(origin).dot(up) / direction.dot(up);
            if !t.is_finite() || best.is_some_and(|(other, _)| t >= other) {
                continue;
            }
            let p = origin.add(direction.scale(t)).sub(a);
            let whole = up.dot(up);
            let (j, k) = (p.cross(v).dot(up) / whole, u.cross(p).dot(up) / whole);
            if [1.0 - j - k, j, k]
                .iter()
                .all(|k| *k >= -PARAMETER_TOLERANCE)
            {
                let on = piece.on[0] * (1.0 - j - k) + piece.on[1] * j + piece.on[2] * k;
                best = Some((t, on));
            }
        }
        best.map(|(_, p)| p)
    }

    /// How far the face is raised so that layers which lie on each other can be told apart.
    fn raised(&self, face: usize) -> Vec3 {
        self.raise[face]
    }
}

/// How thick a layer is drawn, as a share of the size of the sheet, when `most` others lie under the highest one.
pub(crate) fn thickness(most: usize) -> f64 {
    THICKNESS.min(STACK / most.max(1) as f64)
}

/// How far each face is raised that lies on so many others, on the way to `share`.
pub(crate) fn raise(levels: &[usize], share: f64, reach: f64) -> Vec<f64> {
    let most = levels.iter().copied().max().unwrap_or(0);
    let part = ((share - APART) / (1.0 - APART)).clamp(0.0, 1.0);
    let layer = thickness(most) * reach * part;
    levels.iter().map(|level| layer * *level as f64).collect()
}

/// The area vector of a ring in space, along its normal.
fn normal(ring: &[Vec3]) -> Vec3 {
    let first = ring.first().copied().unwrap_or(Vec3::new(0.0, 0.0, 0.0));
    ring.windows(2).fold(Vec3::new(0.0, 0.0, 0.0), |sum, pair| {
        sum.add(pair[0].sub(first).cross(pair[1].sub(first)))
    })
}

impl Construction {
    /// What is drawn on the flat sheet. A line with folded parts is a crease, and ends with the paper.
    pub(crate) fn drawn_on_paper(&self) -> Vec<Drawn<'_>> {
        let mut out = Vec::new();
        for (id, run) in self.paper_outlines() {
            let Some(object) = self.get(id).filter(|o| o.folds.is_empty()) else {
                continue;
            };
            let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            out.push(Drawn {
                object,
                way: None,
                runs: points
                    .split(|p| !p.is_valid())
                    .filter(|run| run.len() > 1)
                    .map(<[Vec2]>::to_vec)
                    .collect(),
            });
        }
        let mut edges: Vec<Drawn> = Vec::new();
        for (id, ends) in self.cuts().edges {
            match edges.last_mut().filter(|d| d.object.id == id) {
                Some(cut) => cut.runs.push(ends.to_vec()),
                None => edges.extend(self.get(id).map(|object| Drawn {
                    object,
                    way: None,
                    runs: vec![ends.to_vec()],
                })),
            }
        }
        out.extend(edges);
        for (id, parts) in self.crease_parts() {
            let Some(object) = self.get(id) else {
                continue;
            };
            for way in [None, Some(FoldWay::Mountain), Some(FoldWay::Valley)] {
                let own = parts.iter().filter(|p| p.way == way);
                let runs: Vec<Vec<Vec2>> = own.map(|p| p.ends.to_vec()).collect();
                if !runs.is_empty() {
                    out.push(Drawn { object, way, runs });
                }
            }
        }
        out
    }

    /// Whether something drawn on the sheet is seen on its back as well.
    pub(crate) fn is_crease(object: &GeometryObject) -> bool {
        object.kind.is_paper()
            || matches!(
                object.kind,
                ObjectKind::Fold { .. }
                    | ObjectKind::FoldLayer { .. }
                    | ObjectKind::Completion { .. }
                    | ObjectKind::Repeat { .. }
                    | ObjectKind::Cut { .. }
            )
            || !object.folds.is_empty()
    }

    /// The folded sheet and what is on it as they are seen from above.
    pub fn laid_view(&self, laid: &Laid) -> FoldedView {
        self.laid_view_without(laid, &[])
    }

    /// The same but for the strokes of some objects, which are not shown: finding what paper hides of a stroke takes the most.
    /// They still hide what goes along them in a lower layer, as an edge of the paper under a fold; of what lies under paper
    /// there is less then.
    pub fn laid_view_without(&self, laid: &Laid, unseen: &[ObjectId]) -> FoldedView {
        let Some(sheet) = self.paper_sheet() else {
            return FoldedView::default();
        };
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let (ranks, rings) = (laid.ranks(), laid.seen_above());
        let light = LIGHT.normalized().unwrap_or(LIGHT);
        let mut out = FoldedView::default();
        let on_sheet = self.on_sheet(laid);
        for face in &laid.order {
            let up = normal(&laid.rings[*face]);
            let back = up.z < 0.0;
            let seen = up.scale(if back { -1.0 } else { 1.0 }).normalized();
            out.faces.push(Face {
                ring: rings[*face].clone(),
                back,
                other: on_sheet.other[*face],
                shade: seen.map_or(0.0, |n| (n.dot(light) - light.z).clamp(-1.0, 1.0)),
            });
        }
        let back = |face: Option<usize>| face.is_some_and(|f| out.faces[ranks[f]].back);
        let stack: Vec<(&Vec<Vec2>, [f64; 4])> = (laid.order.iter())
            .map(|f| (&rings[*f], bounds(rings[*f].iter().copied())))
            .collect();
        let above = |face: Option<usize>| &stack[face.map_or(0, |f| ranks[f] + 1)..];
        let seen = |spot: Spot| {
            let p = laid.at(spot);
            Vec2::new(p.x, p.y)
        };
        /// What is seen of a stroke in one go: which it is, how high its layer is, whether paper is over it, and its ends.
        struct Part {
            of: usize,
            rank: usize,
            under: usize,
            ends: [Vec2; 2],
        }
        let mut parts: Vec<Part> = Vec::new();
        // Along the edge of the layers over it a stroke is hidden by theirs, or it would be seen between the dashes.
        let mut over: Vec<(usize, [Vec2; 2])> = Vec::new();
        for (of, (object, _, bits)) in on_sheet.strokes.iter().enumerate() {
            let unseen = unseen.contains(&self.objects[*object].id);
            let shown_behind = Self::is_crease(&self.objects[*object]);
            for bit in bits {
                let top = top(&bit.on, &ranks);
                let face = top.map(|(face, _)| face);
                let ends = top.map_or(bit.ends, |(_, spots)| spots.map(seen));
                if ends[0].distance(ends[1]) <= slack {
                    continue;
                }
                let rank = face.map_or(0, |f| ranks[f] + 1);
                let faint = usize::from(back(face) && !shown_behind);
                if unseen {
                    over.extend((faint == 0).then_some((rank, ends)));
                    continue;
                }
                for (from, to, layers) in hidden(ends, above(face), slack) {
                    // Through more than one layer nothing is seen.
                    if layers + faint < 2 {
                        let at = |t: f64| ends[0] + (ends[1] - ends[0]) * t;
                        parts.push(Part {
                            of,
                            rank,
                            under: layers + faint,
                            ends: [at(from), at(to)],
                        });
                    }
                }
            }
        }
        let open = parts.iter().filter(|p| p.under == 0);
        over.extend(open.map(|p| (p.rank, p.ends)));
        over.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
        let mut parts = parts.into_iter().peekable();
        let (mut strokes, mut creases) = (Vec::new(), Vec::new());
        for (of, (object, way, _)) in on_sheet.strokes.iter().enumerate() {
            let mut runs = [Vec::new(), Vec::new()];
            while let Some(part) = parts.next_if(|part| part.of == of) {
                let higher = (over.iter().take_while(|(rank, _)| *rank > part.rank)).map(|o| o.1);
                for [a, b] in uncovered(part.ends, higher, slack) {
                    lengthen(&mut runs[part.under], a, b, slack);
                }
            }
            for (under, run) in runs.into_iter().enumerate().filter(|(_, r)| !r.is_empty()) {
                let seen: Seen<Vec<f64>> = (self.objects[*object].id, under == 1, run);
                match way {
                    Some(way) => creases.push((*way, seen)),
                    None => strokes.push(seen),
                }
            }
        }
        (out.strokes, out.creases) = (strokes, creases);
        out.fills = (on_sheet.fills.iter())
            .map(|(object, face, part)| {
                let part = part.iter().map(|spot| seen(*spot)).collect();
                let inside = (self.objects[*object].id, back(Some(*face)), part);
                (ranks[*face], inside)
            })
            .collect();
        // The points nothing lies over, with how high their layers are.
        let mut open: Vec<(usize, usize, Vec2)> = Vec::new();
        for (object, p, on) in &on_sheet.points {
            let (object, top) = (&self.objects[*object], top(on, &ranks));
            let face = top.map(|(face, _)| face);
            let place = top.map_or(*p, |(_, spot)| seen(spot));
            let covered = (above(face).iter()).any(|(ring, _)| inside(ring, place, slack));
            let faint = back(face) && !Self::is_crease(object);
            if !(covered || faint || object.hidden) {
                open.push((out.points.len(), face.map_or(0, |f| ranks[f]), place));
            }
            out.points.push((object.id, covered || faint, place));
        }
        // Of points that have come to lie on each other, as corners do, the highest is seen.
        open.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
        for (i, a) in open.iter().enumerate() {
            let near = |b: &&(usize, usize, Vec2)| b.2.x - a.2.x <= slack;
            for b in open[i + 1..].iter().take_while(near) {
                if a.1 != b.1 && a.2.distance(b.2) <= slack {
                    out.points[if a.1 < b.1 { a.0 } else { b.0 }].1 = true;
                }
            }
        }
        out.points.sort_by_key(|(id, ..)| *id);
        out
    }

    /// What is drawn on the paper, out of `laid` as long as the drawing is the same.
    fn on_sheet(&self, laid: &Laid) -> Rc<OnSheet> {
        let mut known = laid.drawn.borrow_mut();
        if let Some(known) = known.as_ref().filter(|known| known.of == *self) {
            return known.clone();
        }
        known.insert(Rc::new(self.put_on(laid))).clone()
    }

    fn put_on(&self, laid: &Laid) -> OnSheet {
        let slack = PARAMETER_TOLERANCE * laid.reach;
        let sheet = self.paper_sheet().filter(|_| self.is_cut());
        // What was on a part that is gone.
        let gone = |p: Vec2| (sheet.as_ref()).is_some_and(|sheet| sheet.holds(p));
        let index: HashMap<ObjectId, usize> = (self.objects.iter().enumerate())
            .map(|(i, object)| (object.id, i))
            .collect();
        let bit = |(a, b): (Vec2, Vec2)| {
            let middle = (a + b) * 0.5;
            let on: On<[Spot; 2]> = (laid.faces_at(middle, slack).into_iter())
                .filter_map(|face| Some((face, [laid.spot(face, a)?, laid.spot(face, b)?])))
                .collect();
            (!on.is_empty() || !gone(middle)).then_some(Bit { ends: [a, b], on })
        };
        let bits = |drawn: &Drawn| {
            let pairs = drawn.runs.iter().flat_map(|run| run.windows(2));
            pairs
                .filter(|pair| pair[0].distance(pair[1]) > slack)
                .flat_map(|pair| between_creases(&laid.pattern, pair[0], pair[1], slack))
                .filter_map(bit)
                .collect()
        };
        let strokes = (self.drawn_on_paper().iter())
            .map(|drawn| (index[&drawn.object.id], drawn.way, bits(drawn)))
            .collect();
        let filled = |i: usize| {
            matches!(
                self.objects[i].kind,
                ObjectKind::Polygon { .. } | ObjectKind::Sector { .. }
            )
        };
        let outlines: HashMap<ObjectId, Vec<f64>> = self.paper_outlines().into_iter().collect();
        let mut fills = Vec::new();
        for i in (0..self.objects.len()).filter(|i| filled(*i)) {
            let Some(run) = outlines.get(&self.objects[i].id) else {
                continue;
            };
            let ring: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            if !ring.iter().all(|p| p.is_valid()) {
                continue;
            }
            for piece in &laid.pieces {
                let part: Vec<Spot> = (part_on(&ring, piece.on).into_iter())
                    .filter_map(|p| laid.spot(piece.face, p))
                    .collect();
                if part.len() > 2 {
                    fills.push((i, piece.face, part));
                }
            }
        }
        let positions = self.positions();
        let points = (self.objects.iter().enumerate())
            .filter_map(|(i, object)| {
                let p = *positions.get(&object.id)?;
                let on: On<Spot> = (laid.faces_at(p, slack).into_iter())
                    .filter_map(|face| Some((face, laid.spot(face, p)?)))
                    .collect();
                (!on.is_empty() || !gone(p)).then_some((i, p, on))
            })
            .collect();
        OnSheet {
            of: self.clone(),
            strokes,
            fills,
            points,
            other: laid.pattern.colours(laid.pattern.base()).0,
        }
    }

    /// The folded sheet and what is on it as 3D items.
    pub fn laid_items(&self, laid: &Laid) -> Vec<Item> {
        let Some(sheet) = self.paper_sheet() else {
            return Vec::new();
        };
        let slack = PARAMETER_TOLERANCE * sheet.reach();
        let (ranks, on_sheet) = (laid.ranks(), self.on_sheet(laid));
        let mut out = Vec::new();
        for (face, ring) in laid.pattern.faces.iter().enumerate() {
            let label = if on_sheet.other[face] {
                "paper other"
            } else {
                "paper"
            };
            let up = laid.raised(face);
            let flat: Vec<Vec2> = ring.iter().map(|i| laid.pattern.corners[*i]).collect();
            let rings: Vec<Vec<Vec3>> = if is_convex(&flat) {
                vec![laid.rings[face].clone()]
            } else {
                let own = laid.pieces.iter().filter(|piece| piece.face == face);
                own.map(|piece| piece.at.to_vec()).collect()
            };
            out.extend(rings.into_iter().map(|ring| Item {
                id: None,
                label: Some(label.into()),
                hidden: false,
                color: None,
                opacity: 1.0,
                detail: 0,
                kind: ItemKind::Polygon {
                    ring: ring.into_iter().map(|p| p.add(up)).collect(),
                },
            }));
        }
        // The edges of the faces, for paper that is shown without its creases.
        let edges = laid.rings.iter().enumerate().map(|(face, ring)| {
            let up = laid.raised(face);
            ring.iter().chain(ring.first()).map(|p| p.add(up)).collect()
        });
        out.push(Item::polyline(Some("edge".into()), edges.collect()));
        let beside = |p: Vec2| Vec3::new(p.x, p.y, laid.lift);
        for (object, way, bits) in &on_sheet.strokes {
            let object = &self.objects[*object];
            if object.hidden {
                continue;
            }
            let mut runs: Vec<Vec<Vec3>> = Vec::new();
            for bit in bits {
                let ends = match top(&bit.on, &ranks) {
                    Some((face, spots)) => spots.map(|p| laid.at(p).add(laid.raised(face))),
                    None => bit.ends.map(beside),
                };
                match runs.last_mut() {
                    Some(run) if run.last().is_some_and(|p| p.sub(ends[0]).length() <= slack) => {
                        run.push(ends[1]);
                    }
                    _ => runs.push(ends.to_vec()),
                }
            }
            if !runs.is_empty() {
                out.push(stroke_item(object, *way, runs));
            }
        }
        for (object, p, on) in &on_sheet.points {
            let object = &self.objects[*object];
            if !object.hidden {
                let at = top(on, &ranks).map_or(beside(*p), |(face, spot)| {
                    laid.at(spot).add(laid.raised(face))
                });
                out.push(point_item(object, at));
            }
        }
        out
    }

    /// Every part of a line that is folded, on the sheet as it lies flat, as far as that has not been cut off.
    pub fn folded_parts(&self) -> Vec<(ObjectId, Option<FoldWay>, Vec<[Vec2; 2]>)> {
        let cuts = self.cuts();
        let slack = (self.paper_sheet()).map_or(0.0, |sheet| PARAMETER_TOLERANCE * sheet.reach());
        let parts = self.crease_parts().into_iter();
        parts
            .flat_map(|(id, parts)| {
                [None, Some(FoldWay::Mountain), Some(FoldWay::Valley)].map(|way| {
                    let own = parts.iter().filter(|p| p.way == way);
                    let left = own.flat_map(|p| Self::left_of(&cuts, p.ends, slack));
                    (id, way, left.collect::<Vec<_>>())
                })
            })
            .filter(|(.., ends)| !ends.is_empty())
            .collect()
    }
}

/// A stroke on the paper as a 3D item; a part that is folded for good is told by its label.
pub(crate) fn stroke_item(
    object: &GeometryObject,
    way: Option<FoldWay>,
    runs: Vec<Vec<Vec3>>,
) -> Item {
    let style = object.style.as_ref();
    let mut item = Item::polyline(way.map(|way| way.name().to_string()), runs);
    item.id = Some(object.id.0);
    item.color = style.and_then(|s| s.color.clone());
    item.opacity = style.and_then(|s| s.opacity).unwrap_or(1.0);
    item
}

pub(crate) fn point_item(object: &GeometryObject, at: Vec3) -> Item {
    let name = (object.label.clone()).unwrap_or_else(|| format!("P{}", object.id.0));
    let mut point = Item::point(Some(name), at);
    point.id = Some(object.id.0);
    point.color = object.style.as_ref().and_then(|s| s.color.clone());
    point
}

fn is_convex(ring: &[Vec2]) -> bool {
    (0..ring.len()).all(|i| {
        let [a, b, c] = [0, 1, 2].map(|k| ring[(i + k) % ring.len()]);
        cross(b - a, c - b) >= -PARAMETER_TOLERANCE * a.distance(b) * b.distance(c)
    })
}

/// The part of a ring that is on a triangle, which goes anticlockwise.
fn part_on(ring: &[Vec2], triangle: [Vec2; 3]) -> Vec<Vec2> {
    let mut ring = ring.to_vec();
    for i in 0..3 {
        let (p, q) = (triangle[i], triangle[(i + 1) % 3]);
        let side = |v: Vec2| cross(q - p, v - p);
        let mut next = Vec::with_capacity(ring.len() + 2);
        for (j, a) in ring.iter().enumerate() {
            let b = ring[(j + 1) % ring.len()];
            let (from, to) = (side(*a), side(b));
            if from >= 0.0 {
                next.push(*a);
            }
            if from * to < 0.0 {
                next.push(*a + (b - *a) * (from / (from - to)));
            }
        }
        ring = next;
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulate::Simulation;
    use FoldWay::{Mountain, Valley};

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The square sheet with creases across it, `x = c` or `y = c`, folded one way each.
    fn across(lines: &[(char, f64, FoldWay)]) -> Construction {
        let mut c = Construction::new_origami();
        for (axis, value, way) in lines {
            let line = c.add_formula(&format!("{axis} = {value}")).unwrap();
            c.fold_line(line, Some(*way)).unwrap();
        }
        c
    }

    fn laid(c: &Construction, share: f64) -> Rc<Laid> {
        let mut kept: Option<Simulation> = None;
        c.folded_all(&mut kept, share, false).unwrap()
    }

    #[test]
    fn what_was_worked_out_goes_when_the_drawing_changes() {
        let mut c = across(&[('x', -2.0, Valley), ('x', 1.0, Mountain)]);
        let a = c.add_point(at(-3.0, 0.5)).unwrap();
        let b = c.add_point(at(0.5, 2.5)).unwrap();
        let e = c.add_point(at(3.0, -1.5)).unwrap();
        let mut kept: Option<Simulation> = None;
        let mut same = |c: &Construction| {
            for (share, faces) in [(0.0, true), (0.4, false), (0.4, true), (1.0, false)] {
                let known = c.folded_all(&mut kept, share, faces).unwrap();
                let new = c.folded_all(&mut None, share, faces).unwrap();
                assert_eq!(known.rings, new.rings);
                let views = [&known, &new].map(|laid| format!("{:?}", c.laid_view(laid)));
                assert_eq!(views[0], views[1]);
                assert_eq!(c.laid_items(&known), c.laid_items(&new));
            }
        };
        same(&c);
        let s = c.add_segment(a, b).unwrap();
        same(&c);
        c.add_polygon(&[a, b, e]).unwrap();
        same(&c);
        c.move_point(b, at(-0.5, -2.5)).unwrap();
        same(&c);
        c.fold_line(s, Some(Mountain)).unwrap();
        same(&c);
        c.fold_line(s, None).unwrap();
        same(&c);
        c.remove_object(e).unwrap();
        same(&c);
    }

    #[test]
    fn strokes_that_are_not_shown_are_left_out_and_nothing_else() {
        // The left side comes to lie along the crease at x = -1, in a lower layer.
        let mut c = across(&[('x', -2.5, Valley), ('x', -1.0, Valley)]);
        let a = c.add_point(at(-3.0, 0.5)).unwrap();
        let b = c.add_point(at(3.0, 2.5)).unwrap();
        c.add_segment(a, b).unwrap();
        let creases: Vec<ObjectId> = (c.objects.iter())
            .filter(|o| !o.folds.is_empty())
            .map(|o| o.id)
            .collect();
        let ids = |view: &FoldedView| -> Vec<ObjectId> {
            view.creases.iter().map(|(_, (id, ..))| *id).collect()
        };
        let rest = |view: &FoldedView| {
            let seen: Vec<_> = view.strokes.iter().filter(|(_, under, _)| !under).collect();
            format!("{seen:?} {:?} {:?}", view.points, view.faces)
        };
        for share in [0.0, 0.3, 0.6, 1.0] {
            let laid = laid(&c, share);
            let (all, one) = (
                c.laid_view(&laid),
                c.laid_view_without(&laid, &creases[..1]),
            );
            assert!(ids(&all).contains(&creases[0]) && ids(&all).contains(&creases[1]));
            assert!(!ids(&one).contains(&creases[0]) && ids(&one).contains(&creases[1]));
            assert_eq!(rest(&all), rest(&one));
            let none = c.laid_view_without(&laid, &creases);
            assert!(none.creases.is_empty());
            assert_eq!(rest(&all), rest(&none));
        }
    }

    fn length(run: &[f64]) -> f64 {
        let points: Vec<Vec2> = run.chunks(2).map(|p| at(p[0], p[1])).collect();
        let sides = points.windows(2).map(|p| p[0].distance(p[1]));
        sides.filter(|d| d.is_finite()).sum()
    }

    #[test]
    fn a_letter_fold_hides_what_lies_under_it() {
        // The left quarter goes over, then the right one over both.
        let mut c = across(&[('x', -2.0, Valley), ('x', 1.0, Valley)]);
        let a = c.add_point(at(-1.5, 0.5)).unwrap();
        let b = c.add_point(at(0.5, 0.5)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        let open = c.laid_view(&laid(&c, 0.0));
        assert_eq!(open.faces.len(), 3);
        assert!(open.faces.iter().all(|f| !f.back && f.shade.abs() < 1e-9));
        let shut = laid(&c, 1.0);
        let view = c.laid_view(&shut);
        assert_eq!(view.faces.iter().filter(|f| f.back).count(), 2);
        // The middle part is 3 wide; from the left 2 of it are covered, from the right all of it, so the segment is under
        // one layer or two, and nowhere on top.
        let of = |under: bool| {
            let found = view
                .strokes
                .iter()
                .find(|(id, u, _)| *id == s && *u == under);
            found.map_or(0.0, |(.., run)| length(run))
        };
        assert!(
            of(false) < 1e-9 && (of(true) - 0.5).abs() < 1e-6,
            "{} {}",
            of(false),
            of(true)
        );
        assert!(view.points.iter().find(|p| p.0 == a).unwrap().1);
        // What is seen from above is found again on the sheet: at 0 the back of the right part.
        assert!(shut.beneath(at(0.0, 1.0)).unwrap().distance(at(2.0, 1.0)) < 1e-6);
        let ray = (Vec3::new(0.0, 1.0, 50.0), Vec3::new(0.0, 0.0, -1.0));
        assert!(shut.met(ray.0, ray.1).unwrap().distance(at(2.0, 1.0)) < 1e-6);
        assert!(shut.beneath(at(3.0, 1.0)).is_none());
        assert!(shut.carried(at(2.0, 1.0)).unwrap().distance(at(0.0, 1.0)) < 1e-6);
        // The two parts that are turned over have the second colour, folded or not.
        for view in [&open, &view] {
            assert_eq!(view.faces.iter().filter(|f| f.other).count(), 2);
        }
        assert!(view.faces.iter().all(|f| f.other == f.back));
    }

    #[test]
    fn unfolded_all_of_the_figure_is_where_it_is_drawn() {
        let mut c = across(&[('x', -2.0, Valley), ('y', 1.0, Mountain)]);
        let a = c.add_point(at(-3.5, -2.5)).unwrap();
        let b = c.add_point(at(3.5, 2.5)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        let ring = c.add_circle(b, a);
        assert!(ring.is_ok());
        let view = c.laid_view(&laid(&c, 0.0));
        let stroke = view.strokes.iter().find(|(id, ..)| *id == s).unwrap();
        assert!(!stroke.1 && (length(&stroke.2) - at(7.0, 5.0).length()).abs() < 1e-6);
        assert!(view.strokes.iter().all(|(_, under, _)| !under));
        assert!(view
            .points
            .iter()
            .all(|(id, under, p)| { !under && p.distance(c.point_position(*id).unwrap()) < 1e-9 }));
        // Both creases, each in its own way over the whole sheet.
        for way in [Mountain, Valley] {
            let long: f64 = (view.creases.iter())
                .filter(|(w, _)| *w == way)
                .map(|(_, (.., run))| length(run))
                .sum();
            assert!((long - 8.0).abs() < 1e-6, "{way:?} {long}");
        }
        // In 3D there are as many faces, every one of them flat on the table.
        let items = c.laid_items(&laid(&c, 0.0));
        let faces =
            |label: &str| (items.iter().filter(|i| i.label.as_deref() == Some(label))).count();
        assert_eq!((faces("paper"), faces("paper other")), (2, 2));
    }

    #[test]
    fn folding_twice_across_makes_four_layers() {
        let mut c = Construction::new_origami();
        // Folded in half and in half again: the second crease is a mountain beyond the first one.
        let v = c.add_formula("x = 0").unwrap();
        let h = c.add_formula("y = 0").unwrap();
        c.fold_part(v, at(0.0, 1.0), Some(Valley)).unwrap();
        c.fold_part(h, at(-1.0, 0.0), Some(Valley)).unwrap();
        c.fold_part(v, at(0.0, -1.0), Some(Valley)).unwrap();
        c.fold_part(h, at(1.0, 0.0), Some(Mountain)).unwrap();
        let shut = laid(&c, 1.0);
        let layer = thickness(3) * shut.reach;
        let levels = shut.raise.iter().map(|up| (up.z / layer).round());
        let mut levels: Vec<f64> = levels.collect();
        levels.sort_unstable_by(f64::total_cmp);
        assert_eq!(levels, [0.0, 1.0, 2.0, 3.0]);
        let view = c.laid_view(&shut);
        for face in &view.faces {
            assert!((crate::norm::polygon_area(&face.ring) - 16.0).abs() < 1e-6);
        }
    }
}
