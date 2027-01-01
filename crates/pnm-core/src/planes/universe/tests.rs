use super::super::lorentz::{interval, meetings};
use super::super::PlaneConfig;
use super::*;
use crate::geometry::GeometryFamily;

fn universe(name: &str) -> Construction {
    Construction::new_plane(PlaneConfig::Universe(Universe::named(name).unwrap()))
}

fn point(c: &mut Construction, x: f64, t: f64) -> ObjectId {
    c.add_point(Vec2::new(x, t)).unwrap()
}

fn close(a: f64, b: f64, off: f64) {
    assert!((a - b).abs() <= off * (1.0 + b.abs()), "{a} is not {b}");
}

/// A universe without growth, whose size is always 1.
fn still() -> Universe {
    Universe {
        nodes: Corners::new(&[Vec2::new(1.0, 1.0), Vec2::new(4.0, 1.0)]).unwrap(),
    }
}

fn defined(c: &Construction, id: ObjectId) -> bool {
    c.own_plane().unwrap().object_defined(c, id)
}

const TIMES: [f64; 8] = [1.0e-3, 0.2, 0.5, 1.0, 1.7, 4.0, 11.0, 300.0];

#[test]
fn with_matter_or_radiation_the_size_is_a_power_of_the_time() {
    for (name, power) in [("matter", 2.0 / 3.0), ("radiation", 0.5)] {
        let cosmos = Cosmos::new(Universe::named(name).unwrap());
        for t in TIMES {
            let (a, grows) = cosmos.size(t);
            close(a, t.powf(power), 1e-12);
            close(grows, power * t.powf(power - 1.0), 1e-12);
        }
    }
}

/// With `a = t^p` light has come `∫ dt/a = t^(1-p)/(1-p)` in `x`, which is `t/(1-p)` long: 3t with matter and 2t with radiation.
#[test]
fn the_particle_horizon_is_3t_with_matter_and_2t_with_radiation() {
    for (name, times) in [("matter", 3.0), ("radiation", 2.0)] {
        let cosmos = Cosmos::new(Universe::named(name).unwrap());
        for t in TIMES {
            let e = Vec2::new(-1.0, t);
            let (size, far) = cosmos.horizon(Built::ParticleHorizon, e).unwrap();
            close(size, times * t, 1e-12);
            close(cosmos.size(t).0 * (far.x - e.x), times * t, 1e-12);
            assert_eq!(cosmos.horizon(Built::EventHorizon, e), None);
        }
        // The same, asked and measured in a document.
        let mut c = universe(name);
        let e = point(&mut c, 2.0, 4.0);
        let told = c.ask_plane("horizons", &[2.0, 4.0]);
        close(told[0], times * 4.0, 1e-12);
        assert!(told[1].is_nan());
        let seen = c
            .add_built(Built::ParticleHorizon, vec![e], Vec::new())
            .unwrap();
        let radius = c.add_measure(Quantity::Radius, vec![seen]).unwrap();
        assert!(c.add_measure(Quantity::Length, vec![seen]).is_err());
        let measured = c.measurements(50.0);
        assert_eq!(measured[0].id, radius);
        close(measured[0].value.unwrap(), times * 4.0, 1e-12);
    }
}

/// Light that is sent at `t₁` to a galaxy that is `d` away arrives when `3(t₂^⅓ - t₁^⅓) = d` with matter and
/// `2(√t₂ - √t₁) = d` with radiation, and `a` has become `a(t₂)/a(t₁)` times as large by then.
#[test]
fn redshift_is_the_ratio_of_the_sizes_at_the_two_times() {
    for (name, power) in [("matter", 2.0 / 3.0), ("radiation", 0.5)] {
        for (sent, far) in [(1.0, 1.5), (0.3, -2.0), (4.0, 0.4)] {
            let rest = 1.0 - power;
            let arrives = (f64::powf(sent, rest) + rest * f64::abs(far)).powf(1.0 / rest);
            let mut c = universe(name);
            let (a, b) = (point(&mut c, 0.5, sent), point(&mut c, 0.5 + far, 2.0));
            let galaxies = [a, b].map(|p| c.add_built(Built::Galaxy, vec![p], Vec::new()).unwrap());
            let light = c
                .add_built(Built::Signals, galaxies.to_vec(), vec![0.5, 3.0])
                .unwrap();
            c.add_measure(Quantity::Redshift, vec![light]).unwrap();
            let value = c.measurements(50.0)[0].value.unwrap();
            close(value, f64::powf(arrives / sent, power), 1e-9);
            let drawn: HashMap<_, _> = c
                .view_curves(c.view_map(), 50.0, 0.25)
                .into_iter()
                .collect();
            let run = drawn[&light].split(|v| v.is_nan()).next().unwrap();
            let end = &run[run.len() - 2..];
            close(end[0], 0.5 + far, 1e-9);
            close(end[1], arrives, 1e-9);
        }
    }
}

