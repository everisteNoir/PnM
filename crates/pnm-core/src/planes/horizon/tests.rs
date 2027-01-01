use super::super::lorentz::{interval, meetings};
use super::*;

const ALL: f64 = f64::INFINITY;

fn close(a: f64, b: f64, tolerance: f64) {
    assert!(
        (a - b).abs() <= tolerance * (1.0 + b.abs()),
        "{a} is not {b}"
    );
}

fn hole(mass: f64) -> Horizon {
    Horizon { mass, penrose: 0.0 }
}

fn document(mass: f64) -> Construction {
    Construction::new_plane(PlaneConfig::Horizon(hole(mass)))
}

fn point(c: &mut Construction, x: f64, t: f64) -> ObjectId {
    c.add_point(Vec2::new(x, t)).unwrap()
}

/// Events `(T, x)` inside, outside and near the horizon of a hole with the mass 1, on the right.
const EVENTS: [(f64, f64); 9] = [
    (-3.0, 6.0),
    (0.0, 5.0),
    (4.0, 7.5),
    (0.5, 2.0),
    (1.0, 2.2),
    (-1.0, 1.8),
    (2.0, 1.0),
    (0.0, 0.4),
    (6.0, 0.1),
];

#[test]
fn the_metric_changes_as_it_says_and_light_has_no_length() {
    for mass in [0.3, 1.0, 2.0] {
        let world = hole(mass);
        for x in [-7.0, -2.0, -0.3, 0.2, 1.0, 4.0] {
            let h = 1e-5;
            let (now, lo, hi) = (world.form(x), world.form(x - h), world.form(x + h));
            for i in 0..3 {
                close(now[i + 3], (hi[i] - lo[i]) / (2.0 * h), 1e-7);
            }
            close(now[0] * now[2] - now[1] * now[1], -1.0, 1e-12);
            let e = Vec2::new(0.3, x);
            for way in world.light(e) {
                close(world.square(e, way), 0.0, 1e-12);
                assert!(way.x > 0.0);
            }
            // What falls from rest far away shows the time of the chart.
            close(world.square(e, Vec2::new(1.0, world.flow(x))), -1.0, 1e-12);
        }
    }
}

#[test]
fn light_to_the_left_keeps_its_number() {
    for mass in [0.0, 0.5, 1.0] {
        let world = hole(mass);
        for (t, x) in EVENTS {
            let e = Vec2::new(t, x);
            let light = Path::from(&world, e, world.light(e)[1], -3.0, 3.0).unwrap();
            for node in &light.nodes {
                close(world.arrival(node.at), world.arrival(e), 1e-9);
            }
        }
    }
}

/// Without a mass it is Minkowski's plane, in every interval, line of light and middle.
#[test]
fn without_a_mass_it_is_the_plane_of_minkowski() {
    let mut hole = document(0.0);
    let mut flat = Construction::new_minkowski();
    let places = [
        (-2.0, -1.0),
        (1.0, 3.0),
        (3.0, 0.5),
        (0.0, 0.0),
        (-1.0, 0.0),
    ];
    let build = |c: &mut Construction| {
        let p: Vec<ObjectId> = places.iter().map(|(x, t)| point(c, *x, *t)).collect();
        let mut asked = Vec::new();
        for (i, a) in p.iter().enumerate() {
            for b in &p[i + 1..] {
                asked.push(c.add_measure(Quantity::Distance, vec![*a, *b]).unwrap());
            }
        }
        let middle = c.add_midpoint(p[0], p[2]).unwrap();
        let line = c.add_line(p[0], p[1]).unwrap();
        let light = c.add_null_line(p[2], 1).unwrap();
        let met = c.add_intersection(line, light, 0).unwrap();
        (asked, middle, met)
    };
    let (asked, middle, met) = build(&mut hole);
    let (known, half, cut) = build(&mut flat);
    let values = |c: &Construction| -> HashMap<ObjectId, f64> {
        let all = c.view_measurements(c.view_map(), 100.0).into_iter();
        all.map(|m| (m.id, m.value.unwrap())).collect()
    };
    let (here, there) = (values(&hole), values(&flat));
    for (a, b) in asked.iter().zip(&known) {
        close(here[a], there[b], 1e-9);
    }
    let (here, there) = (hole.positions(), flat.positions());
    for (a, b) in [(middle, half), (met, cut)] {
        assert!(here[&a].distance(there[&b]) < 1e-9);
    }
}

