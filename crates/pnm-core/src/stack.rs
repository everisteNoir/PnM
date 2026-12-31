//! Paper that stays folded: the layers left by folds that are made one after another, each through what the ones before it
//! put on top of each other.
//!
//! A layer is a part of the sheet with the motion that brings it to its place, a product of reflections, so everything here is
//! exact. The layers are kept from the lowest to the highest. A fold cuts those it goes through, turns the parts beyond the
//! crease over and puts them back in the opposite order, on top of all the others or beneath them. Regions and layers of
//! this kind are how Origamio by Hannes Gao (MIT licence) holds folded paper as well; the code is written anew.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use crate::origami::{no_longer, Crease, FoldCondition, Sheet};
use crate::pattern::{FoldWay, FoldedPart, Pattern};
use crate::simulate::{cut_up, Laid, Piece};
use crate::space::Vec3;
use crate::{
    cross, curve_of, dot, Construction, Curve, Figure, GeometryError, ObjectId, ObjectKind, Vec2,
    PARAMETER_TOLERANCE,
};

/// The most layers a sheet can have.
pub const MAX_LAYERS: usize = 256;
/// How many folds can be kept at once: each takes a bit of the number of a layer.
pub const MAX_KEPT: usize = 24;

/// How the paper stays folded after a fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    /// A valley brings the moving part over the rest, a mountain beneath it.
    pub way: FoldWay,
    /// How many layers move, from the top for a valley and from the bottom for a mountain; all of them without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<u8>,
    /// Whether the part on the other side of the crease moves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub other: bool,
}

impl Keep {
    /// A fold through all layers that is opened again.
    pub const THROUGH: Self = Self {
        way: FoldWay::Valley,
        layers: None,
        other: false,
    };
}

/// What belongs to a fold that is made on folded paper or stays folded, beside its conditions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folded {
    /// The kept folds that the paper lay in, the oldest first: the conditions hold on the paper as they left it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<ObjectId>,
    /// The layer that has this crease; the same fold in other layers is a [`ObjectKind::FoldLayer`] each.
    #[serde(default)]
    pub layer: u32,
    /// The layer in which each line of the conditions is meant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<(ObjectId, u32)>,
    /// How the paper stays folded after it; without it only the creases are left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<Keep>,
}

/// Brings `p` of the sheet to `at + x p.x + y p.y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    at: Vec2,
    x: Vec2,
    y: Vec2,
}

impl Motion {
    const REST: Self = Self {
        at: Vec2::ZERO,
        x: Vec2::new(1.0, 0.0),
        y: Vec2::new(0.0, 1.0),
    };

    pub fn go(&self, p: Vec2) -> Vec2 {
        self.at + self.x * p.x + self.y * p.y
    }

    /// The place of the sheet that has come to `p`.
    pub fn back(&self, p: Vec2) -> Vec2 {
        let v = p - self.at;
        Vec2::new(dot(self.x, v), dot(self.y, v))
    }

    fn mirrored(&self, crease: &Crease) -> Self {
        let zero = crease.image(self.at);
        Self {
            at: zero,
            x: crease.image(self.at + self.x) - zero,
            y: crease.image(self.at + self.y) - zero,
        }
    }

    /// Whether the back of the paper is up.
    pub fn is_turned(&self) -> bool {
        cross(self.x, self.y) < 0.0
    }
}

/// A part of the sheet that has not been cut by a fold.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// A bit for each kept fold, the first one lowest: whether it moved this part. No two layers of a sheet have the same.
    pub key: u32,
    /// Its outline on the sheet, anticlockwise.
    pub ring: Vec<Vec2>,
    pub motion: Motion,
}

/// The crease that a fold leaves in one of the layers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The number of the layer before the fold.
    pub key: u32,
    /// On the sheet.
    pub ends: [Vec2; 2],
    /// As it is seen on the front of the sheet.
    pub way: FoldWay,
}

/// A sheet of paper folded flat, its layers from the lowest to the highest.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    pub layers: Vec<Layer>,
    reach: f64,
    /// The radius of a round sheet, and how near to the middle its drawn rim comes.
    round: Option<(f64, f64)>,
}

/// The paper after a fold.
#[derive(Debug, Clone)]
pub(crate) struct After {
    pub stack: Stack,
    /// The creases that the fold left, on the sheet.
    pub marks: Vec<Mark>,
}

/// The part of a ring on the side of the crease that `sign` says.
pub(crate) fn beyond(
    ring: &[Vec2],
    side: impl Fn(Vec2) -> f64,
    sign: f64,
    slack: f64,
) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(ring.len() + 1);
    // A corner that is almost on the crease is on it.
    let far = |p: Vec2| {
        let d = sign * side(p);
        if d.abs() <= slack {
            0.0
        } else {
            d
        }
    };
    for (i, p) in ring.iter().enumerate() {
        let q = ring[(i + 1) % ring.len()];
        let (a, b) = (far(*p), far(q));
        if a >= 0.0 {
            out.push(*p);
        }
        if a * b < 0.0 {
            out.push(*p + (q - *p) * (a / (a - b)));
        }
    }
    let wide = ring.iter().any(|p| far(*p) > 0.0);
    if wide && out.len() > 2 {
        out
    } else {
        Vec::new()
    }
}

impl Stack {
    pub fn flat(sheet: &Sheet) -> Self {
        Self {
            layers: vec![Layer {
                key: 0,
                ring: sheet.outline.clone(),
                motion: Motion::REST,
            }],
            reach: sheet.reach(),
            round: (sheet.round).map(|r| (r, r * (PI / sheet.outline.len() as f64).cos())),
        }
    }