/// A universe of any shape: the ratio holds there too, and the time between two signals grows by it in the end.
#[test]
fn redshift_holds_in_a_universe_shaped_by_hand() {
    let nodes = [(0.4, 0.7), (2.0, 0.9), (3.0, 2.5), (9.0, 3.0)].map(|(t, a)| Vec2::new(t, a));
    let shaped = Universe {
        nodes: Corners::new(&nodes).unwrap(),
    };
    assert!(shaped.is_valid());
    let cosmos = Cosmos::new(shaped);
    let mut c = Construction::new_plane(PlaneConfig::Universe(shaped));
    let (a, b) = (point(&mut c, 0.0, 1.0), point(&mut c, 2.0, 1.0));
    let galaxies = [a, b].map(|p| c.add_built(Built::Galaxy, vec![p], Vec::new()).unwrap());
    let pause = 1.0e-4;
    let light = c
        .add_built(Built::Signals, galaxies.to_vec(), vec![pause, 2.0])
        .unwrap();
    c.add_measure(Quantity::Redshift, vec![light]).unwrap();
    let value = c.measurements(50.0)[0].value.unwrap();
    let figure = shaped.solved(&c);
    let arrived = |i: usize| figure.pictures[&light].paths[i].nodes.last().unwrap().at;
    close(
        value,
        cosmos.size(arrived(0).y).0 / cosmos.size(1.0).0,
        1e-9,
    );
    close((arrived(1).y - arrived(0).y) / pause, value, 1e-3);
}

/// Where the size grows as the square of the time in the end, light of the time `t` gets only `∫ dt/a` far.
#[test]
fn an_event_horizon_is_there_only_where_growth_speeds_up() {
    let cosmos = Cosmos::new(Universe::named("faster").unwrap());
    let e = Vec2::new(0.0, 8.0);
    let (size, far) = cosmos.horizon(Built::EventHorizon, e).unwrap();
    // After the last node `a = a₈(t/8)²`, and `a₈·∫ dt/a = 8²·(1/8) = 8`.
    close(size, 8.0, 1e-12);
    let arrives = |x: f64| {
        let light = Path::from(
            &cosmos,
            Vec2::new(x, 8.0),
            cosmos.light(Vec2::new(x, 8.0))[1],
            0.0,
            f64::INFINITY,
        )
        .unwrap();
        let home = Path::from(&cosmos, e, Vec2::new(0.0, 1.0), 0.0, f64::INFINITY).unwrap();
        !meetings(&cosmos, &light, &home).is_empty()
    };
    assert!(arrives(far.x * 0.95) && !arrives(far.x * 1.0001));
    // There is a first galaxy to be seen, too.
    assert!(cosmos.horizon(Built::ParticleHorizon, e).is_some());
    let mut c = universe("faster");
    let p = point(&mut c, 1.0, 2.0);
    let last = c
        .add_built(Built::EventHorizon, vec![p], Vec::new())
        .unwrap();
    assert!(defined(&c, last));
    let matter = PlaneConfig::Universe(Universe::default());
    assert!(!defined(&c.with_plane(matter).unwrap(), last));
}

/// Without growth it is a part of Minkowski's plane.
#[test]
fn without_growth_it_is_minkowskis_plane() {
    let cosmos = Cosmos::new(still());
    let places = [(-2.0, 1.0), (0.5, 3.0), (1.0, 0.7), (4.0, 3.2), (-1.0, 9.0)];
    for (i, a) in places.iter().enumerate() {
        for b in &places[i + 1..] {
            let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
            let flat = crate::minkowski::interval(a, b);
            close(interval(&cosmos, a, b).unwrap(), flat, 1e-10);
            let path = Path::between(&cosmos, a, b, 0.0, 1.0).unwrap();
            let middle = path.at(&cosmos, 0.5).at;
            assert!(middle.distance((a + b) * 0.5) < 1e-10);
        }
    }
    assert_eq!(
        cosmos.light(places.map(|p| Vec2::new(p.0, p.1))[0])[0],
        Vec2::new(1.0, 1.0)
    );
}

