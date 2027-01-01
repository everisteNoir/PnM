//! The cars in space: the heading is the height, and the top of the box is its floor again.
//!
//! A car that looks along `x` stands half-way up. There every turn to the left climbs as steeply as the turning circle allows,
//! every turn to the right falls, and straight on is level. Below on the floor are the shadows, and what is in reach.

use super::ways::{bend, Pose};
use super::{standing, Car};
use crate::planes::raised::{dressed, ground};
use crate::planes::shared::cross;
use crate::planes::Plane;
use crate::sconstruct::measure_number;
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryObject, ObjectKind, Vec2};
use std::f64::consts::TAU;

/// How many units of the plane one of space is, and the height of the box in space.
pub(super) const UNIT: f64 = 1.6;
const HIGH: f64 = 3.2;
/// Half the side of the box, in units of the plane, at least and at most, and how much more than the figure it is.
const SIDES: std::ops::RangeInclusive<f64> = 3.5..=40.0;
const ROOM: f64 = 0.5;
/// How near a ray has to pass a car, in units of the plane, to mean a place at its height.
const NEAR: f64 = 0.8;

fn at(p: Vec2, z: f64) -> Vec3 {
    Vec3::new(p.x / UNIT, p.y / UNIT, z)
}

fn height(heading: f64, rise: f64) -> f64 {
    HIGH * rise * bend(heading) / TAU
}

fn floor(rise: f64) -> f64 {
    -HIGH * rise / 2.0
}

/// A way in the box: where it leaves through the top or the floor it goes on at the other.
fn climbing(way: &[Pose], rise: f64) -> Vec<Vec<Vec3>> {
    let mut out: Vec<Vec<Vec3>> = vec![Vec::new()];
    let level = |p: &Pose| (p.heading / TAU).round();
    let mut add = |run: Vec3, new: bool| {
        if new {
            out.push(Vec::new());
        }
        out.last_mut().into_iter().for_each(|last| last.push(run));
    };
    add(at(way[0].at, height(way[0].heading, rise)), false);
    for pair in way.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (from, to) = (level(&a), level(&b));
        if from != to {
            let side = (to - from).signum();
            let border = (from + side / 2.0) * TAU;
            let part = (border - a.heading) / (b.heading - a.heading);
            let place = a.at + (b.at - a.at) * part;
            add(at(place, side * HIGH * rise / 2.0), false);
            add(at(place, -side * HIGH * rise / 2.0), true);
        }
        add(at(b.at, height(b.heading, rise)), false);
    }
    out
}

/// Twice the area inside of a ring, negative when it goes clockwise.
fn turning(ring: &[Vec2]) -> f64 {
    ring.windows(2).map(|p| cross(p[0], p[1])).sum()
}

/// A region as one line round all of it: it goes round the outside, and across to each hole, round that the other way and back.
fn round(rings: &[Vec<Vec2>]) -> Vec<Vec2> {
    let mut rings: Vec<Vec<Vec2>> = rings.to_vec();
    rings.sort_by(|a, b| turning(b).abs().total_cmp(&turning(a).abs()));
    let mut out: Vec<Vec2> = Vec::new();
    for mut ring in rings {
        let outside = out.is_empty();
        if (turning(&ring) > 0.0) != outside {
            ring.reverse();
        }
        let back = out.last().copied();
        out.extend(ring);
        out.extend(back);
    }
    out
}

fn line(object: &GeometryObject, runs: Vec<Vec<Vec3>>, strong: f64) -> Item {
    let mut item = dressed(object, Item::polyline(None, runs));
    item.opacity *= strong;
    item
}

fn inside(object: &GeometryObject, rings: &[Vec<Vec2>], z: f64, strong: f64) -> Item {
    let ring: Vec<Vec3> = round(rings).into_iter().map(|p| at(p, z)).collect();
    let kind = ItemKind::Polygon { ring };
    let mut item = dressed(
        object,
        Item {
            kind,
            ..Item::point(None, at(Vec2::ZERO, z))
        },
    );
    item.opacity = strong;
    item
}