    /// Where a place of the sheet has come to. Beside flat paper it is where it was.
    pub fn place(&self, p: Vec2) -> Option<Vec2> {
        match &self.layers[..] {
            [only] => Some(only.motion.go(p)),
            _ => Some(self.of(p)?.motion.go(p)),
        }
    }

    pub fn layer(&self, key: u32) -> Option<&Layer> {
        self.layers.iter().find(|l| l.key == key)
    }

    pub(crate) fn slack(&self) -> f64 {
        PARAMETER_TOLERANCE * self.reach
    }

    /// The layers under a place, the highest first.
    pub fn at(&self, p: Vec2) -> impl Iterator<Item = &Layer> + '_ {
        (self.layers.iter().rev()).filter(move |l| self.holds(l, l.motion.back(p)))
    }

    /// The layer that a place of the sheet belongs to; along a crease either will do.
    pub fn of(&self, p: Vec2) -> Option<&Layer> {
        self.layers.iter().find(|l| self.holds(l, p))
    }

    pub(crate) fn holds(&self, layer: &Layer, p: Vec2) -> bool {
        let ring = &layer.ring;
        (0..ring.len()).all(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            cross(b - a, p - a) >= -self.slack() * a.distance(b)
        })
    }

    /// Between which parameters the line `origin + t direction` of the sheet runs in a layer.
    pub(crate) fn run(&self, layer: &Layer, origin: Vec2, direction: Vec2) -> Option<(f64, f64)> {
        let ring = &layer.ring;
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        for (i, a) in ring.iter().enumerate() {
            let side = ring[(i + 1) % ring.len()] - *a;
            let (away, turn) = (cross(side, origin - *a), cross(side, direction));
            // Inside is on the left of every side.
            if turn.abs() <= PARAMETER_TOLERANCE * side.length() * direction.length() {
                if away < -self.slack() * side.length() {
                    return None;
                }
            } else if turn > 0.0 {
                low = low.max(-away / turn);
            } else {
                high = high.min(-away / turn);
            }
        }
        ((high - low) * direction.length() > self.slack()).then_some((low, high))
    }

    /// How far a crease goes over the paper, as parameters along it from its foot; `None` when it cuts no layer.
    pub fn chord(&self, crease: &Crease) -> Option<(f64, f64)> {
        let (foot, along) = (crease.foot(Vec2::ZERO), crease.along());
        let runs = self.layers.iter().filter_map(|layer| {
            let sides = |sign: f64| {
                let far = |p: &Vec2| sign * crease.side(layer.motion.go(*p)) > self.slack();
                layer.ring.iter().any(far)
            };
            let (from, to) = (layer.motion.back(foot), layer.motion.back(foot + along));
            (sides(1.0) && sides(-1.0))
                .then(|| self.run(layer, from, to - from))
                .flatten()
        });
        runs.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// The crease with its normal to the part that turns: the one with the place `toward`, or else the smaller one.
    pub fn turning(&self, crease: Crease, toward: Option<Vec2>) -> Crease {
        let lies = (toward.map(|p| crease.side(p))).filter(|d| d.abs() > self.slack());
        let turns = lies.unwrap_or_else(|| {
            let area = |sign: f64| -> f64 {
                let parts = self.layers.iter().map(|layer| {
                    let side = |p: Vec2| crease.side(layer.motion.go(p));
                    beyond(&layer.ring, side, sign, self.slack())
                });
                parts
                    .map(|ring| crate::norm::polygon_area(&ring).abs())
                    .sum()
            };
            area(-1.0) - area(1.0)
        });
        if turns < 0.0 {
            crease.turned()
        } else {
            crease
        }
    }

    /// On how many others each layer lies, by its number.
    fn levels(&self) -> HashMap<u32, usize> {
        let placed: Vec<Vec<Vec2>> = (self.layers.iter())
            .map(|layer| {
                let ring = layer.ring.iter().map(|p| layer.motion.go(*p));
                if layer.motion.is_turned() {
                    ring.rev().collect()
                } else {
                    ring.collect()
                }
            })
            .collect();
        let over = |a: &[Vec2], b: &[Vec2]| {
            let mut left = a.to_vec();
            for (i, p) in b.iter().enumerate() {
                let side = b[(i + 1) % b.len()] - *p;
                let long = side.length();
                if long > self.slack() {
                    left = beyond(&left, |q| cross(side, q - *p) / long, 1.0, self.slack());
                }
            }
            crate::norm::polygon_area(&left).abs() > self.slack() * self.reach
        };
        let mut levels: Vec<usize> = Vec::with_capacity(placed.len());
        for (i, ring) in placed.iter().enumerate() {
            let under = (0..i).filter(|j| over(ring, &placed[*j]));
            levels.push(under.map(|j| levels[j] + 1).max().unwrap_or(0));
        }
        self.layers.iter().map(|l| l.key).zip(levels).collect()
    }

    /// The place on the rim of a round sheet instead of the one on its drawn outline, along the line to `from`.
    pub(crate) fn on_rim(&self, p: Vec2, from: Vec2) -> Vec2 {
        let Some((r, inner)) = self.round.filter(|(_, inner)| {
            p.length() >= inner * (1.0 - PARAMETER_TOLERANCE) && from.distance(p) > self.slack()
        }) else {
            return p;
        };
        debug_assert!(inner <= r);
        let way = (p - from) * (1.0 / from.distance(p));
        let ahead = dot(p, way);
        p + way * ((ahead * ahead + r * r - dot(p, p)).max(0.0).sqrt() - ahead)
    }

    /// The layers a fold moves, by their places in the stack.
    fn moved(&self, crease: &Crease, keep: &Keep) -> Vec<usize> {
        let beyond_it = |l: &Layer| {
            l.ring
                .iter()
                .any(|p| crease.side(l.motion.go(*p)) > self.slack())
        };
        let all = (self.layers.iter().enumerate()).filter(|(_, l)| beyond_it(l));
        let mut all: Vec<usize> = all.map(|(i, _)| i).collect();
        if let Some(n) = keep.layers.map(usize::from).filter(|n| *n < all.len()) {
            if keep.way == FoldWay::Valley {
                all.drain(..all.len() - n);
            } else {
                all.truncate(n);
            }
        }
        all
    }

    /// Whether the paper of a layer that moves goes on, beyond the crease, in one that does not.
    fn tears(&self, crease: &Crease, moved: &[usize]) -> bool {
        let slack = self.slack();
        moved.iter().any(|i| {
            let a = &self.layers[*i];
            let still = (self.layers.iter().enumerate()).filter(|(j, _)| !moved.contains(j));
            still.into_iter().any(|(_, b)| {
                (0..a.ring.len()).any(|k| {
                    let (p, q) = (a.ring[k], a.ring[(k + 1) % a.ring.len()]);
                    let along = q - p;
                    let long = along.length();
                    (0..b.ring.len()).any(|m| {
                        let (r, s) = (b.ring[(m + 1) % b.ring.len()], b.ring[m]);
                        let off = |v: Vec2| cross(along, v - p).abs() > slack * long;
                        if long <= slack || off(r) || off(s) {
                            return false;
                        }
                        // The stretch both have, and how far beyond the crease it gets.
                        let at = |v: Vec2| dot(along, v - p) / (long * long);
                        let (from, to) = (at(r).min(at(s)).max(0.0), at(r).max(at(s)).min(1.0));
                        (to - from) * long > slack
                            && [from, to]
                                .iter()
                                .any(|t| crease.side(a.motion.go(p + along * *t)) > slack)
                    })
                })
            })
        })
    }

    /// Folds the part on the positive side of the crease over, as the fold number `step`. Gives the crease in every layer
    /// that it cuts.
    pub fn fold(
        &self,
        crease: &Crease,
        keep: &Keep,
        step: usize,
    ) -> Result<(Self, Vec<Mark>), GeometryError> {
        let moved = self.moved(crease, keep);
        if self.tears(crease, &moved) {
            return Err(GeometryError::Refused(
                "the paper would tear: these layers go on in the ones that stay".into(),
            ));
        }
        let slack = self.slack();
        let (mut still, mut over, mut marks) = (Vec::new(), Vec::new(), Vec::new());
        for (i, layer) in self.layers.iter().enumerate() {
            if !moved.contains(&i) {
                still.push(layer.clone());
                continue;
            }
            let side = |p: Vec2| crease.side(layer.motion.go(p));
            let part = |sign: f64| beyond(&layer.ring, side, sign, slack);
            let (stays, goes) = (part(-1.0), part(1.0));
            if !stays.is_empty() && !goes.is_empty() {
                let mut on: Vec<Vec2> = goes
                    .iter()
                    .copied()
                    .filter(|p| side(*p).abs() <= 2.0 * slack)
                    .collect();
                on.sort_by(|p, q| {
                    let at = |p: &Vec2| dot(crease.along(), layer.motion.go(*p));
                    at(p).total_cmp(&at(q))
                });
                if let [first, .., last] = on[..] {
                    marks.push(Mark {
                        key: layer.key,
                        ends: [self.on_rim(first, last), self.on_rim(last, first)],
                        way: if layer.motion.is_turned() {
                            keep.way.other()
                        } else {
                            keep.way
                        },
                    });
                }
            }
            if !stays.is_empty() {
                still.push(Layer {
                    ring: stays,
                    ..layer.clone()
                });
            }
            if !goes.is_empty() {
                over.push(Layer {
                    key: layer.key | 1 << step,
                    ring: goes,
                    motion: layer.motion.mirrored(crease),
                });
            }
        }
        over.reverse();
        let layers = if keep.way == FoldWay::Valley {
            still.into_iter().chain(over).collect::<Vec<_>>()
        } else {
            over.into_iter().chain(still).collect()
        };
        if layers.len() > MAX_LAYERS {
            return Err(GeometryError::Refused(format!(
                "the paper would have more than {MAX_LAYERS} layers"
            )));
        }
        let stack = Self { layers, ..*self };
        Ok((stack, marks))
    }
}