/// What is the same everywhere keeps `a²·dx/ds` along every free path; at the fastest place of a space-like one `a` is that.
#[test]
fn free_paths_keep_their_momentum_and_arrive() {
    for name in NAMES {
        let cosmos = Cosmos::new(Universe::named(name).unwrap());
        let places = [
            (-3.0, 1.0),
            (0.0, 0.2),
            (0.4, 5.0),
            (2.0, 1.0),
            (3.0, 7.5),
            (-1.0, 3.0),
        ];
        for (i, a) in places.iter().enumerate() {
            for b in &places[i + 1..] {
                let (a, b) = (Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
                let Some(path) = Path::between(&cosmos, a, b, 0.0, 1.0) else {
                    panic!("{name}: no path from {a:?} to {b:?}");
                };
                let end = path.nodes.last().unwrap();
                assert!(end.at.distance(b) < 1e-9, "{name}: {end:?} {b:?}");
                let momentum =
                    |n: &super::super::lorentz::Node| cosmos.size(n.at.y).0.powi(2) * n.way.x;
                let square = cosmos.square(a, path.nodes[0].way);
                for node in &path.nodes {
                    close(momentum(node), momentum(&path.nodes[0]), 1e-8);
                    close(cosmos.square(node.at, node.way), square, 1e-8);
                }
                let (there, back) = (interval(&cosmos, a, b), interval(&cosmos, b, a));
                close(there.unwrap(), back.unwrap(), 1e-8);
            }
        }
        // A galaxy is a free path, and its clock shows the time of the universe.
        let (a, b) = (Vec2::new(1.0, 0.5), Vec2::new(1.0, 6.0));
        close(interval(&cosmos, a, b).unwrap(), -5.5, 1e-10);
        // Two events of one moment: nearly their distance then when they are close, and more when they are far apart.
        let (a, b) = (Vec2::new(0.0, 2.0), Vec2::new(0.01, 2.0));
        let size = cosmos.size(2.0).0;
        close(interval(&cosmos, a, b).unwrap(), 0.01 * size, 1e-7);
        let b = Vec2::new(2.0, 2.0);
        assert!(interval(&cosmos, a, b).unwrap() > 2.0 * size);
    }
}

#[test]
fn light_lines_meet_as_computed_by_hand() {
    // With radiation light from x₀ is at x₀ ± 2(√t - √t₀).
    let mut c = universe("radiation");
    let (a, b) = (point(&mut c, -1.0, 1.0), point(&mut c, 2.0, 1.0));
    let (right, left) = (
        c.add_null_line(a, 0).unwrap(),
        c.add_null_line(b, 1).unwrap(),
    );
    let met = c.add_intersection(right, left, 0).unwrap();
    let at = c.positions()[&met];
    close(at.x, 0.5, 1e-9);
    close(at.y, (1.0_f64 + 0.75).powi(2), 1e-9);
    // And before, since light lines are endless: at √t = 1 - 0.75 they would have met if they ran the other way.
    let (other, one) = (
        c.add_null_line(a, 1).unwrap(),
        c.add_null_line(b, 0).unwrap(),
    );
    let met = c.add_intersection(other, one, 0).unwrap();
    close(c.positions()[&met].y, (1.0_f64 - 0.75).powi(2), 1e-9);
    let on = c.add_point_on(right, Vec2::new(0.9, 3.2)).unwrap();
    let at = c.positions()[&on];
    close(at.x, -1.0 + 2.0 * (at.y.sqrt() - 1.0), 1e-9);
}

#[test]
fn the_curve_is_shaped_by_its_handles() {
    let matter = Universe::default();
    let valid = |nodes: &[Vec2]| {
        let shaped = Universe {
            nodes: Corners::new(nodes).unwrap(),
        };
        assert!(shaped.is_valid(), "{nodes:?}");
    };
    for handle in 0..7 {
        for to in [
            (0.0, -5.0),
            (20.0, 20.0),
            (3.0, 0.1),
            (3.0, 9.0),
            (0.1, 2.0),
            (6.0, 2.9),
        ] {
            let to = Vec2::new(to.0, to.1);
            let (nodes, at) = matter.dragged(handle, to).unwrap();
            valid(&nodes);
            assert!(nodes.len() < 4 || nodes.contains(&at));
        }
    }
    assert!(matter.dragged(7, Vec2::ZERO).is_none());
    // The place between the second and the third node becomes a node.
    let (nodes, at) = matter.dragged(5, Vec2::new(2.5, 1.6)).unwrap();
    assert_eq!((nodes.len(), at), (5, Vec2::new(2.5, 1.6)));
    // Onto its neighbour it is gone.
    let (nodes, _) = matter.dragged(1, Vec2::new(0.6, 0.6)).unwrap();
    assert_eq!(nodes.len(), 3);
    // On the way to another universe every one in between is one, and it begins and ends where it should.
    let shaped = Universe {
        nodes: Corners::new(&nodes).unwrap(),
    };
    for (which, name) in NAMES.iter().enumerate() {
        for part in [0.0, 0.3, 0.9, 1.0] {
            let told = Construction::new_plane(PlaneConfig::Universe(shaped))
                .ask_plane("toward", &[which as f64, part]);
            let nodes: Vec<Vec2> = told.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
            valid(&nodes);
            if part == 1.0 {
                assert_eq!(nodes, Universe::named(name).unwrap().nodes.as_slice());
            }
        }
    }
    let begins = Cosmos::new(Universe {
        nodes: Corners::new(&shaped.toward(&Universe::default(), 0.0)).unwrap(),
    });
    let shaped = Cosmos::new(shaped);
    for t in [0.2, 1.0, 2.0, 5.0, 9.0] {
        close(begins.size(t).0, shaped.size(t).0, 0.02);
    }
}

#[test]
fn numbers_that_make_no_universe_are_refused() {
    let with = |nodes: &[(f64, f64)]| {
        let nodes: Vec<Vec2> = nodes.iter().map(|(t, a)| Vec2::new(*t, *a)).collect();
        Universe {
            nodes: Corners::new(&nodes).unwrap(),
        }
    };
    assert!(with(&[(1.0, 1.0), (2.0, 2.0)]).is_valid());
    for wrong in [
        vec![],
        vec![(1.0, 1.0)],
        vec![(1.0, 1.0), (1.0, 2.0)],
        vec![(2.0, 1.0), (1.0, 2.0)],
        vec![(1.0, 2.0), (2.0, 1.0)],
        vec![(1.0, 0.1), (1.1, 6.0)],
        vec![(-1.0, 1.0), (2.0, 2.0)],
        vec![(1.0, f64::NAN), (2.0, 2.0)],
        vec![(1.0, 1.0), (2.0, f64::INFINITY)],
    ] {
        assert!(!with(&wrong).is_valid(), "{wrong:?}");
    }
}

#[test]
fn a_figure_is_built_drawn_and_kept_in_a_file() {
    let mut c = universe("faster");
    let (a, b, d) = (
        point(&mut c, -1.0, 1.0),
        point(&mut c, 0.5, 4.0),
        point(&mut c, 2.0, 1.5),
    );
    let segment = c.add_segment(a, b).unwrap();
    let line = c.add_line(a, d).unwrap();
    c.add_ray(d, b).unwrap();
    let middle = c.add_midpoint(a, b).unwrap();
    let lights = [0, 1].map(|i| c.add_null_line(a, i).unwrap());
    let galaxies = [a, d].map(|p| c.add_built(Built::Galaxy, vec![p], Vec::new()).unwrap());
    let signals = c
        .add_built(Built::Signals, galaxies.to_vec(), vec![1.0, 5.0])
        .unwrap();
    let on = c.add_point_on(line, Vec2::new(0.3, 1.2)).unwrap();
    let met = c.add_intersection(lights[0], galaxies[1], 0).unwrap();
    for what in [Built::ParticleHorizon, Built::EventHorizon] {
        c.add_built(what, vec![b], Vec::new()).unwrap();
    }
    c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
    c.add_measure(Quantity::Length, vec![segment]).unwrap();
    c.add_measure(Quantity::Redshift, vec![signals]).unwrap();
    assert!(c.objects().iter().all(|o| defined(&c, o.id)));
    // What means nothing here, and what does not fit together.
    assert!(c.add_circle(a, b).is_err());
    assert!(c.add_built(Built::Galaxy, vec![line], Vec::new()).is_err());
    assert!(c
        .add_built(Built::Signals, vec![a, b], vec![1.0, 5.0])
        .is_err());
    assert!(c
        .add_built(Built::Signals, galaxies.to_vec(), vec![0.0, 5.0])
        .is_err());
    assert!(c
        .add_built(Built::PadicTriangle, vec![a, b, d], Vec::new())
        .is_err());
    // The half of a path is half as long.
    let world = Cosmos::new(Universe::named("faster").unwrap());
    let at = c.positions();
    let whole = interval(&world, at[&a], at[&b]).unwrap();
    close(
        interval(&world, at[&a], at[&middle]).unwrap(),
        whole / 2.0,
        1e-9,
    );
    assert_eq!(c.measurements(50.0)[0].value, c.measurements(50.0)[1].value);
    let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back, c);
    for id in [on, met] {
        assert_eq!(back.positions()[&id], c.positions()[&id]);
    }
    let svg = crate::export::to_svg(&c, &Default::default()).unwrap();
    assert!(svg.len() > 1000 && !svg.contains("NaN"));
}