/// The floor with its squares, `half` to each side, and the box over it.
fn room(half: f64, rise: f64) -> Vec<Item> {
    let lifted = |runs: Vec<[Vec2; 2]>, z: f64| -> Vec<Vec<Vec3>> {
        let run = |run: [Vec2; 2]| run.map(|p| at(p, z)).to_vec();
        runs.into_iter().map(run).collect()
    };
    let most = half.ceil() as i32 - 1;
    let squares = (-most..=most).map(f64::from).flat_map(|t| {
        [
            [Vec2::new(t, -half), Vec2::new(t, half)],
            [Vec2::new(-half, t), Vec2::new(half, t)],
        ]
    });
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, y)| Vec2::new(x * half, y * half));
    let sides = || (0..4).map(|i| [corners[i], corners[(i + 1) % 4]]).collect();
    let low = floor(rise);
    let mut edges = lifted(sides(), -low);
    edges.extend(corners.map(|p| vec![at(p, low), at(p, -low)]));
    vec![
        ground(Item::polyline(None, lifted(squares.collect(), low)), 0.13),
        ground(Item::polyline(None, lifted(sides(), low)), 0.4),
        ground(Item::polyline(None, edges), 0.25 * rise),
    ]
}

pub(super) fn items(plane: &Car, c: &Construction, rise: f64) -> Vec<Item> {
    let figure = plane.figure(c);
    let low = floor(rise);
    // In a picture where a unit of space has 100 pixels.
    let pixel = UNIT / 100.0;
    let ways = figure.ways.values().flat_map(|way| way.drawn(pixel));
    let far = (ways.map(|pose| pose.at))
        .chain(
            figure
                .regions
                .values()
                .flat_map(|(rings, _)| rings.iter().flatten().copied()),
        )
        .chain(figure.points.values().copied())
        .fold(0.0, |far: f64, p| far.max(p.x.abs()).max(p.y.abs()));
    let mut out = room((far + ROOM).clamp(*SIDES.start(), *SIDES.end()), rise);
    let seen = || c.objects.iter().filter(|o| !o.hidden);
    let on_floor = |runs: &[Vec<Vec2>]| -> Vec<Vec<Vec3>> {
        let down = |run: &Vec<Vec2>| run.iter().map(|p| at(*p, low)).collect();
        runs.iter().map(down).collect()
    };
    for object in seen() {
        if let Some((rings, _)) = figure.regions.get(&object.id) {
            out.push(line(object, on_floor(rings), 1.0));
            out.push(inside(object, rings, low, 0.16));
        } else if let Some(way) = figure.ways.get(&object.id) {
            let drawn = way.drawn(pixel / 4.0);
            let shadow = vec![drawn.iter().map(|pose| pose.at).collect()];
            out.push(line(object, on_floor(&shadow), 0.32 * rise));
            out.push(line(object, climbing(&drawn, rise), 1.0));
        } else if let Some(car) = figure.cars.get(&object.id) {
            let z = height(car.heading, rise);
            let runs = standing(*car, pixel);
            let up = |run: &Vec<Vec2>| run.iter().map(|p| at(*p, z)).collect::<Vec<_>>();
            out.push(line(
                object,
                vec![vec![at(car.at, low), at(car.at, z)]],
                0.35 * rise,
            ));
            out.push(line(object, runs.iter().map(up).collect(), 1.0));
            out.push(inside(object, &runs[..1], z, 0.3));
        }
    }
    let of = |p: Vec2, object: &GeometryObject| {
        let heading = figure.headings.get(&object.id);
        at(p, heading.map_or(low, |heading| height(*heading, rise)))
    };
    let words = |object: &GeometryObject, text: String, position: Vec3| {
        let kind = ItemKind::Label { position };
        dressed(
            object,
            Item {
                label: Some(text),
                kind,
                ..Item::point(None, position)
            },
        )
    };
    for m in plane.measurements(c, 1.0) {
        let Some(object) = c.get(m.id).filter(|o| !o.hidden) else {
            continue;
        };
        let (ObjectKind::Measure { quantity, targets }, Some(value)) = (&object.kind, m.value)
        else {
            continue;
        };
        let way = targets.first().and_then(|id| figure.ways.get(id));
        let z = way.map_or(low, |way| height(way.at(0.5).heading, rise));
        let text = format!("{} = {}", quantity.symbol(), measure_number(value));
        out.push(words(object, text, at(m.anchor, z)));
    }
    let (texts, live) = (c.text_positions(), c.live_texts());
    for object in seen() {
        if let (ObjectKind::Text { content, .. }, Some(p)) = (&object.kind, texts.get(&object.id)) {
            let shown = live.get(&object.id).map_or(content, |text| &text.shown);
            out.push(words(object, shown.clone(), at(*p, low)));
        } else if let Some(p) = figure.points.get(&object.id) {
            out.push(dressed(
                object,
                Item::point(object.drawn_name(), of(*p, object)),
            ));
        }
    }
    out
}

