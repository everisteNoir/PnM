//! The arrows of a fold, as origami drawings have them: each goes from where something is now to where the fold takes it.
//!
//! What a fold brings onto what is known from its axiom, so its arrows go from the one to the other. The crease through two
//! points, and the one through a point across a line, bring nothing onto anything else: they have one arrow across them.

use crate::export::{Scene, ScenePath, ScenePoint, SceneRegion, Theme};
use crate::export_marks::{head_of, ARROW_PX, WIDTH_PX};
use crate::fold::Folding;
use crate::origami::{Crease, FoldCondition, Sheet};
use crate::simulate::bounds;
use crate::space::{Item, ItemKind, Vec3};
use crate::{dot, Construction, ObjectId, ObjectKind, Style, Vec2, PARAMETER_TOLERANCE};
use std::f64::consts::{FRAC_PI_4, PI};

/// The fold whose arrows are shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldArrows {
    pub crease: ObjectId,
    /// The part of the paper that turns is the one this is on, or else the smaller one.
    pub toward: Option<Vec2>,
    /// How far it is folded, 0 to 1.
    pub share: f64,
    /// Whether that part goes beneath the rest.
    pub below: bool,
    /// How much of each arrow is there, from its beginning.
    pub grown: f64,
}

/// What is at an end of an arrow.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// A point of the figure.
    Point,
    /// A place of a line, that has no point of its own.
    Place,
    Bare,
}

/// A place of the open sheet on the part that turns, the place it is brought to, and what is there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Move {
    from: Vec2,
    to: Vec2,
    ends: [End; 2],
}

/// An arrow as it is seen from above, without its head. `place` is where a point comes to lie on a line, or where the line
/// is that is brought to a point.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowRun {
    pub run: Vec<Vec2>,
    pub place: Option<Vec2>,
}

/// How many stretches an arrow is drawn with, and how far from a point it keeps, in pixels.
const PARTS: u32 = 32;
/// How near an arrow may come to the direction in which the name of a point stands.
const NAME: f64 = PI / 12.0;
const CLEAR_PX: f64 = 9.0;
/// The same in space, beside the size of the sheet.
const CLEAR: f64 = 0.03;
/// An arrow across a crease that brings nothing onto anything: how far it reaches beside the length of the crease, and at
/// most beside the paper that turns there.
const REACH: f64 = 0.2;
const ROOM: f64 = 0.8;

/// A part of a circle from `a` to `b` to the side of `out`, an eighth of a turn on either side of its middle, `clear` away
/// from the ends that have something on them.
fn arc(a: Vec2, b: Vec2, out: Vec2, clear: [f64; 2], grown: f64) -> Vec<Vec2> {
    let (middle, half) = ((a + b) * 0.5, (b - a) * 0.5);
    let sine = FRAC_PI_4.sin();
    let radius = half.length() / sine;
    let [low, high] = [
        -FRAC_PI_4 + clear[0] / radius,
        FRAC_PI_4 - clear[1] / radius,
    ];
    if !radius.is_normal() || high <= low {
        return Vec::new();
    }
    let place = |turned: f64| {
        middle
            + half * (turned.sin() / sine)
            + out * (half.length() * (turned.cos() - FRAC_PI_4.cos()) / sine)
    };
    (0..=PARTS)
        .map(|i| place(low + (high - low) * grown * f64::from(i) / f64::from(PARTS)))
        .collect()
}