#[test]
fn signals_are_pulled_apart_along_their_clock() {
    let mut c = universe("matter");
    let (a, b) = (point(&mut c, 0.0, 1.0), point(&mut c, 1.0, 1.0));
    let galaxies = [a, b].map(|p| c.add_built(Built::Galaxy, vec![p], Vec::new()).unwrap());
    let light = c
        .add_built(Built::Signals, galaxies.to_vec(), vec![1.0, 4.0])
        .unwrap();
    // The third one leaves at the time 3; when it leaves at 4 there are 3/2 between two.
    let pull = |from: Vec2| {
        let plane = Universe::default();
        plane.pulled(&c, light, from, Vec2::new(0.1, 4.0), 0.3)
    };
    let numbers = pull(Vec2::new(0.05, 3.0)).unwrap();
    close(numbers[0], 1.5, 1e-6);
    assert_eq!(numbers[1], 4.0);
    assert_eq!(pull(Vec2::new(0.5, 3.0)), None);
}

#[test]
fn it_is_entered_from_the_flat_plane_and_left_again() {
    let mut c = Construction::new();
    let (a, b) = (point(&mut c, -2.0, 1.0), point(&mut c, 3.0, 2.0));
    c.add_line(a, b).unwrap();
    c.add_circle(a, b).unwrap();
    let before = point(&mut c, 1.0, -1.0);
    // The circle means nothing here, and the last point, which is from before the beginning, comes to it.
    let blocked = c.switched(GeometryFamily::Universe, false).unwrap();
    assert_eq!(blocked.unwrap_err().objects.len(), 1);
    let inside = c.switched(GeometryFamily::Universe, true).unwrap().unwrap();
    assert_eq!(inside.objects().len(), 4);
    assert_eq!(
        inside.own_plane().unwrap().positions(&inside)[&before],
        Vec2::new(1.0, EARLIEST)
    );
    let flat = inside.switched(GeometryFamily::Euclidean, false).unwrap();
    assert_eq!(flat.unwrap().objects().len(), 4);
    // A point that is pulled below the beginning stays at it.
    let plane = Universe::default();
    assert_eq!(
        plane.admit(Vec2::new(1.0, -3.0)),
        Some(Vec2::new(1.0, EARLIEST))
    );
    assert_eq!(plane.admit(Vec2::new(1.0, 2.0 * FAR)), None);
}