/// The place under a ray: at the height of the car that is `held` or that it passes close to, or else on the floor.
pub(super) fn under(
    plane: &Car,
    c: &Construction,
    (origin, direction): (Vec3, Vec3),
    held: Option<Vec2>,
) -> Option<Vec2> {
    let level = |z: f64| {
        let along = (z - origin.z) / direction.z;
        let p = origin.add(direction.scale(along));
        Some(Vec2::new(p.x * UNIT, p.y * UNIT)).filter(|p| along > 0.0 && p.is_valid())
    };
    let figure = plane.figure(c);
    let near = figure.cars.values().filter_map(|car| {
        let p = level(height(car.heading, 1.0))?;
        Some((held.unwrap_or(p).distance(car.at), p))
    });
    near.filter(|(d, _)| *d < NEAR)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
        .or_else(|| level(floor(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planes::{Built, PlaneConfig};

    fn cars() -> Construction {
        let plane = Car {
            circle: 1.0,
            reverse: false,
        };
        let mut c = Construction::new_plane(PlaneConfig::Car(plane));
        let mut car = |x: f64, heading: f64| {
            let at = c.add_point(Vec2::new(x, 0.0)).unwrap();
            c.add_built(Built::Car, vec![at], vec![heading]).unwrap()
        };
        let (a, b) = (car(-2.0, 2.5), car(2.0, -2.5));
        c.add_built(Built::Drive, vec![a, b], Vec::new()).unwrap();
        c.add_built(Built::InReach, vec![a], vec![2.0]).unwrap();
        c
    }

    /// A way that turns past the far side goes on at the other end of the box, and stays in it.
    #[test]
    fn what_leaves_by_the_top_comes_in_by_the_floor() {
        let c = cars();
        let drawn = |rise: f64| c.plane_items(rise);
        for item in drawn(1.0) {
            let ItemKind::Polyline { runs } = &item.kind else {
                continue;
            };
            for p in runs.iter().flatten() {
                assert!(p.z.abs() <= HIGH / 2.0 + 1e-12);
            }
            for pair in runs
                .iter()
                .filter(|r| r.len() > 2)
                .flat_map(|r| r.windows(2))
            {
                assert!((pair[1].z - pair[0].z).abs() < 0.3);
            }
        }
        // Before it has risen all is flat.
        let flat = |item: &Item| match &item.kind {
            ItemKind::Polyline { runs } => runs.iter().flatten().all(|p| p.z == 0.0),
            ItemKind::Polygon { ring } => ring.iter().all(|p| p.z == 0.0),
            ItemKind::Point { position } | ItemKind::Label { position } => position.z == 0.0,
            _ => false,
        };
        assert!(drawn(0.0).iter().all(flat));
    }

    /// The one line round a region with holes has the area that the region has.
    #[test]
    fn a_region_is_filled_without_its_holes() {
        let rings = super::super::reach::rings(5.8, false);
        assert!(rings.len() > 1);
        let sizes = rings.iter().map(|ring| turning(ring).abs() / 2.0);
        let whole = sizes.clone().fold(0.0, f64::max);
        let holes = sizes.sum::<f64>() - whole;
        let area = turning(&round(&rings)) / 2.0;
        assert!(holes > 0.1, "{holes}");
        assert!((area - (whole - holes)).abs() < 1e-9, "{area} of {whole}");
    }

    #[test]
    fn a_ray_finds_the_height_of_a_car() {
        let c = cars();
        let z = height(2.5, 1.0);
        let down = Vec3::new(0.3, 0.0, -1.0);
        let from = |p: Vec3| p.add(down.scale(-4.0));
        let found = c
            .plane_under(from(at(Vec2::new(-2.0, 0.1), z)), down)
            .unwrap();
        assert!(found.distance(Vec2::new(-2.0, 0.1)) < 1e-12);
        let found = c
            .plane_under(from(at(Vec2::new(5.0, 5.0), floor(1.0))), down)
            .unwrap();
        assert!(found.distance(Vec2::new(5.0, 5.0)) < 1e-12);
        // However far it is pulled at once, a car that is held stays at its height.
        let (held, to) = (Vec2::new(-2.0, 0.0), Vec2::new(5.0, 5.0));
        let found = c.plane_under_held(from(at(to, z)), down, held).unwrap();
        assert!(found.distance(to) < 1e-12);
    }
}
