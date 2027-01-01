//! The plane of Moulton: the points of the flat plane, but a line that falls to the right changes its slope where it crosses
//! the y-axis, `bend` times as steep on the right of it.
//!
//! Two points still lie on one line, and through a point there is still one parallel to a line, so nothing of this can be
//! told from a few lines. The theorem of Desargues fails all the same: no coordinates in any field of numbers belong to it.
//! With `bend` 1 it is the plane of Euclid without its lengths.
//!
//! Falling lines are straight once the right half is stretched `bend` times in width, and rising ones are as they are. That
//! is how all of it is computed.

use super::{Drawn, Plane};
use crate::{Construction, ObjectId, ObjectKind, Vec2, PARAMETER_TOLERANCE, RELATIVE_TOLERANCE};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How far a line without an end is drawn.
const REACH: f64 = 1.0e5;
/// The bends there are to choose from, and the one a new plane has.
pub const BENDS: std::ops::RangeInclusive<f64> = 1.0..=3.0;
const USUAL_BEND: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moulton {
    pub bend: f64,
}

impl Default for Moulton {
    fn default() -> Self {
        Self { bend: USUAL_BEND }
    }
}

/// A whole line. One that is not upright is known by its slope on the left of the axis and its height on it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Line {
    Upright(f64),
    Sloped { slope: f64, height: f64 },
}

/// A line, segment or ray: the place with the parameter `t` is `from + t·step` along it, read off its x, or its y when upright.
#[derive(Debug, Clone, Copy)]
struct Track {
    line: Line,
    from: f64,
    step: f64,
    min: f64,
    max: f64,
}

#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Vec2>,
    tracks: HashMap<ObjectId, Track>,
}

/// Where along a line a place is.
fn reading(line: Line, p: Vec2) -> f64 {
    match line {
        Line::Upright(_) => p.y,
        Line::Sloped { .. } => p.x,
    }
}

impl Moulton {
    /// The width in which a falling line is straight.
    fn stretched(self, x: f64) -> f64 {
        if x > 0.0 {
            self.bend * x
        } else {
            x
        }
    }

    fn line(self, a: Vec2, b: Vec2) -> Option<Line> {
        let size = a.x.abs().max(b.x.abs()).max(a.y.abs()).max(b.y.abs());
        let (wide, high) = (b.x - a.x, b.y - a.y);
        if wide.abs().max(high.abs()) <= RELATIVE_TOLERANCE * size || a == b {
            return None;
        }
        if wide.abs() <= RELATIVE_TOLERANCE * size {
            return Some(Line::Upright(a.x));
        }
        let (slope, height) = if high * wide.signum() < 0.0 {
            let slope = high / (self.stretched(b.x) - self.stretched(a.x));
            (slope, a.y - slope * self.stretched(a.x))
        } else {
            (high / wide, a.y - high / wide * a.x)
        };
        Some(Line::Sloped { slope, height })
    }

    /// The slopes of a line on the left and on the right of the axis.
    fn slopes(self, slope: f64) -> [f64; 2] {
        [slope, slope * if slope < 0.0 { self.bend } else { 1.0 }]
    }

    fn place(self, line: Line, at: f64) -> Vec2 {
        match line {
            Line::Upright(x) => Vec2::new(x, at),
            Line::Sloped { slope, height } => {
                let along = if slope < 0.0 { self.stretched(at) } else { at };
                Vec2::new(at, height + slope * along)
            }
        }
    }

    /// Where two whole lines meet: never more than once, and not at all only when they are parallel.
    fn meeting(self, a: Line, b: Line) -> Option<Vec2> {
        let ((m, h), (n, g)) = match (a, b) {
            (Line::Upright(_), Line::Upright(_)) => return None,
            (Line::Upright(x), line) | (line, Line::Upright(x)) => {
                return Some(self.place(line, x))
            }
            (
                Line::Sloped { slope, height },
                Line::Sloped {
                    slope: other,
                    height: level,
                },
            ) => ((slope, height), (other, level)),
        };
        if (m - n).abs() <= RELATIVE_TOLERANCE * m.abs().max(n.abs()) || m == n {
            return None;
        }
        let ([ml, mr], [nl, nr]) = (self.slopes(m), self.slopes(n));
        let left = (g - h) / (ml - nl);
        let x = if left <= 0.0 {
            left
        } else {
            (g - h) / (mr - nr)
        };
        Some(self.place(a, x)).filter(|p| p.is_valid())
    }

    fn at(self, track: Track, t: f64) -> Vec2 {
        self.place(track.line, track.from + t * track.step)
    }