#[test]
fn in_space_the_universe_goes_round_once_and_is_as_wide_as_it_is_large() {
    let universe = Universe::default();
    let cosmos = Cosmos::new(universe);
    for t in [0.5, 2.0, 7.0] {
        let at = |x: f64| cosmos.rolled(Vec2::new(x, t), 1.0);
        for x in [-3.0, 0.0, 1.0, 2.5] {
            let out = at(x).x.hypot(at(x).y);
            close(out, t.powf(2.0 / 3.0) * ROUND / UNIT, 1e-12);
        }
        assert!(at(-PI * ROUND).sub(at(PI * ROUND)).length() < 1e-12);
    }
    // It rises from the flat picture without a jump.
    for (x, t) in [(-3.0, 1.0), (2.0, 6.0), (0.0, 0.01)] {
        let e = Vec2::new(x, t);
        let flat = cosmos.rolled(e, 0.0);
        assert_eq!(flat, Vec3::new(0.0, x / UNIT, (t - MIDDLE) / UNIT));
        assert!(cosmos.rolled(e, 1e-6).sub(flat).length() < 1e-4);
    }
    // A ray from outside to an event comes to it again.
    let e = Vec2::new(1.2, 5.0);
    let at = cosmos.rolled(e, 1.0);
    let c = Construction::new_plane(PlaneConfig::Universe(universe));
    let eye = Vec3::new(at.x * 4.0, at.y * 4.0, at.z);
    let seen = c.plane_under(eye, at.sub(eye)).unwrap();
    assert!(seen.distance(e) < 0.02, "{seen:?}");
    let mut c = c;
    let p = point(&mut c, 1.0, 2.0);
    c.add_built(Built::Galaxy, vec![p], Vec::new()).unwrap();
    for rise in [0.0, 0.4, 1.0] {
        assert_eq!(c.plane_items(rise).len(), 3);
    }
}