/// The layer of a stack that has the number `key` after more folds.
fn before(key: u32, folds: usize) -> u32 {
    key & ((1 << folds) - 1)
}

impl<'a> Figure<'a> {
    /// The paper as the kept folds `on` have left it.
    pub(crate) fn folded_on(
        &self,
        on: &[ObjectId],
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<std::rc::Rc<After>> {
        match on.last() {
            Some(last) => self.after(*last, positions),
            None => Some(std::rc::Rc::new(After {
                stack: Stack::flat(&self.document.paper_sheet()?),
                marks: Vec::new(),
            })),
        }
    }

    /// The paper after the fold `id`, worked out once.
    pub(crate) fn after(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<std::rc::Rc<After>> {
        if let Some(known) = self.stacks.borrow().get(&id) {
            return known.clone();
        }
        let find = || {
            let (crease, keep, on) = self.kept_crease(id, positions)?;
            let paper = self.folded_on(on, positions)?;
            let (stack, marks) = paper.stack.fold(&crease, &keep, on.len()).ok()?;
            Some(std::rc::Rc::new(After { stack, marks }))
        };
        let found = find();
        self.stacks.borrow_mut().insert(id, found.clone());
        found
    }

    /// The crease of a fold on folded paper with its normal to the part that turns, how the paper stays, and on what.
    fn kept_crease(
        &self,
        id: ObjectId,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<(Crease, Keep, &'a [ObjectId])> {
        let ObjectKind::Fold {
            folded: Some(folded),
            ..
        } = &self.get(&id)?.kind
        else {
            return None;
        };
        let keep = folded.keep.unwrap_or(Keep::THROUGH);
        let crease = self.crease(id, positions)?;
        let crease = if keep.other { crease.turned() } else { crease };
        Some((crease, keep, &folded.on))
    }

    /// The crease that the fold `id` leaves in the layer `key`, on the sheet.
    pub(crate) fn mark(
        &self,
        id: ObjectId,
        key: u32,
        positions: &HashMap<ObjectId, Vec2>,
    ) -> Option<[Vec2; 2]> {
        let after = self.after(id, positions)?;
        let mark = after.marks.iter().find(|mark| mark.key == key)?;
        Some(mark.ends)
    }
}

/// The paper as it is kept folded.
#[derive(Debug, Clone)]
pub struct Kept {
    /// The folds, the oldest first, and of the last one its crease with the normal to the part that turned.
    pub folds: Vec<ObjectId>,
    pub last: Crease,
    pub keep: Keep,
    /// How many layers lie on each other where they are the most, and how high they are drawn.
    pub deep: usize,
    pub high: f64,
    /// Where the points have come to.
    pub points: Vec<(ObjectId, Vec2)>,
}

impl Construction {
    /// What there is to know of the paper that is kept folded; `None` when it is not.
    pub fn kept_paper(&self) -> Option<Kept> {
        let folds = self.kept();
        let (index, positions) = (Figure::of(self), self.positions());
        let newest = *folds.last()?;
        let (last, keep, _) = index.kept_crease(newest, &positions)?;
        let after = index.after(newest, &positions)?;
        let most = after.stack.levels().into_values().max().unwrap_or(0);
        let place = |(id, p): (&ObjectId, &Vec2)| Some((*id, after.stack.place(*p)?));
        let points = positions.iter().filter_map(place).collect();
        Some(Kept {
            folds,
            last,
            keep,
            deep: most + 1,
            high: crate::layers::thickness(most) * after.stack.reach * most as f64,
            points,
        })
    }

    fn folded(&self, id: ObjectId) -> Option<&Folded> {
        match &self.get(id)?.kind {
            ObjectKind::Fold { folded, .. } => folded.as_deref(),
            _ => None,
        }
    }

    /// Whether each of these folds was kept, on the paper as those before it had left it.
    pub(crate) fn is_row_of_kept(&self, on: &[ObjectId]) -> bool {
        on.iter().enumerate().all(|(i, id)| {
            self.folded(*id)
                .is_some_and(|f| f.keep.is_some() && f.on == on[..i])
        })
    }

    /// Whether what a fold on folded paper says of itself can be so.
    pub(crate) fn check_folded(
        &self,
        folded: &Folded,
        conditions: &[FoldCondition],
    ) -> Result<(), GeometryError> {
        let wrong = |why: &str| Err(GeometryError::InvalidProject(why.into()));
        if !self.is_origami() {
            return wrong("only paper stays folded");
        }
        if folded.on.len() >= MAX_KEPT || folded.layer >> folded.on.len() != 0 {
            return wrong("a fold goes through layers that are not there");
        }
        if !self.is_row_of_kept(&folded.on) {
            return wrong("a fold is made on paper that was not folded like that");
        }
        let named = |id: &ObjectId| conditions.iter().any(|c| c.objects().contains(id));
        if !folded.pieces.iter().all(|(id, _)| named(id)) {
            return wrong("a fold speaks of a line that is not in its conditions");
        }
        Ok(())
    }

    pub(crate) fn check_fold_layer(&self, fold: ObjectId, layer: u32) -> Result<(), GeometryError> {
        if (self.folded(fold)).is_some_and(|f| layer >> f.on.len() == 0 && layer != f.layer) {
            return Ok(());
        }
        Err(GeometryError::InvalidProject(
            "a crease belongs to a layer that no fold goes through".into(),
        ))
    }

    /// The folds that the paper is kept in, the oldest first; none when anything else on it is folded, or some of them are not
    /// any more.
    pub fn kept(&self) -> Vec<ObjectId> {
        let newest = (self.objects.iter())
            .filter(|o| self.folded(o.id).is_some_and(|f| f.keep.is_some()))
            .max_by_key(|o| o.id);
        let Some((newest, folded)) = newest.and_then(|o| Some((o.id, self.folded(o.id)?))) else {
            return Vec::new();
        };
        let on: Vec<ObjectId> = folded.on.iter().copied().chain([newest]).collect();
        let as_kept = |o: &crate::GeometryObject| {
            let (fold, key) = match &o.kind {
                ObjectKind::Fold { .. } => (o.id, self.folded(o.id).map(|f| f.layer)),
                ObjectKind::FoldLayer { fold, layer } => (*fold, Some(*layer)),
                ObjectKind::Repeat { .. } => return o.hidden,
                _ => return o.folds.is_empty(),
            };
            let way = (key.filter(|_| on.contains(&fold)))
                .zip(self.folded(fold).and_then(|f| f.keep))
                .map(|(key, keep)| way_in(key, keep.way));
            match (way, &o.folds[..]) {
                (None, []) => true,
                (Some(way), [part]) => *part == FoldedPart::whole(way),
                _ => false,
            }
        };
        if self.objects.iter().all(as_kept) {
            on
        } else {
            Vec::new()
        }
    }

    /// The layer that has the part of a line nearest to `at` on the folded paper; the highest of several.
    pub fn piece_at(&self, on: &[ObjectId], line: ObjectId, at: Vec2) -> Option<u32> {
        let (index, positions) = (Figure::of(self), self.positions());
        let paper = index.folded_on(on, &positions)?;
        let Curve::Straight {
            origin,
            direction,
            min,
            max,
        } = curve_of(&index, line, &positions, false)?
        else {
            return None;
        };
        let away = |layer: &Layer| {
            let (low, high) = paper.stack.run(layer, origin, direction)?;
            let (low, high) = (low.max(min), high.min(max));
            let p = layer.motion.back(at);
            let t = dot(p - origin, direction) / dot(direction, direction);
            (low < high).then(|| (origin + direction * t.clamp(low, high)).distance(p))
        };
        let mut best: Option<(f64, u32)> = None;
        for layer in paper.stack.layers.iter().rev() {
            if let Some(d) = away(layer) {
                if best.is_none_or(|(least, _)| d < least - paper.stack.slack()) {
                    best = Some((d, layer.key));
                }
            }
        }
        best.map(|(_, key)| key)
    }

    /// A crease on the paper as the folds `on` have left it, with its normal to the part that turns; see [`Stack::turning`].
    pub fn turning(&self, on: &[ObjectId], crease: Crease, toward: Option<Vec2>) -> Option<Crease> {
        let paper = Figure::of(self).folded_on(on, &self.positions())?;
        Some(paper.stack.turning(crease, toward))
    }

    /// Adds a fold on the paper as the folds `on` have left it, with its crease in every layer that it goes through. The paper
    /// stays folded when `keep` says how, with the part that `toward` is on turned over, or else the smaller one. Kept on a
    /// sheet that lies open, it is the first of a new row of folds: what was folded before is not any more.
    pub fn add_folded(
        &mut self,
        conditions: Vec<FoldCondition>,
        index: u8,
        on: Vec<ObjectId>,
        pieces: Vec<(ObjectId, u32)>,
        keep: Option<Keep>,
        toward: Option<Vec2>,
    ) -> Result<Vec<ObjectId>, GeometryError> {
        if on.is_empty() && keep.is_none() {
            return Ok(vec![self.add_fold(conditions, index)?]);
        }
        if on.len() + 1 >= MAX_KEPT {
            return Err(GeometryError::Refused(
                "the paper is folded too many times".into(),
            ));
        }
        let choice = (self.fold_choices_on(&conditions, &on, &pieces)?.into_iter())
            .find(|c| c.index == index)
            .ok_or_else(|| GeometryError::Refused("there is no such fold".into()))?;
        let (keep, marks) = {
            let (figure, positions) = (Figure::of(self), self.positions());
            let paper = figure.folded_on(&on, &positions).ok_or_else(no_longer)?;
            let crease = paper.stack.turning(choice.crease, toward);
            let other = crease != choice.crease;
            let keep = keep.map(|keep| Keep { other, ..keep });
            let through = keep.unwrap_or(Keep::THROUGH);
            (keep, paper.stack.fold(&crease, &through, on.len())?.1)
        };
        // The highest of the layers has the crease that is spoken of.
        let Some(first) = marks.last().map(|mark| mark.key) else {
            return Err(GeometryError::Refused(
                "this crease does not go across the paper".into(),
            ));
        };
        if on.is_empty() {
            self.objects.iter_mut().for_each(|o| o.folds.clear());
        }
        let folded = Some(Box::new(Folded {
            on,
            layer: first,
            pieces,
            keep,
        }));
        let fold = self.push_object(ObjectKind::Fold {
            conditions,
            index,
            folded,
        })?;
        let mut out = vec![fold];
        for mark in marks.iter().rev() {
            let id = if mark.key == first {
                fold
            } else {
                let layer = mark.key;
                let id = self.push_object(ObjectKind::FoldLayer { fold, layer })?;
                out.push(id);
                id
            };
            self.set_style(id, Some(Self::crease_style()))?;
            if keep.is_some() {
                self.fold_line(id, Some(mark.way))?;
            }
        }
        Ok(out)
    }

    /// The paper `share` of the way through the folds `on`, one after another, and then `next` so far on its way: a crease
    /// with its normal to the part that turns. Every state of it is exact.
    pub fn stacked(
        &self,
        on: &[ObjectId],
        share: f64,
        next: Option<(Crease, Keep, f64)>,
    ) -> Option<Laid> {
        let sheet = self.paper_sheet()?;
        let (index, positions) = (Figure::of(self), self.positions());
        let mut folds: Vec<(Crease, FoldWay)> = Vec::new();
        let mut stacks = vec![Stack::flat(&sheet)];
        let mut marks: Vec<Mark> = Vec::new();
        for id in on {
            let (crease, keep, _) = index.kept_crease(*id, &positions)?;
            let after = index.after(*id, &positions)?;
            folds.push((crease, keep.way));
            marks.extend(&after.marks);
            stacks.push(after.stack.clone());
        }
        let mut at = share.clamp(0.0, 1.0) * on.len() as f64;
        if let Some((crease, keep, part)) = next {
            let (stack, new) = stacks.last()?.fold(&crease, &keep, on.len()).ok()?;
            folds.push((crease, keep.way));
            marks.extend(new);
            stacks.push(stack);
            at = on.len() as f64 + part.clamp(0.0, 1.0);
        }
        let done = (at.floor() as usize).min(folds.len());
        let part = at - done as f64;
        let creases: Vec<_> = marks
            .iter()
            .map(|m| (m.ends[0], m.ends[1], m.way.into()))
            .collect();
        let pattern = Pattern::cut(&sheet, &creases, &self.cuts());
        let last = stacks.last()?;
        // Each face of the pattern is one of the layers in the end, or a part of it.
        let mut keys = Vec::with_capacity(pattern.faces.len());
        for ring in &pattern.faces {
            keys.push(last.of(pattern.inner(ring))?.key);
        }
        let turn = folds.get(done).filter(|_| part > 0.0);
        let moves = |key: u32| turn.is_some() && key >> done & 1 == 1;
        let (cos, sin) = ((PI * part).cos(), (PI * part).sin());
        let place = |key: u32, p: Vec2| {
            let p = (folds[..done].iter().enumerate())
                .filter(|(i, _)| key >> i & 1 == 1)
                .fold(p, |p, (_, (crease, _))| crease.image(p));
            match turn {
                Some((crease, way)) if moves(key) => {
                    let side = crease.side(p).max(0.0);
                    let q = crease.foot(p) + crease.normal * (side * cos);
                    let up = if *way == FoldWay::Valley { sin } else { -sin };
                    Vec3::new(q.x, q.y, side * up)
                }
                _ => Vec3::new(p.x, p.y, 0.0),
            }
        };
        let reach = sheet.reach();
        let scaled: Vec<Vec2> = (pattern.corners.iter())
            .map(|p| *p * (1.0 / reach))
            .collect();
        let mut pieces = Vec::new();
        for (face, ring) in pattern.faces.iter().enumerate() {
            for corners in cut_up(ring, &scaled, PARAMETER_TOLERANCE) {
                let on = corners.map(|i| pattern.corners[i]);
                pieces.push(Piece {
                    on,
                    at: on.map(|p| place(keys[face], p)),
                    face,
                });
            }
        }
        let lift = -(pieces.iter().flat_map(|p| p.at)).fold(0.0, |low: f64, p| low.min(p.z));
        let up = Vec3::new(0.0, 0.0, lift);
        for piece in &mut pieces {
            piece.at = piece.at.map(|p| p.add(up));
        }
        let rings = (pattern.faces.iter().enumerate())
            .map(|(face, ring)| {
                let corners = ring.iter().map(|i| pattern.corners[*i]);
                corners.map(|p| place(keys[face], p).add(up)).collect()
            })
            .collect();
        // What turns is above the rest, or beneath it, and past upright its layers are the other way up.
        let ranks: HashMap<u32, usize> = (stacks[done].layers.iter().enumerate())
            .map(|(rank, layer)| (layer.key, rank))
            .collect();
        let count = ranks.len();
        let rank = |face: &usize| {
            let key = keys[*face];
            let rank = ranks.get(&before(key, done)).copied().unwrap_or(0);
            match turn {
                Some((_, way)) if moves(key) => {
                    let rank = if part > 0.5 { count - rank } else { rank };
                    (if *way == FoldWay::Valley { 2 } else { 0 }, rank)
                }
                _ => (1, rank),
            }
        };
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(rank);
        let (from, to) = (
            stacks[done].levels(),
            stacks.get(done + 1).map(Stack::levels),
        );
        let level = |key: u32| {
            let of = |levels: &HashMap<u32, usize>, folds: usize| {
                levels.get(&before(key, folds)).map_or(0.0, |l| *l as f64)
            };
            let now = of(&from, done);
            (to.as_ref()).map_or(now, |to| now + (of(to, done + 1) - now) * part)
        };
        let most = last.levels().into_values().max().unwrap_or(0);
        let thick = crate::layers::thickness(most) * reach;
        Some(Laid {
            raise: (keys.iter())
                .map(|key| Vec3::new(0.0, 0.0, level(*key) * thick))
                .collect(),
            pieces,
            pattern: Rc::new(pattern),
            rings,
            order,
            lift,
            share: if at > 0.0 { share.max(part) } else { 0.0 },
            reach,
            drawn: Rc::default(),
        })
    }
}

/// The way of the crease in a layer, seen on the front of the sheet: every fold that moved it turned it over.
fn way_in(key: u32, way: FoldWay) -> FoldWay {
    if key.count_ones() % 2 == 1 {
        way.other()
    } else {
        way
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{PaperConfig, PaperKind};
    use FoldWay::{Mountain, Valley};

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn keep(way: FoldWay, layers: Option<u8>) -> Keep {
        Keep {
            way,
            layers,
            other: false,
        }
    }

    fn named(c: &Construction, name: &str) -> ObjectId {
        let object = c.objects.iter().find(|o| o.label.as_deref() == Some(name));
        object.unwrap().id
    }

    fn area(stack: &Stack) -> f64 {
        let rings = stack.layers.iter().map(|l| &l.ring);
        rings.map(|r| crate::norm::polygon_area(r)).sum()
    }

    #[test]
    fn halved_twice_the_second_crease_is_a_mountain_in_the_turned_layer() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let flat = Stack::flat(&sheet);
        let across = Crease::between(at(4.0, 0.0), at(-4.0, 0.0))
            .unwrap()
            .turned();
        let (once, first) = flat.fold(&across, &keep(Valley, None), 0).unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!((once.layers.len(), first[0].way), (2, Valley));
        // The right half lies on the left one, with its back up.
        assert!(once.layers[1].motion.is_turned());
        assert!(
            once.layers[1]
                .motion
                .go(at(3.0, 1.0))
                .distance(at(-3.0, 1.0))
                < 1e-12
        );
        let down = Crease::between(at(0.0, 4.0), at(0.0, -4.0))
            .unwrap()
            .turned();
        let (twice, second) = once.fold(&down, &keep(Valley, None), 1).unwrap();
        assert_eq!(twice.layers.len(), 4);
        let ways: Vec<FoldWay> = second.iter().map(|m| m.way).collect();
        assert_eq!(ways, [Valley, Mountain]);
        assert!(second.iter().all(|m| way_in(m.key, Valley) == m.way));
        assert_eq!(twice.levels().values().max(), Some(&3));
        // All four corners of the sheet have come together.
        for p in &sheet.outline {
            assert!(twice.place(*p).unwrap().distance(at(-4.0, -4.0)) < 1e-12);
        }
    }

    #[test]
    fn a_layer_that_goes_on_in_one_that_stays_cannot_be_folded_alone() {
        let sheet = PaperConfig::of(PaperKind::Square).sheet();
        let across = Crease::between(at(4.0, 0.0), at(-4.0, 0.0))
            .unwrap()
            .turned();
        let (once, _) = (Stack::flat(&sheet).fold(&across, &keep(Valley, None), 0)).unwrap();
        // Beyond the crease x = -2 the two halves are not joined; between there and the folded edge they are.
        let free = Crease::between(at(-4.0, 0.0), at(0.0, 0.0))
            .unwrap()
            .turned();
        let joined = free.turned();
        let top = keep(Valley, Some(1));
        let (flap, marks) = once.fold(&free, &top, 1).unwrap();
        assert_eq!((flap.layers.len(), marks.len()), (3, 1));
        assert!((area(&flap) - 64.0).abs() < 1e-9);
        assert!(once.fold(&joined, &top, 1).is_err());
        assert!(once.fold(&joined, &keep(Valley, None), 1).is_ok());
    }

    #[test]
    fn whatever_is_folded_the_paper_is_whole_and_its_creases_fold_flat() {
        let mut seed = 7_u64;
        let mut dice = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        for kind in [PaperKind::Square, PaperKind::Pentagon, PaperKind::Triangle] {
            let sheet = PaperConfig::of(kind).sheet();
            let whole = crate::norm::polygon_area(&sheet.outline).abs();
            for _ in 0..40 {
                let mut stack = Stack::flat(&sheet);
                let mut marks = Vec::new();
                for step in 0..4 {
                    let turn = dice() * std::f64::consts::TAU;
                    let normal = at(turn.cos(), turn.sin());
                    let on = stack.place(at(dice() - 0.5, dice() - 0.5)).unwrap();
                    let crease = Crease {
                        normal,
                        offset: dot(normal, on),
                    };
                    let way = if dice() < 0.5 { Valley } else { Mountain };
                    let (next, new) = stack.fold(&crease, &keep(way, None), step).unwrap();
                    assert!(!new.is_empty());
                    stack = next;
                    marks.extend(new);
                }
                assert!((area(&stack) - whole).abs() < 1e-9 * whole);
                let creases: Vec<(Vec2, Vec2, FoldWay)> = marks
                    .iter()
                    .map(|m| (m.ends[0], m.ends[1], m.way))
                    .collect();
                let pattern = Pattern::of(&sheet, &creases);
                assert!(pattern.loose.is_empty(), "{:?}", pattern.loose);
                assert_eq!(pattern.faces.len(), stack.layers.len());
                assert!(pattern.stiff().is_empty(), "{:?}", pattern.stiff());
                // Neighbours meet along their crease.
                for edge in &pattern.edges {
                    let [p, q] = edge.ends.map(|i| pattern.corners[i]);
                    let middle = (p + q) * 0.5;
                    let places = (stack.layers.iter())
                        .filter(|l| stack.holds(l, middle))
                        .map(|l| l.motion.go(middle));
                    let places: Vec<Vec2> = places.collect();
                    assert!(places.iter().all(|p| p.distance(places[0]) < 1e-6));
                }
            }
        }
    }

    /// A square whose lower corners were folded to the upper ones, and then its left side to the right one.
    fn quartered() -> (Construction, Vec<ObjectId>) {
        let mut c = Construction::new_origami();
        let onto = |c: &Construction, from: &str, to: &str| {
            vec![FoldCondition::Onto {
                point: named(c, from),
                target: named(c, to),
            }]
        };
        let valley = Some(keep(Valley, None));
        let first = onto(&c, "A", "D");
        let made = c
            .add_folded(first, 0, vec![], vec![], valley, None)
            .unwrap();
        assert_eq!((made.len(), c.kept()), (1, vec![made[0]]));
        let second = onto(&c, "D", "C");
        let on = c.kept();
        let more = c.add_folded(second, 0, on, vec![], valley, None).unwrap();
        assert_eq!(more.len(), 2);
        assert_eq!(c.kept(), [made[0], more[0]]);
        (c, more)
    }

    #[test]
    fn kept_folds_go_through_all_layers_and_into_the_file() {
        let (c, made) = quartered();
        let pattern = c.pattern().unwrap();
        assert_eq!((pattern.faces.len(), pattern.stiff().len()), (4, 0));
        let laid = c.stacked(&c.kept(), 1.0, None).unwrap();
        for name in ["A", "B", "C", "D"] {
            let p = c.positions()[&named(&c, name)];
            let there = laid.carried(p).unwrap();
            assert!(there.distance(at(4.0, 4.0)) < 1e-9, "{name} {there:?}");
        }
        // Of the four corners there only the highest is seen; the open sheet shows them all.
        let seen = |share: f64| {
            let laid = c.stacked(&c.kept(), share, None).unwrap();
            let points = c.laid_view(&laid).points;
            points.iter().filter(|(_, under, _)| !under).count()
        };
        assert_eq!((seen(1.0), seen(0.0)), (1, 4));
        // Each layer has its own part of the second crease.
        let lines = c.straight_geometries();
        for id in &made {
            let line = lines[id];
            assert!((line.direction.length() * (line.max - line.min) - 4.0).abs() < 1e-9);
        }
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again, c);
        // Without the first fold there is no paper for the second.
        let mut c = c;
        c.remove_object(c.kept()[0]).unwrap();
        assert!(c.kept().is_empty() && c.pattern().is_none());
    }

    #[test]
    fn on_folded_paper_a_line_is_meant_in_one_layer() {
        let (mut c, _) = quartered();
        // The paper is the square from the middle to C. Its lower side is the first crease, its left one the second.
        let on = c.kept();
        let pencil = |c: &mut Construction, p: Vec2, q: Vec2| {
            let (p, q) = (c.add_point(p).unwrap(), c.add_point(q).unwrap());
            c.add_segment(p, q).unwrap()
        };
        let line = pencil(&mut c, at(-4.0, -3.0), at(4.0, -1.0));
        let left = c.piece_at(&on, line, at(1.0, 2.25)).unwrap();
        let right = c.piece_at(&on, line, at(3.0, 1.25)).unwrap();
        assert_ne!(left, right);
        // A perpendicular to one piece is none to the other.
        let corner = named(&c, "C");
        let conditions = [
            FoldCondition::Through { point: corner },
            FoldCondition::Itself { line },
        ];
        let crease = |key: u32| {
            let found = c.fold_choices_on(&conditions, &on, &[(line, key)]).unwrap();
            assert_eq!(found.len(), 1);
            found[0].crease.normal
        };
        assert!(cross(crease(left), crease(right)).abs() > 0.1);
    }

    #[test]
    fn a_kept_fold_follows_the_figure_and_is_opened_by_a_new_first_one() {
        let mut c = Construction::new_origami();
        let p = c.add_point(at(1.0, -4.0)).unwrap();
        let conditions = vec![FoldCondition::Onto {
            point: named(&c, "A"),
            target: p,
        }];
        let mountain = Some(keep(Mountain, None));
        let fold = c
            .add_folded(conditions.clone(), 0, vec![], vec![], mountain, None)
            .unwrap()[0];
        for x in [1.0, 0.0, -2.0] {
            c.move_point(p, at(x, -4.0)).unwrap();
            let laid = c.stacked(&[fold], 1.0, None).unwrap();
            assert!(laid.carried(at(-4.0, -4.0)).unwrap().distance(at(x, -4.0)) < 1e-9);
            // It went beneath the rest.
            let low = laid.pattern.faces.iter().position(|ring| {
                let corner = |i: &usize| laid.pattern.corners[*i].distance(at(-4.0, -4.0)) < 1e-9;
                ring.iter().any(corner)
            });
            assert_eq!(laid.order.first().copied(), low);
        }
        let other = vec![FoldCondition::Onto {
            point: named(&c, "B"),
            target: named(&c, "D"),
        }];
        let new = c
            .add_folded(other, 0, vec![], vec![], mountain, None)
            .unwrap()[0];
        assert_eq!(c.kept(), [new]);
        assert_eq!(c.pattern().unwrap().faces.len(), 2);
    }

    #[test]
    fn the_paper_goes_from_fold_to_fold_without_a_jump_or_a_tear() {
        let (c, _) = quartered();
        let on = c.kept();
        let mut before: Option<Laid> = None;
        for i in 0..=200 {
            let laid = c.stacked(&on, f64::from(i) / 200.0, None).unwrap();
            // Every crease keeps its two faces together, and no piece is stretched.
            for piece in &laid.pieces {
                for k in 0..3 {
                    let flat = piece.on[k].distance(piece.on[(k + 1) % 3]);
                    let there = piece.at[k].sub(piece.at[(k + 1) % 3]).length();
                    assert!((flat - there).abs() < 1e-9);
                }
            }
            for edge in laid.pattern.edges.iter().filter(|e| e.way.is_some()) {
                let [a, b] = edge.faces.map(Option::unwrap);
                for p in edge.ends.map(|i| laid.pattern.corners[i]) {
                    assert!(laid.lay(a, p).sub(laid.lay(b, p)).length() < 1e-9);
                }
            }
            if let Some(before) = &before {
                for (now, then) in laid
                    .rings
                    .iter()
                    .flatten()
                    .zip(before.rings.iter().flatten())
                {
                    assert!(now.sub(*then).length() < 0.3);
                }
            }
            before = Some(laid);
        }
        // The fold that is tried goes on from there.
        let crease = Crease::between(at(4.0, 4.0), at(2.0, 2.0))
            .unwrap()
            .turned();
        let next = Some((crease, keep(Valley, None), 0.0));
        let (shut, tried) = (before.unwrap(), c.stacked(&on, 1.0, next).unwrap());
        for p in [at(1.0, 1.0), at(-3.0, 2.0), at(-0.5, -3.5)] {
            assert!(shut.carried(p).unwrap().distance(tried.carried(p).unwrap()) < 1e-9);
        }
    }

    #[test]
    fn creases_of_a_round_sheet_reach_its_rim() {
        let sheet = PaperConfig::of(PaperKind::Circle).sheet();
        let r = sheet.round.unwrap();
        let mut stack = Stack::flat(&sheet);
        let mut marks = Vec::new();
        for (step, (from, to)) in [(at(0.0, r), at(0.3, 0.1)), (at(r, 0.0), at(-0.2, 0.4))]
            .into_iter()
            .enumerate()
        {
            let crease = Crease::between(from, to).unwrap().turned();
            let (next, new) = stack.fold(&crease, &keep(Valley, None), step).unwrap();
            stack = next;
            marks.extend(new);
        }
        let creases: Vec<(Vec2, Vec2, FoldWay)> = marks
            .iter()
            .map(|m| (m.ends[0], m.ends[1], m.way))
            .collect();
        let pattern = Pattern::of(&sheet, &creases);
        assert!(pattern.loose.is_empty(), "{:?}", pattern.loose);
        assert!(pattern.stiff().is_empty());
        assert_eq!(pattern.faces.len(), stack.layers.len());
    }
}