    /// Where two tracks meet, both as far as they go.
    fn crossing(self, a: Track, b: Track) -> Option<Vec2> {
        let p = self.meeting(a.line, b.line)?;
        let on = |t: Track| {
            let along = (reading(t.line, p) - t.from) / t.step;
            along >= t.min - PARAMETER_TOLERANCE && along <= t.max + PARAMETER_TOLERANCE
        };
        (on(a) && on(b)).then_some(p)
    }

    /// The parameter of the place on a track that is drawn nearest to `near`.
    fn nearest(self, track: Track, near: Vec2) -> f64 {
        let kept = |along: f64| ((along - track.from) / track.step).clamp(track.min, track.max);
        let Line::Sloped { slope, height } = track.line else {
            return kept(near.y);
        };
        let [left, right] = self.slopes(slope).map(|m| {
            let along = (near.x + m * (near.y - height)) / (1.0 + m * m);
            (m, along)
        });
        let ends = [left.1.min(0.0), right.1.max(0.0)].map(kept);
        let away = |t: f64| self.at(track, t).distance(near);
        if away(ends[0]) <= away(ends[1]) {
            ends[0]
        } else {
            ends[1]
        }
    }

    /// The track from one place to another that goes on as far as `min` and `max` say.
    fn track(self, a: Vec2, b: Vec2, min: f64, max: f64) -> Option<Track> {
        let line = self.line(a, b)?;
        let from = reading(line, a);
        Some(Track {
            line,
            from,
            step: reading(line, b) - from,
            min,
            max,
        })
    }

    /// The corners of a track as it is drawn.
    fn corners(self, track: Track) -> Vec<Vec2> {
        let far = match track.line {
            Line::Upright(_) => [REACH; 2],
            Line::Sloped { slope, .. } => self.slopes(slope).map(|m| REACH / m.hypot(1.0)),
        };
        let [a, b] =
            [track.min, track.max].map(|t| (track.from + t * track.step).clamp(-far[0], far[1]));
        let mut out = vec![self.place(track.line, a)];
        if matches!(track.line, Line::Sloped { slope, .. } if slope < 0.0) && a * b < 0.0 {
            out.push(self.place(track.line, 0.0));
        }
        out.push(self.place(track.line, b));
        out
    }

    fn figure(self, c: &Construction) -> Figure {
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        let mut figure = Figure::default();
        for object in ordered {
            if let Some(at) = self.point(&figure, &object.kind) {
                figure.points.insert(object.id, at);
            } else if let Some(track) = self.straight(&figure, &object.kind) {
                figure.tracks.insert(object.id, track);
            }
        }
        figure
    }

    fn point(self, figure: &Figure, kind: &ObjectKind) -> Option<Vec2> {
        match kind {
            ObjectKind::Point { position } => Some(*position),
            ObjectKind::Intersection { first, second, .. } => {
                self.crossing(*figure.tracks.get(first)?, *figure.tracks.get(second)?)
            }
            ObjectKind::PointOn {
                curve, parameter, ..
            } => {
                let track = figure.tracks.get(curve)?;
                Some(self.at(*track, parameter.clamp(track.min, track.max)))
                    .filter(|p| p.is_valid())
            }
            _ => None,
        }
    }

    fn straight(self, figure: &Figure, kind: &ObjectKind) -> Option<Track> {
        let at = |id: &ObjectId| figure.points.get(id).copied();
        let endless = f64::INFINITY;
        match kind {
            ObjectKind::Line { start, end } => self.track(at(start)?, at(end)?, -endless, endless),
            ObjectKind::Segment { start, end } => self.track(at(start)?, at(end)?, 0.0, 1.0),
            ObjectKind::Ray { start, through } => {
                self.track(at(start)?, at(through)?, 0.0, endless)
            }
            ObjectKind::Parallel { through, reference } => {
                let p = at(through)?;
                let line = match figure.tracks.get(reference)?.line {
                    Line::Upright(_) => Line::Upright(p.x),
                    Line::Sloped { slope, .. } => {
                        let flat = Line::Sloped { slope, height: 0.0 };
                        let height = p.y - self.place(flat, p.x).y;
                        Line::Sloped { slope, height }
                    }
                };
                Some(Track {
                    line,
                    from: reading(line, p),
                    step: 1.0,
                    min: -endless,
                    max: endless,
                })
            }
            _ => None,
        }
    }

    /// The sides of a polygon in one closed run.
    fn outline(self, figure: &Figure, vertices: &[ObjectId]) -> Option<Vec<Vec2>> {
        let corners: Option<Vec<Vec2>> = vertices
            .iter()
            .map(|v| figure.points.get(v).copied())
            .collect();
        let corners = corners?;
        let mut out = vec![*corners.first()?];
        for (i, a) in corners.iter().enumerate() {
            let side = self.track(*a, corners[(i + 1) % corners.len()], 0.0, 1.0)?;
            out.extend(self.corners(side).into_iter().skip(1));
        }
        Some(out)
    }
}