/// From the horizon to the middle it takes `4M/3` of one's own time, and nothing stops before.
#[test]
fn from_the_horizon_to_the_middle_it_takes_four_thirds_of_the_mass() {
    for mass in [0.5, 1.0, 1.7] {
        let world = hole(mass);
        for side in [1.0, -1.0] {
            let Some(Made::Path(path)) =
                world.make(Built::Faller, Vec2::new(0.0, 2.0 * mass * side))
            else {
                panic!("nothing falls");
            };
            let end = path.nodes[path.nodes.len() - 1];
            assert!(world.swallows(end.at));
            close(end.at.x, 4.0 * mass / 3.0, 1e-7);
            // Its parameter is its own time, for it goes through one of `T` while it shows one.
            close(end.s, 4.0 * mass / 3.0, 1e-7);
            close(world.left(2.0 * mass), 4.0 * mass / 3.0, 1e-12);
            for node in &path.nodes {
                close(node.way.y, world.flow(node.at.y), 1e-7);
            }
        }
    }
}

#[test]
fn free_paths_arrive_wherever_they_go() {
    for mass in [0.5, 1.0] {
        let world = hole(mass);
        for (i, a) in EVENTS.iter().enumerate() {
            for b in &EVENTS[i + 1..] {
                let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
                let Some(size) = interval(&world, a, b) else {
                    // Only events that are beside each other can be without one.
                    let light = Path::from(&world, a, world.light(a)[0], -ALL, ALL).unwrap();
                    let later = |p: Vec2| world.arrival(p) - world.arrival(a);
                    let met = light
                        .nodes
                        .iter()
                        .find(|n| world.arrival(n.at) >= world.arrival(b));
                    assert!(
                        later(b) * (b.x - met.map_or(b.x + 1.0, |n| n.at.x)) <= 0.0,
                        "{a:?} and {b:?} are not joined"
                    );
                    continue;
                };
                let path = Path::between(&world, a, b, 0.0, 1.0).unwrap();
                assert!(path.at(&world, 1.0).at.distance(b) < 1e-8);
                // The way back is as long, and so is the mirror image.
                close(interval(&world, b, a).unwrap(), size, 1e-7);
                let flip = |e: Vec2| Vec2::new(e.x, -e.y);
                close(interval(&world, flip(a), flip(b)).unwrap(), size, 1e-7);
                assert!(interval(&world, a, flip(b)).is_none());
            }
        }
    }
}

/// What falls straight from rest far away is a free path, and the longest time between two of its events.
#[test]
fn a_falling_clock_shows_the_time_between_its_events() {
    let world = hole(1.0);
    let Some(Made::Path(path)) = world.make(Built::Faller, Vec2::new(0.0, 5.0)) else {
        panic!("nothing falls");
    };
    let (a, b) = (path.at(&world, -2.0).at, path.at(&world, 5.0).at);
    assert!(b.y < 2.0, "it has gone in");
    close(interval(&world, a, b).unwrap(), -7.0, 1e-8);
}

#[test]
fn nothing_comes_out_of_the_horizon() {
    let world = hole(1.0);
    for x in [1.99, 1.5, 0.3] {
        let e = Vec2::new(0.0, x);
        for way in world.light(e) {
            let light = Path::from(&world, e, way, 0.0, ALL).unwrap();
            let nodes = &light.nodes;
            assert!(nodes.windows(2).all(|n| n[1].at.y < n[0].at.y));
            assert!(world.swallows(nodes[nodes.len() - 1].at));
        }
        assert!(world.make(Built::Hovering, e).is_none());
    }
    // Light outwards from just outside gets away, and on the horizon it stays.
    let outwards = |x: f64| {
        let e = Vec2::new(0.0, x);
        Path::from(&world, e, world.light(e)[0], 0.0, ALL).unwrap()
    };
    let gone = outwards(2.1);
    assert!(gone.nodes[gone.nodes.len() - 1].at.y > 50.0);
    for node in outwards(2.0).nodes.iter().filter(|n| n.at.x < 9.0) {
        close(node.at.y, 2.0, 1e-9);
    }
}