impl Construction {
    /// The fold `arrows` tells of, and what it brings where.
    fn moves(&self, arrows: &FoldArrows) -> Option<(Folding, Vec<Move>)> {
        let ObjectKind::Fold { conditions, .. } = &self.get(arrows.crease)?.kind else {
            return None;
        };
        let (sheet, crease) = (self.paper_sheet()?, self.crease(arrows.crease)?);
        let folding = self.folding(crease, arrows.toward, arrows.share)?;
        // Its normal points to the part that turns.
        let (crease, slack) = (folding.crease(), PARAMETER_TOLERANCE * sheet.reach());
        let place = |id: ObjectId| self.point_position(id);
        let mut out = Vec::new();
        for condition in conditions {
            let (at, ends) = match *condition {
                FoldCondition::Onto { point, target } => {
                    let there = match place(target) {
                        Some(_) => End::Point,
                        None => End::Place,
                    };
                    (place(point), [End::Point, there])
                }
                FoldCondition::Align { line, target } => {
                    let middle = |id| self.turning_middle(id, &sheet, &crease);
                    (middle(line).or_else(|| middle(target)), [End::Bare; 2])
                }
                _ => continue,
            };
            let Some(at) = at.filter(|p| crease.side(*p).abs() > slack) else {
                continue;
            };
            let there = crease.image(at);
            out.push(if crease.side(at) > 0.0 {
                Move {
                    from: at,
                    to: there,
                    ends,
                }
            } else {
                Move {
                    from: there,
                    to: at,
                    ends: [ends[1], ends[0]],
                }
            });
        }
        if out.is_empty() {
            out.push(self.across(conditions, &sheet, &crease)?);
        }
        Some((folding, out))
    }

