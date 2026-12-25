//! The small marks that say which angles and segments are equal, which lines are parallel and which angles are right ones.
//! They are only looked at: no constraint comes from them and none is checked. Their sizes are pixels, and do not change with
//! the zoom.

use std::f64::consts::FRAC_PI_2;

use crate::constraints::SOLVE_TOLERANCE;
use crate::geometry::GeometryFamily;
use crate::places::{along, longest, Drawn, Place, Run};
use crate::{Construction, GeometryObject, ObjectId, Style, Vec2};

/// How far a tick reaches from its line, and the distance between two of them.
const TICK: f64 = 6.0;
const TICK_GAP: f64 = 6.0;
/// How far the arms of an arrow reach from the line and along it, and the distance between two of them.
const ARM: f64 = 4.5;
const HEAD: f64 = 6.5;
const ARROW_GAP: f64 = 6.0;
/// Between the ticks and the arrows of one line.
const BETWEEN: f64 = 11.0;
/// Parallel lines have their arrows the same way, whichever way each was drawn: the half of all directions about this one, in
/// radians. Its border is far from the horizontal and vertical lines that figures are full of.
const RIGHTWARD: f64 = 0.35;

/// The arcs of an angle, as parts of the first one's radius.
const ARC_GAP: f64 = 0.2;
/// The side of the square of a right angle, likewise.
const SQUARE: f64 = 0.7;
const ARC_STEPS: u32 = 24;

impl Construction {
    /// Whether an angle of this size is a right one: as exactly as the constraints keep one. Spacetime measures an angle as a
    /// rapidity, of which none is.
    pub fn is_right_angle(&self, size: f64) -> bool {
        let spacetime = self.geometry.family == GeometryFamily::Minkowski || self.ck_spacetime();
        !spacetime && (size - FRAC_PI_2).abs() <= SOLVE_TOLERANCE
    }
}

/// The marks of a line, which may be on their way from one state to another: how many ticks and arrows, and which way the
/// arrows point, from -1 for back to 1 for forth.
struct Marks {
    ticks: f64,
    arrows: f64,
    turn: f64,
    /// Half of how thick the line is, if it says so.
    thick: f64,
}

impl Marks {
    /// The strokes about the middle of a run, in a picture with that many pixels to a unit.
    fn on(&self, run: &Run, whole: f64, pixels_per_unit: f64) -> Vec<Run> {
        let span = |n: f64, gap: f64| (n - 1.0).max(0.0) * gap;
        let (ticks, arrows) = (span(self.ticks, TICK_GAP), span(self.arrows, ARROW_GAP));
        let between = BETWEEN * self.ticks.min(1.0) * self.arrows.min(1.0);
        let width = ticks + between + arrows;
        // On a line too short for them they are smaller.
        let unit = (whole * pixels_per_unit / (width + 2.0 * TICK)).min(1.0) / pixels_per_unit;
        let stroke = |place: Place, points: &[(f64, f64)]| -> Run {
            let way = Vec2::new(place.along.cos(), place.along.sin());
            let up = Vec2::new(-way.y, way.x);
            points
                .iter()
                .map(|(x, y)| place.at + (way * *x + up * *y) * unit)
                .collect()
        };
        // Ticks and arrows follow each other the way the arrows point. The one being added grows out of the line.
        let turn = self.turn;
        let each = |n: f64, from: f64, gap: f64| {
            (0..n.ceil() as usize).filter_map(move |k| {
                let at = whole / 2.0 + turn * (from + k as f64 * gap - width / 2.0) * unit;
                Some((along(run, at)?, (n - k as f64).min(1.0)))
            })
        };
        let mut strokes: Vec<Run> = each(self.ticks, 0.0, TICK_GAP)
            .map(|(place, size)| {
                let reach = (TICK + self.thick) * size;
                stroke(place, &[(0.0, -reach), (0.0, reach)])
            })
            .collect();
        for (place, size) in each(self.arrows, ticks + between, ARROW_GAP) {
            let (x, y) = (HEAD / 2.0 * self.turn * size, (ARM + self.thick) * size);
            strokes.push(stroke(place, &[(-x, y), (x, 0.0), (-x, -y)]));
        }
        strokes
    }
}