/// Two clocks at rest see each other by `√((1-2M/r)/(1-2M/r'))`, and what one that falls sends from inside never arrives.
#[test]
fn signals_are_stretched_and_end_with_the_horizon() {
    let mut c = document(1.0);
    let clock = |c: &mut Construction, what, x: f64, t: f64| {
        let event = point(c, x, t);
        c.add_built(what, vec![event], Vec::new()).unwrap()
    };
    let near = clock(&mut c, Built::Hovering, 3.0, -2.0);
    let far = clock(&mut c, Built::Hovering, 6.0, 0.0);
    let falls = clock(&mut c, Built::Faller, 4.0, 0.0);
    let signals = |c: &mut Construction, from, to, every, count| {
        let light = c
            .add_built(Built::Signals, vec![from, to], vec![every, count])
            .unwrap();
        (
            light,
            c.add_measure(Quantity::Redshift, vec![light]).unwrap(),
        )
    };
    let (_, up) = signals(&mut c, near, far, 1.0, 3.0);
    let (_, down) = signals(&mut c, far, near, 1.0, 3.0);
    let (light, falling) = signals(&mut c, falls, far, 0.5, 8.0);
    let all = c.view_measurements(c.view_map(), 100.0);
    let value = |id| all.iter().find(|m| m.id == id).unwrap().value.unwrap();
    let slow = |r: f64| (1.0 - 2.0 / r).sqrt();
    close(value(up), slow(6.0) / slow(3.0), 1e-8);
    close(value(down), slow(3.0) / slow(6.0), 1e-8);
    // At the distance 4 it falls with `β = √½`, and its light keeps `1 - β` of its energy on the way to where nothing flows.
    close(value(falling), slow(6.0) / (1.0 - 0.5f64.sqrt()), 1e-8);
    // It falls for (2/3)·4·√2 in all: of its eight signals some come out and the last go to the middle.
    let figure = hole(1.0).solved(&c);
    let ends: Vec<f64> = figure.pictures[&light]
        .paths
        .iter()
        .map(|p| p.nodes[p.nodes.len() - 1].at.y)
        .collect();
    assert_eq!(ends.len(), 8);
    let inside = |from: &Path| from.nodes[0].at.y < 2.0;
    for path in &figure.pictures[&light].paths {
        let end = path.nodes[path.nodes.len() - 1].at;
        if inside(path) {
            assert!(figure.world.swallows(end));
        } else {
            close(end.y, 6.0, 1e-7);
        }
    }
    assert!(ends.iter().any(|x| *x > 5.0) && ends.iter().any(|x| *x < 0.1));
}