/// A clock that passes another one sends to the one side before and to the other after.
#[test]
fn signals_find_a_clock_that_is_passed() {
    let mut c = universe("matter");
    let (a, b) = (point(&mut c, -1.0, 1.0), point(&mut c, 1.0, 5.0));
    let passes = c.add_line(a, b).unwrap();
    let e = point(&mut c, 0.0, 1.0);
    let galaxy = c.add_built(Built::Galaxy, vec![e], Vec::new()).unwrap();
    let light = c
        .add_built(Built::Signals, vec![passes, galaxy], vec![0.7, 9.0])
        .unwrap();
    let figure = Universe::named("matter").unwrap().solved(&c);
    let paths = &figure.pictures[&light].paths;
    assert_eq!(paths.len(), 9);
    let way = |p: &Path| p.nodes[p.nodes.len() - 1].at.x - p.nodes[0].at.x;
    assert!(way(&paths[0]) > 0.0 && way(&paths[8]) < 0.0);
    for path in paths {
        close(path.nodes[path.nodes.len() - 1].at.x, 0.0, 1e-7);
    }
}

/// The 3D view makes its surface anew when this number changes.
#[test]
fn another_curve_has_another_surface() {
    let of = |name| universe(name).ask_plane("flat", &[]);
    assert_eq!(of("matter").len(), 1);
    assert_eq!(of("matter"), of("matter"));
    assert!(of("matter") != of("radiation") && of("matter") != of("faster"));
}

/// A time is written as `τ` and a length as `σ`, flat and in space, and the redshift as what it is.
#[test]
fn intervals_are_written_by_their_kind() {
    let mut c = universe("matter");
    let (a, b) = (point(&mut c, 0.0, 1.0), point(&mut c, 0.0, 4.0));
    c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
    let horizon = c
        .add_built(Built::ParticleHorizon, vec![b], Vec::new())
        .unwrap();
    c.add_measure(Quantity::Radius, vec![horizon]).unwrap();
    let galaxies = [-1.0, 0.5].map(|x| {
        let event = point(&mut c, x, 1.0);
        c.add_built(Built::Galaxy, vec![event], Vec::new()).unwrap()
    });
    let light = c
        .add_built(Built::Signals, galaxies.to_vec(), vec![1.0, 2.0])
        .unwrap();
    c.add_measure(Quantity::Redshift, vec![light]).unwrap();
    let svg = crate::export::to_svg(&c, &crate::export::ExportOptions::default()).unwrap();
    let items = c.own_plane().unwrap().items(&c, 1.0);
    let words: Vec<&str> = items.iter().filter_map(|i| i.label.as_deref()).collect();
    for text in ["τ = 3", "σ = 12", "1+z = 2.25"] {
        assert!(svg.contains(text), "{text} is not in the picture");
        assert!(words.contains(&text), "{text} is not among {words:?}");
    }
}