    /// The middle of what there is of a line on the part of the sheet that turns.
    fn turning_middle(&self, line: ObjectId, sheet: &Sheet, crease: &Crease) -> Option<Vec2> {
        let run =
            (self.flat_outlines().into_iter()).find_map(|(id, run)| (id == line).then_some(run))?;
        let points: Vec<Vec2> = run.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
        let parts = points.windows(2).filter_map(|pair| {
            let (a, way) = (pair[0], pair[1] - pair[0]);
            let (low, high) = way.is_valid().then(|| sheet.chord(a, way))??;
            let (mut low, mut high) = (low.max(0.0), high.min(1.0));
            let (at, rate) = (crease.side(a), dot(crease.normal, way));
            if rate > 0.0 {
                low = low.max(-at / rate);
            } else if rate < 0.0 {
                high = high.min(-at / rate);
            } else if at <= 0.0 {
                return None;
            }
            (high > low).then(|| ((high - low) * way.length(), a + way * ((low + high) / 2.0)))
        });
        parts.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, p)| p)
    }

    /// The arrow across a crease that is known by what it goes through.
    fn across(&self, conditions: &[FoldCondition], sheet: &Sheet, crease: &Crease) -> Option<Move> {
        let along = crease.along();
        let (low, high) = sheet.chord(crease.foot(Vec2::default()), along)?;
        let long = high - low;
        let on = |p: Vec2| dot(p - crease.foot(Vec2::default()), along);
        // What it goes through, along the crease: two points, or a point and the line it crosses.
        let mut through: Vec<f64> = Vec::new();
        for condition in conditions {
            match *condition {
                FoldCondition::Through { point } => {
                    through.extend(self.point_position(point).map(on));
                }
                FoldCondition::Itself { line } => {
                    let run = (self.flat_outlines().into_iter()).find(|(id, _)| *id == line);
                    let ends = run.filter(|(_, run)| run.len() > 3).map(|(_, run)| run);
                    // The line is square to the crease: all of it is at one place along that.
                    through.extend(ends.map(|run| on(Vec2::new(run[0], run[1]))));
                }
                _ => {}
            }
        }
        let at = match through[..] {
            [a, b] if (a - b).abs() > REACH * long => (a + b) / 2.0,
            [a, ..] if a - low > high - a => (low + a) / 2.0,
            [a, ..] => (a + high) / 2.0,
            [] => (low + high) / 2.0,
        };
        let foot = crease.foot(Vec2::default()) + along * at.clamp(low, high);
        let (_, room) = sheet.chord(foot, crease.normal)?;
        let far = crease.normal * (REACH * long).min(ROOM * room);
        Some(Move {
            from: foot + far,
            to: foot - far,
            ends: [End::Bare; 2],
        })
    }

    /// The arrows as they are seen from above, `px` being the size of a pixel there. They bend away from each other; one
    /// alone bends to where it does not run into the names of its points, else up, or to the right.
    pub fn arrow_runs(&self, arrows: &FoldArrows, px: f64) -> Vec<ArrowRun> {
        let Some((folding, moves)) = self.moves(arrows) else {
            return Vec::new();
        };
        let ways: Vec<[Vec2; 2]> = (moves.iter())
            .map(|m| [folding.seen_from_above(m.from), m.to])
            .collect();
        let middle = |[a, b]: [Vec2; 2]| (a + b) * 0.5;
        let all = ways
            .iter()
            .fold(Vec2::default(), |sum, way| sum + middle(*way));
        let all = all * (1.0 / ways.len().max(1) as f64);
        (moves.iter().zip(&ways))
            .map(|(m, way)| {
                let [a, b] = *way;
                let long = a.distance(b);
                let side = Vec2::new(a.y - b.y, b.x - a.x) * (1.0 / long.max(f64::MIN_POSITIVE));
                let apart = dot(side, middle(*way) - all);
                // It comes and goes at half a right angle to the way between its ends; a name is up and right of its point.
                let along = (b - a) * (1.0 / long.max(f64::MIN_POSITIVE));
                let clear_of_names = |side: Vec2| {
                    let ways = [side + along, side - along];
                    let named = ways.iter().zip(m.ends);
                    !named
                        .into_iter()
                        .any(|(way, end)| end == End::Point && (way.x + way.y) / 2.0 > NAME.cos())
                };
                let turned = match [side, side * -1.0].map(clear_of_names) {
                    _ if apart.abs() > px => apart,
                    [true, false] => 1.0,
                    [false, true] => -1.0,
                    _ => 0.9 * side.x + side.y,
                };
                let clear = m.ends.map(|end| match end {
                    End::Bare => 0.0,
                    _ => CLEAR_PX * px,
                });
                let place = (way.iter().zip(m.ends)).find(|(_, end)| *end == End::Place);
                ArrowRun {
                    run: arc(a, b, side * turned.signum(), clear, arrows.grown),
                    place: place.map(|(p, _)| *p),
                }
            })
            .collect()
    }

    /// The arrows in space, each the rest of the way that its place goes round the crease.
    pub fn arrow_items(&self, arrows: &FoldArrows) -> Vec<Item> {
        let (Some((folding, moves)), Some(sheet)) = (self.moves(arrows), self.paper_sheet()) else {
            return Vec::new();
        };
        let (crease, up) = (folding.crease(), if arrows.below { -1.0 } else { 1.0 });
        let label = || Some("fold arrow".to_owned());
        let mut out: Vec<Item> = Vec::new();
        for m in &moves {
            let (far, foot) = (crease.side(m.from), crease.foot(m.from));
            let at = |turned: f64| {
                let p = foot + crease.normal * (far * turned.cos());
                Vec3::new(p.x, p.y, up * far * turned.sin())
            };
            let [low, high] = [PI * arrows.share, PI];
            for (turned, end) in [low, high].into_iter().zip(m.ends) {
                if end == End::Place {
                    out.push(Item::point(label(), at(turned)));
                }
            }
            let clear = m.ends.map(|end| match end {
                End::Bare => 0.0,
                _ => CLEAR * sheet.reach() / far,
            });
            let (low, high) = (low + clear[0], high - clear[1]);
            if high <= low || arrows.grown <= 0.0 {
                continue;
            }
            let run: Vec<Vec3> = (0..=PARTS)
                .map(|i| at(low + (high - low) * arrows.grown * f64::from(i) / f64::from(PARTS)))
                .collect();
            let (tip, from) = (run[run.len() - 1], run[run.len() - 2]);
            out.push(Item::polyline(label(), vec![run]));
            out.push(Item {
                kind: ItemKind::Cone {
                    tip,
                    direction: tip.sub(from),
                },
                ..Item::point(label(), tip)
            });
        }
        // They come as they begin to grow.
        for item in &mut out {
            item.opacity = (3.0 * arrows.grown).min(1.0);
        }
        out
    }
}

