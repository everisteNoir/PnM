//! The plane of a car: a place has a direction too, and only some ways go from one to the next.
//!
//! A car is a point, the middle of its rear axle, with a heading. It goes straight on or along a circle that is not smaller than
//! its turning circle, and never sideways. So how far it is from one car to another has nothing to do with how near they are:
//! two cars side by side are a long way from each other. Nor is it as far back as it was there, unless the car can reverse. With
//! no turning circle a car turns where it stands, and the ways are those of Euclid.
//!
//! In space the heading is the height, and there every way has a slope that its place sets: this is the geometry of contact.

mod reach;
mod space;
mod ways;

use super::shared::{angle, heading, left, packed, Kept};
use super::{Built, Drawn, Plane};
use crate::elliptic::RING;
use crate::export::{Scene, ScenePath};
use crate::measure::{Measurement, Quantity};
use crate::space::{Item, Vec3};
use crate::{Construction, GeometryError, GeometryObject, ObjectId, ObjectKind, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::rc::Rc;
use ways::{Pose, Way};

/// The radii a turning circle can have.
const CIRCLES: std::ops::RangeInclusive<f64> = 0.0..=3.0;
/// How long the longest drive is that a region is asked for.
const LONGEST: f64 = 1.0e3;
/// How long and wide a car is drawn, in pixels from its rear axle: it is a sign for a place with a direction, of the same size
/// however near one looks.
const REAR: f64 = -9.0;
const FRONT: f64 = 29.0;
const HALF: f64 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Car {
    /// The radius of the circle that the car turns on when it is steered as far as it goes.
    pub circle: f64,
    /// Whether it can go backwards too.
    pub reverse: bool,
}

impl Default for Car {
    fn default() -> Self {
        Self {
            circle: 1.0,
            reverse: false,
        }
    }
}

#[derive(Default)]
struct Figure {
    points: HashMap<ObjectId, Vec2>,
    cars: HashMap<ObjectId, Pose>,
    ways: HashMap<ObjectId, Way>,
    /// The region that is in reach: its rings, and the place on its border that is straight ahead.
    regions: HashMap<ObjectId, (Vec<Vec<Vec2>>, Vec2)>,
    /// What the cars and the points on a way look towards.
    headings: HashMap<ObjectId, f64>,
}

/// How many regions are kept.
const REGIONS_KEPT: usize = 16;

type Rings = Rc<Vec<Vec<Vec2>>>;

fn rings_of(length: f64, reverse: bool) -> Rings {
    REGIONS.with(|kept| {
        let mut kept = kept.borrow_mut();
        if let Some((_, _, rings)) = kept.iter().find(|k| k.0 == length && k.1 == reverse) {
            return rings.clone();
        }
        let rings = Rc::new(reach::rings(length, reverse));
        kept.truncate(REGIONS_KEPT - 1);
        kept.insert(0, (length, reverse, rings.clone()));
        rings
    })
}

thread_local! {
    static KEPT: Kept<Car, Figure> = const { Kept::new() };
    /// The regions that were made last, by their length in turning circles and the gears: they stay the same while cars move.
    static REGIONS: RefCell<Vec<(f64, bool, Rings)>> = const { RefCell::new(Vec::new()) };
}

/// A figure of the car in its own frame, in pixels: the body, the windscreen and the wheels.
fn body() -> Vec<Vec<Vec2>> {
    let round = |x: f64, y: f64, r: f64, from: f64| {
        (0..=4).map(move |i| {
            let a = (from + f64::from(i) / 4.0) * TAU / 4.0;
            Vec2::new(x, y) + heading(a) * r
        })
    };
    let (back, front) = (REAR + 3.0, FRONT - 6.0);
    let mut out: Vec<Vec2> = round(front, HALF - 6.0, 6.0, 0.0)
        .chain(round(back, HALF - 3.0, 3.0, 1.0))
        .chain(round(back, 3.0 - HALF, 3.0, 2.0))
        .chain(round(front, 6.0 - HALF, 6.0, 3.0))
        .collect();
    out.push(out[0]);
    let line = |x0: f64, y0: f64, x1: f64, y1: f64| vec![Vec2::new(x0, y0), Vec2::new(x1, y1)];
    let mut runs = vec![out, line(15.0, 6.0 - HALF, 15.0, HALF - 6.0)];
    for (x, y) in [(0.0, HALF), (0.0, -HALF), (20.0, HALF), (20.0, -HALF)] {
        let y = y + 2.0f64.copysign(y);
        runs.push(line(x - 3.5, y, x + 3.5, y));
    }
    runs
}

/// The figure of a car as it stands there, `pixel` units of the plane to a pixel.
fn standing(car: Pose, pixel: f64) -> Vec<Vec<Vec2>> {
    let ahead = heading(car.heading) * pixel;
    let side = left(ahead);
    let place = |p: Vec2| car.at + ahead * p.x + side * p.y;
    let runs = body().into_iter();
    runs.map(|run| run.into_iter().map(place).collect())
        .collect()
}

/// Runs of which the closed ones have something inside.
fn rings(runs: &[Vec<Vec2>]) -> Vec<f64> {
    let mut out = Vec::new();
    for run in runs {
        if !out.is_empty() {
            out.extend([f64::NAN, RING]);
        }
        out.extend(run.iter().flat_map(|p| [p.x, p.y]));
    }
    out
}

impl Car {
    fn figure(&self, c: &Construction) -> Rc<Figure> {
        KEPT.with(|kept| kept.figure(*self, c, || self.solved(c)))
    }

    fn solved(&self, c: &Construction) -> Figure {
        let mut out = Figure::default();
        let mut ordered: Vec<_> = c.objects.iter().collect();
        ordered.sort_by_key(|o| o.id);
        for GeometryObject { id, kind, .. } in ordered {
            match kind {
                ObjectKind::Point { position } => {
                    out.points.insert(*id, *position);
                }
                ObjectKind::PointOn {
                    curve, parameter, ..
                } => {
                    if let Some(way) = out.ways.get(curve) {
                        let pose = way.at(*parameter);
                        out.points.insert(*id, pose.at);
                        out.headings.insert(*id, pose.heading);
                    }
                }
                ObjectKind::Built { what, of, numbers } => {
                    let car = |at: usize| of.get(at).and_then(|id| out.cars.get(id)).copied();
                    match (what, &numbers[..]) {
                        (Built::Car, [heading]) => {
                            if let Some(at) = of.first().and_then(|id| out.points.get(id)) {
                                let (at, heading) = (*at, *heading);
                                out.cars.insert(*id, Pose { at, heading });
                                out.headings.insert(of[0], heading);
                            }
                        }
                        (Built::Drive, _) => {
                            let way = car(0).zip(car(1)).and_then(|(from, to)| {
                                Way::between(from, to, self.circle, self.reverse)
                            });
                            out.ways.extend(way.map(|way| (*id, way)));
                        }
                        (Built::InReach, [length]) => {
                            let region = car(0).map(|car| self.region(car, *length));
                            out.regions.extend(region.map(|region| (*id, region)));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn region(&self, car: Pose, length: f64) -> (Vec<Vec<Vec2>>, Vec2) {
        let ahead = heading(car.heading);
        let front = car.at + ahead * length;
        if self.circle == 0.0 {
            let ring = (0..=180).map(|i| car.at + heading(f64::from(i) * TAU / 180.0) * length);
            return (vec![ring.collect()], front);
        }
        let side = left(ahead);
        let place = |p: Vec2| car.at + (ahead * p.x + side * p.y) * self.circle;
        let rings = rings_of(length / self.circle, self.reverse);
        let placed = |ring: &Vec<Vec2>| ring.iter().copied().map(place).collect();
        (rings.iter().map(placed).collect(), front)
    }

    /// The length of the shortest drive that brings a car to a place, however it then stands.
    fn least(&self, car: Pose, to: Vec2) -> f64 {
        let (d, ahead) = (to - car.at, heading(car.heading));
        if self.circle == 0.0 {
            return d.length();
        }
        let side = left(ahead);
        let seen = Vec2::new(d.x * ahead.x + d.y * ahead.y, d.x * side.x + d.y * side.y);
        reach::least(seen * (1.0 / self.circle), self.reverse) * self.circle
    }
}

impl Plane for Car {
    fn is_valid(&self) -> bool {
        CIRCLES.contains(&self.circle)
    }

    fn supports(&self, kind: &ObjectKind) -> bool {
        match kind {
            ObjectKind::Built { what, of, numbers } => match (what, &of[..], &numbers[..]) {
                (Built::Car, [_], [_]) => true,
                (Built::Drive, [from, to], []) => from != to,
                (Built::InReach, [_], [length]) => *length > 0.0 && *length <= LONGEST,
                _ => false,
            },
            ObjectKind::Point { .. }
            | ObjectKind::PointOn { .. }
            | ObjectKind::Measure { .. }
            | ObjectKind::Text { .. } => true,
            _ => false,
        }
    }

    fn measures(&self, quantity: Quantity) -> bool {
        quantity == Quantity::Length
    }

    /// A car stands on a point that no other one stands on, and the rest is made of cars.
    fn check(&self, c: &Construction) -> Result<(), GeometryError> {
        let wrong = |what: &str| Err(GeometryError::InvalidProject(what.into()));
        let mut taken = Vec::new();
        for object in &c.objects {
            let ObjectKind::Built { what, of, .. } = &object.kind else {
                continue;
            };
            for id in of {
                let part = &c.get(*id).ok_or(GeometryError::UnknownObject(*id))?.kind;
                let car = matches!(
                    part,
                    ObjectKind::Built {
                        what: Built::Car,
                        ..
                    }
                );
                if (*what == Built::Car && !part.is_point()) || (*what != Built::Car && !car) {
                    return wrong(
                        "a car stands on a point, and ways and regions are those of cars",
                    );
                }
            }
            if *what == Built::Car {
                if taken.contains(&of[0]) {
                    return wrong("there is a car on this point already");
                }
                taken.push(of[0]);
            }
        }
        Ok(())
    }

    fn positions(&self, c: &Construction) -> HashMap<ObjectId, Vec2> {
        self.figure(c).points.clone()
    }

    fn curve_defined(&self, c: &Construction, id: ObjectId) -> bool {
        self.figure(c).ways.contains_key(&id)
    }

    fn object_defined(&self, c: &Construction, id: ObjectId) -> bool {
        let figure = self.figure(c);
        matches!(
            c.get(id).map(|o| &o.kind),
            Some(ObjectKind::Text { .. } | ObjectKind::Measure { .. })
        ) || figure.points.contains_key(&id)
            || figure.cars.contains_key(&id)
            || figure.ways.contains_key(&id)
            || figure.regions.contains_key(&id)
    }

    fn meetings(&self, _c: &Construction, _first: ObjectId, _second: ObjectId) -> Vec<Vec2> {
        Vec::new()
    }

    fn range(&self, c: &Construction, curve: ObjectId) -> Option<(f64, f64)> {
        self.figure(c).ways.get(&curve).map(|_| (0.0, 1.0))
    }

    fn project(&self, c: &Construction, curve: ObjectId, near: Vec2) -> Option<f64> {
        Some(self.figure(c).ways.get(&curve)?.nearest(near))
    }

    fn curves(&self, c: &Construction, pixels_per_unit: f64, tolerance_px: f64) -> Vec<Drawn> {
        let figure = self.figure(c);
        let pixel = 1.0 / pixels_per_unit;
        let drawn = |object: &GeometryObject| {
            let run = if let Some(way) = figure.ways.get(&object.id) {
                let run = way.drawn(tolerance_px * pixel);
                packed(&[run.into_iter().map(|pose| pose.at).collect()])
            } else if let Some(car) = figure.cars.get(&object.id) {
                rings(&standing(*car, pixel))
            } else {
                rings(&figure.regions.get(&object.id)?.0)
            };
            Some((object.id, run))
        };
        c.objects.iter().filter_map(drawn).collect()
    }

    fn measurements(&self, c: &Construction, _pixels_per_unit: f64) -> Vec<Measurement> {
        let figure = self.figure(c);
        let measured = |object: &GeometryObject| {
            let ObjectKind::Measure { targets, .. } = &object.kind else {
                return None;
            };
            let target = targets.first()?;
            let way = figure.ways.get(target);
            let found = way.map(|way| (way.length(), way.at(0.5).at)).or_else(|| {
                let (_, front) = figure.regions.get(target)?;
                match &c.get(*target)?.kind {
                    ObjectKind::Built { numbers, .. } => Some((*numbers.first()?, *front)),
                    _ => None,
                }
            });
            Some(Measurement {
                id: object.id,
                value: found.map(|(value, _)| value),
                anchor: found.map_or(Vec2::new(f64::NAN, f64::NAN), |(_, at)| at),
                dimension: None,
            })
        };
        c.objects.iter().filter_map(measured).collect()
    }

    /// The usual picture, with what is in reach and the cars filled.
    fn scene(&self, c: &Construction) -> Option<Scene> {
        let mut scene = crate::export_curved::scene(c);
        let figure = self.figure(c);
        let pixel = scene.width() / 800.0;
        for object in c.objects.iter().filter(|o| !o.hidden) {
            let runs = if let Some(car) = figure.cars.get(&object.id) {
                standing(*car, pixel).into_iter().take(1).collect()
            } else if let Some((rings, _)) = figure.regions.get(&object.id) {
                rings.clone()
            } else {
                continue;
            };
            let mut style = object.style.clone().unwrap_or_default();
            style.opacity = Some(0.14 * style.opacity.unwrap_or(1.0));
            let path = ScenePath {
                runs,
                filled: true,
                style,
            };
            scene.paths.insert(0, path);
        }
        Some(scene)
    }

    fn items(&self, c: &Construction, rise: f64) -> Vec<Item> {
        space::items(self, c, rise)
    }

    fn under(&self, c: &Construction, origin: Vec3, direction: Vec3) -> Option<Vec2> {
        space::under(self, c, (origin, direction), None)
    }

    fn under_held(
        &self,
        c: &Construction,
        origin: Vec3,
        direction: Vec3,
        held: Vec2,
    ) -> Option<Vec2> {
        space::under(self, c, (origin, direction), Some(held))
    }

    fn lies(&self, _c: &Construction) -> Option<(f64, u8, Vec2)> {
        Some((space::UNIT, 0, Vec2::ZERO))
    }

    /// A car is turned about its rear axle, and the border of what is in reach goes to where it is pulled.
    fn pulled(
        &self,
        c: &Construction,
        id: ObjectId,
        from: Vec2,
        to: Vec2,
        reach: f64,
    ) -> Option<Vec<f64>> {
        let ObjectKind::Built { what, of, numbers } = &c.get(id)?.kind else {
            return None;
        };
        let figure = self.figure(c);
        match what {
            Built::Car => {
                let car = figure.cars.get(&id)?;
                let (d, was) = (to - car.at, from - car.at);
                if d.length() <= reach / 2.0 {
                    return Some(numbers.clone());
                }
                let by = if was.length() <= reach / 2.0 {
                    angle(d) - car.heading
                } else {
                    angle(d) - angle(was)
                };
                let to = car.heading + by;
                Some(vec![to - TAU * (to / TAU).round()])
            }
            Built::InReach => {
                let car = figure.cars.get(of.first()?)?;
                let least = self.least(*car, to);
                (least > 0.0 && least <= LONGEST).then(|| vec![least])
            }
            _ => None,
        }
    }

    fn ask(&self, c: &Construction, what: &str, with: &[f64]) -> Vec<f64> {
        match (what, with) {
            // How long the drive to a place is at least for this car.
            ("least", [id, x, y]) => {
                let figure = self.figure(c);
                let car = figure.cars.get(&ObjectId(*id as u32));
                car.map_or_else(Vec::new, |car| vec![self.least(*car, Vec2::new(*x, *y))])
            }
            // What tells that a way has become another one, and not only moved: its middle, and its stretches as they follow
            // each other.
            ("ways", []) => {
                let figure = self.figure(c);
                let mut out = Vec::new();
                for object in &c.objects {
                    if let Some(way) = figure.ways.get(&object.id) {
                        let middle = way.at(0.5).at;
                        let kind = way
                            .pieces
                            .iter()
                            .filter(|p| p.length.abs() > 0.1)
                            .fold(0.0, |sum, p| {
                                sum * 6.0 + 2.0 + p.steer + 3.0 * f64::from(p.length < 0.0)
                            });
                        out.extend([f64::from(object.id.0), 3.0, middle.x, middle.y, kind]);
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