impl Plane for Moulton {
    fn is_valid(&self) -> bool {
        BENDS.contains(&self.bend)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        matches!(
            kind,
            ObjectKind::Point { .. }
                | ObjectKind::PointOn { .. }
                | ObjectKind::Intersection { .. }
                | ObjectKind::Line { .. }
                | ObjectKind::Segment { .. }
                | ObjectKind::Ray { .. }
                | ObjectKind::Parallel { .. }
                | ObjectKind::Polygon { .. }
                | ObjectKind::Text { .. }
        )
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        self.figure(c).points
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.figure(c).tracks.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = self.figure(c);
        match c.get(id).map(|o| &o.kind) {
            Some(ObjectKind::Polygon { vertices }) => self.outline(&figure, vertices).is_some(),
            Some(ObjectKind::Text { .. }) => true,
            _ => figure.points.contains_key(&id) || figure.tracks.contains_key(&id),
        }
    }

    fn meetings(&self, c: &Construction, first: ObjectId, second: ObjectId) -> Vec<Vec2> {
        let tracks = self.figure(c).tracks;
        let both = tracks.get(&first).zip(tracks.get(&second));
        both.and_then(|(a, b)| self.crossing(*a, *b))
            .into_iter()
            .collect()
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        let track = *self.figure(c).tracks.get(&curve)?;
        Some((track.min.max(-10.0), track.max.min(10.0)))
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        let track = *self.figure(c).tracks.get(&curve)?;
        Some(self.nearest(track, near)).filter(|t| t.is_finite())
    }

    fn curves(&self, c: &Construction, _pixels_per_unit: f64, _tolerance_px: f64) -> Vec<Drawn> {
        let figure = self.figure(c);
        let drawn = |object: &crate::GeometryObject| {
            let corners = match &object.kind {
                ObjectKind::Polygon { vertices } => self.outline(&figure, vertices)?,
                _ => self.corners(*figure.tracks.get(&object.id)?),
            };
            let run = corners.iter().flat_map(|p| [p.x, p.y]).collect();
            Some((object.id, run))
        };
        c.objects.iter().filter_map(drawn).collect()
    }