impl Drawn<'_> {
    /// The strokes of `ticks` ticks and `arrows` arrows at the middle of what is seen of a line, and which way the arrows are to
    /// point: 1 for forth, -1 for back. They do, unless another `turn` is given. A vector's arrows point as it does.
    pub fn marks(
        &self,
        id: ObjectId,
        ticks: f64,
        arrows: f64,
        turn: Option<f64>,
    ) -> Option<(f64, Vec<Run>)> {
        let (run, whole) = longest(&self.seen_runs(id))?;
        let place = along(&run, whole / 2.0)?;
        let style = self.style(id);
        let vector = style.is_some_and(|s| s.arrow);
        let forth = vector || (place.along - RIGHTWARD).cos() >= 0.0;
        let usual = if forth { 1.0 } else { -1.0 };
        let marks = Marks {
            ticks,
            arrows,
            turn: turn.unwrap_or(usual),
            thick: style.map_or(0.0, Style::thick),
        };
        Some((usual, marks.on(&run, whole, self.pixels_per_unit())))
    }
}

impl Style {
    /// Half of how thick a line is, if it is drawn otherwise than usual.
    pub(crate) fn thick(&self) -> f64 {
        self.width.unwrap_or(0.0) / 2.0
    }
}

impl GeometryObject {
    /// Whether marks stand at the middle of the object.
    pub(crate) fn is_marked(&self) -> bool {
        self.kind.is_straight()
            && (self.style.as_ref()).is_some_and(|s| s.ticks > 0 || s.parallel > 0)
    }
}

/// How an angle is marked.
pub(crate) struct AngleMark {
    /// Lines about the vertex: how far each point is between the arms, from 0 to 1, and its distance as a part of the radius.
    pub runs: Vec<Vec<(f64, f64)>>,
    /// How much farther out the number stands than beside a single arc, likewise.
    pub outward: f64,
}