/// The ink of the arrows on white and on black.
const INK: [&str; 2] = ["#d0453a", "#ff8a80"];

/// Adds the arrows to a picture of the sheet, whose frame grows to have them in it.
pub(crate) fn add(
    construction: &Construction,
    arrows: &FoldArrows,
    theme: Theme,
    scene: &mut Scene,
) {
    let unit = scene.width() / WIDTH_PX;
    let style = Style {
        color: Some(INK[usize::from(theme == Theme::Universe)].into()),
        ..Style::default()
    };
    let drawn = construction.arrow_runs(arrows, unit);
    let points = drawn.iter().flat_map(|a| a.run.iter().chain(&a.place));
    let [x0, y0, x1, y1] = bounds(points.copied());
    let edge = 2.0 * ARROW_PX * unit;
    scene.min = Vec2::new(scene.min.x.min(x0 - edge), scene.min.y.min(y0 - edge));
    scene.max = Vec2::new(scene.max.x.max(x1 + edge), scene.max.y.max(y1 + edge));
    for ArrowRun { mut run, place } in drawn {
        if let Some(at) = place {
            scene.points.push(ScenePoint {
                label: String::new(),
                position: at,
                derived: false,
                style: Style {
                    name_hidden: true,
                    ..style.clone()
                },
            });
        }
        let Some(&tip) = run.last() else { continue };
        // The head points along the last stretch, as long as it is itself, and the stroke ends in it.
        let size = 1.5 * ARROW_PX * unit;
        let Some(from) = run.iter().rposition(|p| p.distance(tip) >= size) else {
            continue;
        };
        let Some(head) = head_of(tip, run[from], size) else {
            continue;
        };
        run.truncate(from + 1);
        run.push((head[1] + head[2]) * 0.5);
        scene.paths.push(ScenePath {
            runs: vec![run],
            filled: false,
            style: style.clone(),
        });
        if arrows.below {
            scene.paths.push(ScenePath {
                runs: vec![head.to_vec()],
                filled: false,
                style: style.clone(),
            });
        } else {
            scene.regions.push(SceneRegion {
                rings: vec![head.to_vec()],
                whole: true,
                strength: 1.0,
                style: style.clone(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
    use FoldCondition::{Itself, Onto, Through};

    const PX: f64 = 0.01;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The square with corners at ±4, folded by what `fold` says of it, towards `toward`: with the last crease there is.
    fn folded(
        fold: impl FnOnce(&mut Construction) -> Vec<FoldCondition>,
        toward: Vec2,
        share: f64,
    ) -> (Construction, FoldArrows) {
        let mut c = Construction::new_origami();
        let conditions = fold(&mut c);
        let crease = (0..3)
            .rev()
            .find_map(|i| c.add_fold(conditions.clone(), i).ok());
        let crease = crease.unwrap();
        let arrows = FoldArrows {
            crease,
            toward: Some(toward),
            share,
            below: false,
            grown: 1.0,
        };
        (c, arrows)
    }

    /// The point of the sheet at a place, or else a new one.
    fn point(c: &mut Construction, p: Vec2) -> ObjectId {
        let there = c
            .positions()
            .into_iter()
            .find(|(_, q)| q.distance(p) < 1e-9);
        there.map_or_else(|| c.add_point(p).unwrap(), |(id, _)| id)
    }

    fn side(c: &Construction, index: u8) -> ObjectId {
        let is = |o: &&crate::GeometryObject| matches!(o.kind, ObjectKind::PaperEdge { index: i } if i == index);
        c.objects().iter().find(is).unwrap().id
    }

    #[test]
    fn an_arrow_goes_from_a_point_to_what_it_is_brought_to() {
        let corners = |c: &mut Construction| {
            let [point, target] = [at(-4.0, -4.0), at(4.0, 4.0)].map(|p| point(c, p));
            vec![Onto { point, target }]
        };
        for share in [0.0, 0.25] {
            let (c, arrows) = folded(corners, at(-4.0, -4.0), share);
            let runs = c.arrow_runs(&arrows, PX);
            let [ArrowRun { run, place: None }] = &runs[..] else {
                panic!("{runs:?}")
            };
            // From where the corner is by now, seen from above, and clear of both points.
            let from = at(-4.0, -4.0) * (PI * share).cos();
            let (first, last) = (run[0].distance(from), run[32].distance(at(4.0, 4.0)));
            for away in [first, last] {
                assert!((0.8..=1.0).contains(&(away / (CLEAR_PX * PX))), "{away}");
            }
            // It bends up.
            assert!(run[16].y > run[16].x + 1.0, "{:?}", run[16]);
        }
        // One that comes down keeps left of the names, which stand to the right of their points.
        let (c, arrows) = folded(
            |c| {
                let [point, target] = [at(0.0, 3.0), at(0.0, -2.0)].map(|p| point(c, p));
                vec![Onto { point, target }]
            },
            at(0.0, 3.0),
            0.0,
        );
        assert!(c.arrow_runs(&arrows, PX)[0].run.iter().all(|p| p.x < 0.0));
        // Folded the other way it is the other corner that goes.
        let (c, arrows) = folded(corners, at(4.0, 4.0), 0.0);
        let run = &c.arrow_runs(&arrows, PX)[0].run;
        assert!(run[0].distance(at(4.0, 4.0)) < 0.1 && run[32].distance(at(-4.0, -4.0)) < 0.1);
        // Half of it is the first half.
        let half = FoldArrows {
            grown: 0.5,
            ..arrows
        };
        assert!(c.arrow_runs(&half, PX)[0].run[32].distance(run[16]) < 1e-9);
    }

    #[test]
    fn a_place_on_a_line_is_marked_and_a_crease_through_points_has_an_arrow_across() {
        // O5: the corner onto the upper side, through a point of the right one.
        let (c, arrows) = folded(
            |c| {
                let (corner, on) = (point(c, at(4.0, -4.0)), point(c, at(4.0, 1.0)));
                let target = side(c, 2);
                vec![
                    Onto {
                        point: corner,
                        target,
                    },
                    Through { point: on },
                ]
            },
            at(4.0, -4.0),
            0.0,
        );
        let runs = c.arrow_runs(&arrows, PX);
        assert_eq!(runs.len(), 1);
        let place = runs[0].place.unwrap();
        assert!((place.y - 4.0).abs() < 1e-9 && place.x.abs() < 4.0);
        assert!(runs[0].run[32].distance(place) < 1.01 * CLEAR_PX * PX);

        // O1, and O4: across the crease, between what it goes through.
        let across = |fold: &dyn Fn(&mut Construction) -> Vec<FoldCondition>| {
            let (c, arrows) = folded(fold, at(0.0, 4.0), 0.0);
            let crease = c.crease(arrows.crease).unwrap();
            let runs = c.arrow_runs(&arrows, PX);
            let [ArrowRun { run, place: None }] = &runs[..] else {
                panic!("{runs:?}")
            };
            assert!(crease.image(run[0]).distance(run[32]) < 1e-9);
            assert!(run[0].y > run[32].y);
            (run[0] + run[32]) * 0.5
        };
        let two = across(&|c| {
            let [a, b] = [at(-2.0, 0.0), at(3.0, 0.0)].map(|p| point(c, p));
            vec![Through { point: a }, Through { point: b }]
        });
        assert!(two.distance(at(0.5, 0.0)) < 1e-9, "{two:?}");
        let square = across(&|c| {
            let (a, line) = (point(c, at(1.0, 0.0)), side(c, 3));
            vec![Through { point: a }, Itself { line }]
        });
        assert!(square.distance(at(-1.5, 0.0)) < 1e-9, "{square:?}");
    }

    #[test]
    fn a_line_has_one_arrow_and_two_points_have_arrows_that_bend_apart() {
        // O3: the lower side onto the left one.
        let (c, arrows) = folded(
            |c| {
                let (line, target) = (side(c, 0), side(c, 3));
                vec![FoldCondition::Align { line, target }]
            },
            at(4.0, -4.0),
            0.0,
        );
        let runs = c.arrow_runs(&arrows, PX);
        assert_eq!(runs.len(), 1);
        assert!(runs[0].run[0].distance(at(0.0, -4.0)) < 1e-9);
        assert!(runs[0].run[32].distance(at(-4.0, 0.0)) < 1e-9);

        // O6: two points onto the upper and the left side.
        let (c, arrows) = folded(
            |c| {
                let [p, q] = [at(3.0, 1.0), at(-1.0, -3.0)].map(|p| point(c, p));
                let (up, left) = (side(c, 2), side(c, 3));
                vec![
                    Onto {
                        point: p,
                        target: up,
                    },
                    Onto {
                        point: q,
                        target: left,
                    },
                ]
            },
            at(4.0, -4.0),
            0.1,
        );
        let runs = c.arrow_runs(&arrows, PX);
        assert!(runs.len() == 2 && runs.iter().all(|r| r.place.is_some()));
        let bend = |r: &ArrowRun| r.run[16] - (r.run[0] + r.run[32]) * 0.5;
        assert!(dot(bend(&runs[0]), bend(&runs[1])) < 0.0, "{runs:?}");
    }

    #[test]
    fn the_exports_and_the_sheet_in_space_have_the_arrows() {
        let (c, arrows) = folded(
            |c| {
                let (point, target) = (point(c, at(-4.0, -4.0)), point(c, at(4.0, 4.0)));
                vec![Onto { point, target }]
            },
            at(-4.0, -4.0),
            0.25,
        );
        let plain = ExportOptions::default();
        let with = ExportOptions {
            arrows: Some(arrows),
            ..plain.clone()
        };
        for (theme, ink) in [(Theme::Print, INK[0]), (Theme::Universe, INK[1])] {
            let of = |options: &ExportOptions| ExportOptions {
                theme,
                ..options.clone()
            };
            let count = |options: &ExportOptions| to_svg(&c, options).unwrap().matches(ink).count();
            // The stroke and its head.
            assert_eq!((count(&of(&plain)), count(&of(&with))), (0, 2));
            assert!(
                to_tikz(&c, &of(&with)).unwrap().len() > to_tikz(&c, &of(&plain)).unwrap().len()
            );
            assert!(to_pdf(&c, &of(&with)).unwrap().len() > to_pdf(&c, &of(&plain)).unwrap().len());
        }

        let items = c.arrow_items(&arrows);
        let [Item {
            kind: ItemKind::Polyline { runs },
            ..
        }, Item {
            kind: ItemKind::Cone { tip, .. },
            ..
        }] = &items[..]
        else {
            panic!("{items:?}")
        };
        // It begins where the corner has been lifted to, an eighth of a turn up, and comes down on the other one.
        let far = 32f64.sqrt();
        let start = Vec3::new(-4.0, -4.0, far).scale(0.5f64.sqrt());
        assert!(
            runs[0][0].sub(start).length() < 1.01 * CLEAR * far,
            "{:?}",
            runs[0][0]
        );
        assert!(tip.sub(Vec3::new(4.0, 4.0, 0.0)).length() < 1.01 * CLEAR * far);
        assert!(runs[0].iter().all(|p| p.z >= 0.0));
        let below = FoldArrows {
            below: true,
            ..arrows
        };
        let under = |item: &Item| match &item.kind {
            ItemKind::Polyline { runs } => runs[0].iter().all(|p| p.z <= 0.0),
            _ => true,
        };
        assert!(c.arrow_items(&below).iter().all(under));
    }
}