#[test]
fn every_picture_can_be_read_again() {
    let pictures = [
        (0.0, 0.0),
        (1.0, 0.0),
        (0.0, 1.0),
        (0.1, 1.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (1.0, 0.2),
        (1.0, 0.5),
        (1.0, 0.8),
        (0.0, 0.7),
        (0.05, 0.3),
    ];
    for (mass, penrose) in pictures {
        let plane = Horizon { mass, penrose };
        for (t, x) in EVENTS {
            for e in [Vec2::new(t, x), Vec2::new(-t, -x)] {
                let at = plane.lay(e);
                let back = plane
                    .read(at)
                    .unwrap_or_else(|| panic!("{e:?} is lost with {mass} at {penrose}"));
                assert!(
                    back.distance(e) < 1e-6,
                    "{e:?} came back as {back:?} with {mass} at {penrose}"
                );
                assert_eq!(plane.admit(at), Some(at));
            }
        }
    }
}

/// On the way from the plane without a hole to the lightest one a few events near the middle may be lost, but not the others.
#[test]
fn light_holes_are_passed_in_the_diagram() {
    for mass in [0.01, 0.03, 0.06, 0.09] {
        let plane = Horizon { mass, penrose: 1.0 };
        for (t, x) in EVENTS {
            let e = Vec2::new(t, x);
            let back = plane.read(plane.lay(e)).unwrap();
            assert!(back.distance(e) < 1e-5, "{e:?} is {back:?} with {mass}");
        }
    }
}

#[test]
fn light_goes_at_45_degrees_in_the_diagram() {
    for mass in [0.0, 0.1, 1.0, 2.0] {
        let plane = Horizon { mass, penrose: 1.0 };
        for (t, x) in EVENTS {
            let e = Vec2::new(t, x);
            for way in plane.light(e) {
                let light = Path::from(&plane, e, way, 0.0, 0.5).unwrap();
                let (a, b) = (plane.lay(e), plane.lay(light.nodes[1].at));
                close((b.x - a.x).abs(), b.y - a.y, 1e-9);
            }
        }
    }
}

/// A point that is pulled to where nothing is stays at the border, and stays there when it is put where it is again.
#[test]
fn points_stay_where_there_is_something() {
    for (mass, penrose) in [(1.0, 0.0), (0.0, 1.0), (0.1, 1.0), (1.0, 1.0), (2.0, 1.0)] {
        let plane = Horizon { mass, penrose };
        for at in [
            (0.0, 0.0),
            (0.0, 5.0),
            (9.0, 9.0),
            (-20.0, 1.0),
            (3.0, 2.34),
            (-3.0, -2.2),
            (0.001, 2.0),
        ] {
            let put = plane.admit(Vec2::new(at.0, at.1)).unwrap();
            assert_eq!(plane.admit(put), Some(put), "{at:?} with {mass}");
            assert!(plane.read(put).is_some());
        }
    }
    assert_eq!(hole(1.0).admit(Vec2::new(0.0, 1.0)).unwrap().y, 1.0);
    assert_eq!(hole(0.0).admit(Vec2::ZERO), Some(Vec2::ZERO));
}

/// Another view or another mass leaves every event at its time and its place.
#[test]
fn events_stay_the_same_in_every_view() {
    let mut c = document(1.0);
    let (a, b) = (point(&mut c, 5.0, -1.0), point(&mut c, 1.0, 2.0));
    let m = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
    let value = |c: &Construction| {
        let all = c.view_measurements(c.view_map(), 100.0);
        all.iter().find(|n| n.id == m).unwrap().value.unwrap()
    };
    let size = value(&c);
    for penrose in [0.3, 0.5, 0.9, 1.0] {
        let config = Horizon { mass: 1.0, penrose };
        let other = c.with_plane(PlaneConfig::Horizon(config)).unwrap();
        close(value(&other), size, 1e-7);
        let back = other.with_plane(PlaneConfig::Horizon(hole(1.0))).unwrap();
        assert!(back.positions()[&b].distance(Vec2::new(1.0, 2.0)) < 1e-9);
    }
    // All the way down to no hole at all nothing is refused.
    let seen = c
        .with_plane(PlaneConfig::Horizon(Horizon {
            mass: 1.0,
            penrose: 1.0,
        }))
        .unwrap();
    for i in 0..=100 {
        let mass = f64::from(i) / 100.0;
        seen.with_plane(PlaneConfig::Horizon(Horizon { mass, penrose: 1.0 }))
            .unwrap();
    }
}

#[test]
fn a_file_brings_it_back() {
    let mut c = document(1.5);
    let e = point(&mut c, 4.0, 0.0);
    c.add_built(Built::Faller, vec![e], Vec::new()).unwrap();
    let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(again, c);
    let wrong = |config| c.with_plane(PlaneConfig::Horizon(config)).is_err();
    assert!(wrong(Horizon {
        mass: -1.0,
        penrose: 0.0
    }));
    assert!(wrong(Horizon {
        mass: 1.0,
        penrose: 1.5
    }));
    assert!(c.add_built(Built::Galaxy, vec![e], Vec::new()).is_err());
}

#[test]
fn its_lines_and_edges_are_all_somewhere() {
    for (mass, penrose) in [(0.0, 0.0), (1.0, 0.0), (1.0, 0.4), (1.0, 1.0), (0.0, 1.0)] {
        let plane = Horizon { mass, penrose };
        let c = Construction::new_plane(PlaneConfig::Horizon(plane));
        for (what, with) in [("grid", vec![-7.0, -4.0, 7.0, 4.0, 1.0]), ("edges", vec![])] {
            let runs = c.ask_plane(what, &with);
            assert_eq!(runs.len() % 2, 0);
            for p in runs.chunks(2) {
                assert!(p[0].is_nan() && p[1].is_finite() || p[0].is_finite() && p[1].is_finite());
                if penrose == 1.0 && !p[0].is_nan() {
                    assert!(p[0].abs() < 7.1 && p[1].abs() < 4.1, "{p:?}");
                }
            }
        }
    }
}

/// An export has the horizon as a dashed line in either view.
#[test]
fn an_export_shows_the_horizon() {
    for penrose in [0.0, 1.0] {
        let mut c = Construction::new_plane(PlaneConfig::Horizon(Horizon { mass: 1.0, penrose }));
        for (x, y) in [(-4.0, -1.0), (4.0, 1.5)] {
            point(&mut c, x, y);
        }
        let svg = crate::export::to_svg(&c, &crate::export::ExportOptions::default()).unwrap();
        assert!(svg.contains("stroke-dasharray"), "{svg}");
    }
}

/// In space the horizon is a tube of the radius `2M`, and every light cone stands on six sides of the hole.
#[test]
fn in_space_the_cones_stand_round_the_hole() {
    let mut c = document(1.0);
    let e = point(&mut c, 3.0, 0.0);
    for index in [0, 1] {
        c.add_null_line(e, index).unwrap();
    }
    let plane = hole(1.0);
    for row in plane.tube(1.0) {
        for at in row {
            close(at.x.hypot(at.y), 2.0 / UNIT, 1e-12);
        }
    }
    let cones = plane.cones(&c, 1.0);
    assert_eq!(cones.len(), 2 * CONES);
    // Each leans inwards: its middle is nearer to the hole than its tip.
    for cone in cones.iter().step_by(2) {
        let ItemKind::Polyline { runs } = &cone.kind else {
            panic!("a cone has lines");
        };
        let rim = &runs[0][..RIBS];
        let sum = rim.iter().fold((0.0, 0.0), |s, p| (s.0 + p.x, s.1 + p.y));
        let middle = (sum.0 / RIBS as f64).hypot(sum.1 / RIBS as f64);
        let tip = runs[1][0];
        let leans = (2.0f64 / 3.0).sqrt() * CONE / UNIT;
        close(middle, tip.x.hypot(tip.y) - leans, 1e-9);
    }
    // The diagram goes over into the chart while it rises.
    let seen = c
        .with_plane(PlaneConfig::Horizon(Horizon {
            mass: 1.0,
            penrose: 1.0,
        }))
        .unwrap();
    let at = |c: &Construction| {
        let items = c.plane_items(1.0).into_iter();
        let mut points = items.filter_map(|i| match i.kind {
            ItemKind::Point { position } => Some(position),
            _ => None,
        });
        points.next().unwrap()
    };
    assert!(at(&c).sub(at(&seen)).length() < 1e-9);
    let down = Vec3::new(-1.0, 0.0, 0.0);
    let met = seen.plane_under(Vec3::new(4.0, 3.0 / UNIT, 0.0), down);
    assert!(met.unwrap().distance(seen.positions()[&e]) < 1e-8);
}

/// Where light that comes in crosses one that falls.
#[test]
fn paths_meet_inside_too() {
    let world = hole(1.0);
    let a = Vec2::new(0.0, 4.0);
    let Some(Made::Path(falls)) = world.make(Built::Faller, a) else {
        panic!("nothing falls");
    };
    let from = Vec2::new(1.0, 5.0);
    let light = Path::from(&world, from, world.light(from)[1], -ALL, ALL).unwrap();
    let met = meetings(&world, &falls, &light);
    assert_eq!(met.len(), 1);
    close(world.arrival(met[0].at), world.arrival(from), 1e-9);
}

/// Light outwards that is followed back in the diagram ends at its border, and does not run along it.
#[test]
fn light_ends_at_the_border_of_the_diagram() {
    for mass in [0.1, 1.0, 2.0] {
        let plane = Horizon { mass, penrose: 1.0 };
        for x in [0.5, 1.0, 1.7, 3.0].map(|y: f64| y * 2.0 * mass) {
            let e = Vec2::new(0.0, x);
            let light = Path::from(&plane, e, plane.light(e)[0], -ALL, 0.0).unwrap();
            let (start, end) = (plane.lay(light.nodes[0].at), plane.lay(e));
            close(end.x - start.x, end.y - start.y, 1e-3);
            close((start.x + start.y) / 2.0, WIDE * FRAC_PI_4, 1e-4);
        }
    }
}