/// The mark of an angle that is drawn over `sweep` radians: arcs, or a square if it is a right one that shows one.
pub(crate) fn angle_mark(style: Option<&Style>, sweep: f64, right: bool) -> AngleMark {
    let steps = 2 * ARC_STEPS;
    let points = |distance: &dyn Fn(f64) -> f64| -> Vec<(f64, f64)> {
        (0..=steps)
            .map(|i| f64::from(i) / f64::from(steps))
            .map(|part| (part, distance(part)))
            .collect()
    };
    if right && style.is_some_and(|s| s.square) {
        // Where a ray between the arms meets the farther sides, leaning if the picture does not keep the angle.
        let side = |part: f64| {
            let (before, after) = ((part * sweep).sin(), ((1.0 - part) * sweep).sin());
            SQUARE * sweep.sin() / before.max(after)
        };
        return AngleMark {
            runs: vec![points(&side)],
            outward: 0.0,
        };
    }
    let arcs = style.map_or(1, |s| s.arcs.max(1));
    AngleMark {
        runs: (0..arcs)
            .map(|k| points(&|_| 1.0 + ARC_GAP * f64::from(k)))
            .collect(),
        outward: ARC_GAP * f64::from(arcs - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ViewMap;

    fn drawn(c: &Construction, id: ObjectId, ticks: u8, arrows: u8) -> (f64, Vec<Run>) {
        let frame = (Vec2::new(-10.0, -10.0), Vec2::new(10.0, 10.0));
        Drawn::new(c, ViewMap::PLAIN, frame, 50.0, &[])
            .marks(id, ticks.into(), arrows.into(), None)
            .unwrap()
    }

    fn near(p: Vec2, x: f64, y: f64) {
        assert!(p.distance(Vec2::new(x, y)) < 1e-12, "{p:?}, not {x}, {y}");
    }

    #[test]
    fn ticks_cross_the_middle_of_a_segment_and_keep_their_size() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 2.0)).unwrap();
        let b = c.add_point(Vec2::new(5.0, 2.0)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        for ticks in 1..=3u8 {
            let (_, strokes) = drawn(&c, s, ticks, 0);
            assert_eq!(strokes.len(), usize::from(ticks));
            let half = f64::from(ticks - 1) * TICK_GAP / 100.0;
            near(strokes[0][0], 3.0 - half, 2.0 - TICK / 50.0);
            near(strokes[strokes.len() - 1][1], 3.0 + half, 2.0 + TICK / 50.0);
        }
        c.move_point(b, Vec2::new(1.1, 2.0)).unwrap();
        for stroke in drawn(&c, s, 3, 2).1 {
            assert!(stroke.iter().all(|p| p.x > 1.0 && p.x < 1.1), "{stroke:?}");
        }
    }

    #[test]
    fn the_marks_of_parallel_lines_go_the_same_way() {
        let mut c = Construction::new();
        for degrees in (0..360).step_by(15) {
            let turned = |x: f64, y: f64| {
                let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
                Vec2::new(x * cos - y * sin, x * sin + y * cos)
            };
            let mut ends = Vec::new();
            for (from, to) in [
                (turned(0.0, 0.0), turned(4.0, 0.0)),
                (turned(4.0, 1.0), turned(0.0, 1.0)),
            ] {
                let (a, b) = (c.add_point(from).unwrap(), c.add_point(to).unwrap());
                ends.push(c.add_segment(a, b).unwrap());
            }
            let marks: Vec<(Vec2, Vec2)> = ends
                .iter()
                .map(|id| {
                    let (_, strokes) = drawn(&c, *id, 1, 1);
                    let [tick, arrow] = &strokes[..] else {
                        panic!("a tick and an arrow");
                    };
                    let head = arrow[1] - (arrow[0] + arrow[2]) * 0.5;
                    (head, arrow[1] - (tick[0] + tick[1]) * 0.5)
                })
                .collect();
            let [(head, from), (other, too)] = marks[..] else {
                panic!("two lines");
            };
            assert!(head.distance(other) < 1e-12 && from.distance(too) < 1e-12);
            assert!(head.x * from.x + head.y * from.y > 0.0, "{degrees}");
        }
    }

    #[test]
    fn a_line_is_marked_in_the_middle_of_what_is_seen_of_it() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(-4.0, 3.0)).unwrap();
        let b = c.add_point(Vec2::new(-3.0, 3.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let ray = c.add_ray(a, b).unwrap();
        for (id, middle) in [(line, 0.0), (ray, 3.0)] {
            let (turn, strokes) = drawn(&c, id, 0, 2);
            assert_eq!((turn, strokes.len()), (1.0, 2));
            let sum = strokes[0][1] + strokes[1][1];
            near(sum * 0.5, middle + HEAD / 100.0, 3.0);
        }
    }

    #[test]
    fn a_right_angle_has_a_square_only_where_it_is_asked_for_and_only_at_90_degrees() {
        let square = Style {
            square: true,
            arcs: 2,
            ..Style::default()
        };
        let right = angle_mark(Some(&square), FRAC_PI_2, true);
        assert_eq!(right.runs.len(), 1);
        let corner = right.runs[0][ARC_STEPS as usize];
        assert!((corner.1 - SQUARE * 2f64.sqrt()).abs() < 1e-12);
        for (part, distance) in &right.runs[0] {
            let (sin, cos) = (part * FRAC_PI_2).sin_cos();
            assert!((distance * sin.max(cos) - SQUARE).abs() < 1e-12);
        }
        assert_eq!(angle_mark(Some(&square), 1.57, false).runs.len(), 2);
        assert_eq!(angle_mark(None, FRAC_PI_2, true).runs.len(), 1);
        assert_eq!(angle_mark(None, FRAC_PI_2, true).runs[0][3].1, 1.0);
    }

    #[test]
    fn an_angle_that_a_constraint_keeps_right_is_a_right_one() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.3, -0.7)).unwrap();
        let b = c.add_point(Vec2::new(4.1, 0.9)).unwrap();
        let p = c.add_point(Vec2::new(1.3, 3.1)).unwrap();
        let angle = c.add_angle(b, a, p).unwrap();
        let size = |c: &Construction| c.view_angles(ViewMap::PLAIN)[0].4;
        assert!(!c.is_right_angle(size(&c)));
        c.add_constraint(crate::Constraint::Perpendicular { a, b, c: a, d: p })
            .unwrap();
        c.solve_constraints();
        assert!(c.is_right_angle(size(&c)), "{}", size(&c));
        assert!(c.get(angle).unwrap().style.is_none());
    }
}