    /// A segment (0), line (1) or ray (2) while its second point is still being chosen.
    fn ask(&self, _c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        let ("preview", [kind, ax, ay, bx, by]) = (what, with) else {
            return Vec::new();
        };
        let (min, max) = match *kind {
            0.0 => (0.0, 1.0),
            1.0 => (f64::NEG_INFINITY, f64::INFINITY),
            _ => (0.0, f64::INFINITY),
        };
        let track = self.track(Vec2::new(*ax, *ay), Vec2::new(*bx, *by), min, max);
        let corners = track.map_or_else(Vec::new, |t| self.corners(t));
        corners.iter().flat_map(|p| [p.x, p.y]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::PlaneConfig;
    use super::*;
    use crate::geometry::GeometryFamily;

    fn plane(bend: f64) -> Construction {
        Construction::new_plane(PlaneConfig::Moulton(Moulton { bend }))
    }

    fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
        c.add_point(Vec2::new(x, y)).unwrap()
    }

    const PLACES: [(f64, f64); 7] = [
        (-3.0, 2.0),
        (-1.0, -1.5),
        (0.0, 1.0),
        (2.0, 2.0),
        (2.0, -3.0),
        (4.0, 0.5),
        (-3.0, -2.0),
    ];

    #[test]
    fn two_points_lie_on_one_line_and_two_lines_meet_once() {
        let moulton = Moulton::default();
        let mut lines = Vec::new();
        for (i, a) in PLACES.iter().enumerate() {
            for b in &PLACES[i + 1..] {
                let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
                let line = moulton.line(a, b).unwrap();
                for p in [a, b] {
                    let on = moulton.place(line, reading(line, p));
                    assert!(on.distance(p) < 1e-12, "{line:?} misses {p:?}");
                }
                lines.push(line);
            }
        }
        for a in &lines {
            for b in &lines {
                let Some(p) = moulton.meeting(*a, *b) else {
                    continue;
                };
                for line in [*a, *b] {
                    let on = moulton.place(line, reading(line, p));
                    assert!(on.distance(p) < 1e-9, "{a:?} {b:?} {p:?}");
                }
            }
        }
    }

    #[test]
    fn through_a_point_there_is_one_parallel() {
        let mut c = plane(2.5);
        let (a, b, p) = (
            point(&mut c, -2.0, 3.0),
            point(&mut c, 2.0, -1.0),
            point(&mut c, 1.0, 4.0),
        );
        let line = c.add_line(a, b).unwrap();
        let parallel = c.add_parallel(p, line).unwrap();
        assert!(c.add_intersection(line, parallel, 0).is_err());
        // Any other line through the point meets it.
        for (x, y) in PLACES {
            let q = point(&mut c, x, y);
            let other = c.add_line(p, q).unwrap();
            assert!(c.add_intersection(line, other, 0).is_ok(), "{x} {y}");
        }
    }

    #[test]
    fn without_a_bend_it_is_the_flat_plane() {
        let mut flat = Construction::new();
        let mut c = plane(1.0);
        for figure in [&mut flat, &mut c] {
            let ids: Vec<ObjectId> = PLACES.iter().map(|p| point(figure, p.0, p.1)).collect();
            let one = figure.add_line(ids[0], ids[5]).unwrap();
            let two = figure.add_line(ids[1], ids[3]).unwrap();
            let three = figure.add_parallel(ids[4], one).unwrap();
            figure.add_intersection(one, two, 0).unwrap();
            figure.add_intersection(two, three, 0).unwrap();
        }
        let was = flat.positions();
        for (id, at) in c.positions() {
            assert!(was[&id].distance(at) < 1e-12);
        }
    }

    /// Two triangles in perspective from a point, and how far the meetings of their sides are from being on one line.
    fn desargues(bend: f64) -> f64 {
        let moulton = Moulton { bend };
        let centre = Vec2::new(-2.0, 5.0);
        let first = [
            Vec2::new(-3.0, 2.0),
            Vec2::new(-1.5, 2.5),
            Vec2::new(-0.5, 3.0),
        ];
        let along = [-6.0, -1.0, 2.0];
        let second: Vec<Vec2> = first
            .iter()
            .zip(along)
            .map(|(p, x)| moulton.place(moulton.line(centre, *p).unwrap(), x))
            .collect();
        let side = |t: &[Vec2], i: usize| moulton.line(t[i], t[(i + 1) % 3]).unwrap();
        let met: Vec<Vec2> = (0..3)
            .map(|i| {
                let met = moulton.meeting(side(&first, i), side(&second, i));
                met.unwrap()
            })
            .collect();
        let line = moulton.line(met[0], met[1]).unwrap();
        moulton.place(line, reading(line, met[2])).distance(met[2])
    }

    #[test]
    fn the_theorem_of_desargues_fails_once_lines_bend() {
        assert!(desargues(1.0) < 1e-9);
        assert!(desargues(2.0) > 0.05, "{}", desargues(2.0));
    }

    #[test]
    fn a_figure_is_built_drawn_and_kept_in_a_file() {
        let mut c = plane(2.0);
        let ids: Vec<ObjectId> = PLACES[..4]
            .iter()
            .map(|p| point(&mut c, p.0, p.1))
            .collect();
        let segment = c.add_segment(ids[0], ids[1]).unwrap();
        c.add_ray(ids[1], ids[2]).unwrap();
        let polygon = c.add_polygon(&ids).unwrap();
        let fall = [point(&mut c, -2.0, 2.0), point(&mut c, 2.0, -2.0)];
        let line = c.add_line(fall[0], fall[1]).unwrap();
        let on = c.add_point_on(line, Vec2::new(0.1, 0.9)).unwrap();
        assert!(c.add_circle(ids[0], ids[1]).is_err());
        let curves: HashMap<_, _> = c
            .view_curves(c.view_map(), 50.0, 0.25)
            .into_iter()
            .collect();
        assert_eq!(curves[&segment].len(), 4);
        // The line has its corner on the axis.
        assert_eq!(curves[&line].len(), 6);
        assert_eq!(curves[&line][2], 0.0);
        assert!(curves[&polygon].len() >= 10);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.positions()[&on], c.positions()[&on]);
        crate::export::to_svg(&c, &Default::default()).unwrap();
    }

    #[test]
    fn it_is_entered_from_the_flat_plane_and_left_again() {
        let mut c = Construction::new();
        let (a, b) = (point(&mut c, -2.0, 1.0), point(&mut c, 3.0, -1.0));
        c.add_line(a, b).unwrap();
        c.add_circle(a, b).unwrap();
        let blocked = c.switched(GeometryFamily::Moulton, false).unwrap();
        assert_eq!(blocked.unwrap_err().objects.len(), 1);
        let moulton = c.switched(GeometryFamily::Moulton, true).unwrap().unwrap();
        assert_eq!(moulton.objects().len(), 3);
        let flat = moulton.switched(GeometryFamily::Euclidean, false).unwrap();
        assert_eq!(flat.unwrap().objects().len(), 3);
        let bent = moulton
            .with_plane(PlaneConfig::Moulton(Moulton { bend: 3.0 }))
            .unwrap();
        assert_eq!(bent.positions(), moulton.positions());
        let too_far = PlaneConfig::Moulton(Moulton { bend: 9.0 });
        assert!(moulton.with_plane(too_far).is_err());
    }
}
