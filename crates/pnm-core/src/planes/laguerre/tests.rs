use super::super::PlaneConfig;
use super::*;
use crate::geometry::GeometryFamily;
use crate::space::ItemKind;

const NEAR: f64 = 1e-9;

fn plane() -> Construction {
    Construction::new_plane(PlaneConfig::Laguerre(Laguerre::default()))
}

fn grown(c: &Construction, grow: f64) -> Construction {
    c.with_plane(PlaneConfig::Laguerre(Laguerre { grow }))
        .unwrap()
}

fn points<const N: usize>(c: &mut Construction, places: [(f64, f64); N]) -> [ObjectId; N] {
    places.map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap())
}

fn line(from: (f64, f64), to: (f64, f64)) -> Spear {
    let from = Vec2::new(from.0, from.1);
    Spear {
        from,
        way: Vec2::new(to.0, to.1) - from,
        turned: false,
        mark: 0.5,
    }
}

fn cycle(x: f64, y: f64, radius: f64) -> Cycle {
    Cycle {
        at: Vec2::new(x, y),
        radius,
    }
}

/// How far a circle and a line are from touching: the centre is as far to the left of the line as the radius says.
fn missed(c: Cycle, s: Spear) -> f64 {
    let (normal, height) = s.normal();
    (dot(normal, c.at) - height - c.radius).abs()
}

/// Two circles touch when they are as far apart as their radii differ.
fn apart(a: Cycle, b: Cycle) -> f64 {
    (a.at.distance(b.at) - (a.radius - b.radius).abs()).abs()
}

/// The first run of a curve as it is drawn.
fn run(c: &Construction, id: ObjectId) -> Vec<Vec2> {
    let curves = c.view_curves(c.view_map(), 50.0, 0.01);
    let found = curves.into_iter().find(|(of, _)| *of == id).unwrap().1;
    let places = found.as_chunks::<2>().0.iter();
    let places = places.map(|p| Vec2::new(p[0], p[1]));
    places.take_while(|p| p.is_finite()).collect()
}

/// The area a run goes round, above 0 when it does so anticlockwise.
fn area(run: &[Vec2]) -> f64 {
    run.windows(2).map(|p| cross(p[0], p[1])).sum::<f64>() / 2.0
}

#[test]
fn touching_does_not_change_when_all_radii_grow() {
    let (a, b) = (cycle(-2.0, 1.0, 1.5), cycle(3.0, -1.0, -0.5));
    // This one touches the first: 5 away, and 5 larger.
    let d = cycle(1.0, 5.0, 6.5);
    assert!(apart(a, d) < NEAR);
    let lines = [0, 1].map(|i| tangent(a, b, i).unwrap());
    for by in [-3.0, -1.5, -0.2, 0.0, 0.5, 3.0] {
        let [a, b, d] = [a, b, d].map(|c| c.grown(by));
        assert!(apart(a, d) < NEAR, "{by}");
        for s in lines.map(|s| s.grown(by)) {
            assert!(missed(a, s) < NEAR && missed(b, s) < NEAR, "{by} {s:?}");
        }
    }
}

#[test]
fn what_is_drawn_goes_on_touching() {
    let mut c = plane();
    let [a, b, p, q] = points(&mut c, [(-2.0, 0.5), (-1.0, 0.5), (3.0, -1.0), (3.0, 1.0)]);
    let (one, two) = (c.add_circle(a, b).unwrap(), c.add_circle(p, q).unwrap());
    c.turn_round(two).unwrap();
    let lines = [0.0, 1.0].map(|i| {
        let of = vec![one, two];
        c.add_built(Built::CommonTangent, of, vec![i]).unwrap()
    });
    // A line through two points is the line that touches two circles of radius 0.
    let through = c.add_line(a, p).unwrap();
    for grow in [0.0, 0.75, -1.0, 2.0] {
        let now = grown(&c, grow);
        assert_eq!(now.positions(), c.positions());
        let far = |line: ObjectId, at: Vec2| {
            let ends = run(&now, line);
            let way = unit(ends[1] - ends[0]).unwrap();
            cross(way, at - ends[0])
        };
        for (id, center, radius) in [(one, a, 1.0), (two, p, -2.0)] {
            let at = now.positions()[&center];
            let radius: f64 = radius + grow;
            for line in lines {
                assert!((far(line, at) - radius).abs() < 1e-6, "{grow} {line}");
            }
            if radius != 0.0 {
                let round = run(&now, id);
                assert!(round
                    .iter()
                    .all(|q| (q.distance(at) - radius.abs()).abs() < NEAR));
                assert_eq!(area(&round) > 0.0, radius > 0.0);
            }
            // The point has grown as well, and still touches the line that went through it.
            assert!((far(through, at) - grow).abs() < 1e-6);
            let curves = now.view_curves(now.view_map(), 50.0, 0.25);
            assert_eq!(curves.iter().any(|(id, _)| *id == center), grow != 0.0);
        }
    }
}

#[test]
fn three_lines_have_exactly_one_circle() {
    // The sides of a triangle with the sides 3, 4 and 5, gone round anticlockwise: its circle inside has the radius 1.
    let (a, b, d) = ((0.0, 0.0), (4.0, 0.0), (0.0, 3.0));
    let sides = [line(a, b), line(b, d), line(d, a)];
    let inside = touching(sides).unwrap();
    assert!(inside.at.distance(Vec2::new(1.0, 1.0)) < NEAR && (inside.radius - 1.0).abs() < NEAR);
    // The other way round it is the same circle, going the other way.
    let back = touching([line(b, a), line(d, b), line(a, d)]).unwrap();
    assert!(back.at.distance(inside.at) < NEAR && (back.radius + 1.0).abs() < NEAR);
    // With the longest side turned round it is the circle outside, whose radius is half of the way round the triangle.
    let outside = touching([line(a, b), line(d, b), line(d, a)]).unwrap();
    assert!(outside.at.distance(Vec2::new(6.0, 6.0)) < NEAR && (outside.radius - 6.0).abs() < NEAR);
    // Any three directions, opposite ones too: one circle, which touches all three. There is no other, since a second one
    // would make the same true of every circle on the line in space through both.
    let way = |i: usize| {
        let along = heading(TAU * i as f64 / 24.0);
        let from = Vec2::new((i * 7 % 5) as f64 - 2.0, (i * 11 % 7) as f64 - 3.0);
        line((from.x, from.y), (from.x + along.x, from.y + along.y))
    };
    for i in 0..24 {
        for j in 0..24 {
            for k in 0..24 {
                let lines = [way(i), way(j), way(k)];
                let found = touching(lines);
                let different = i != j && j != k && i != k;
                assert_eq!(found.is_some(), different, "{i} {j} {k}");
                if let Some(c) = found {
                    let size = 1.0 + c.at.length() + c.radius.abs();
                    assert!(lines.iter().all(|s| missed(c, *s) < NEAR * size));
                }
            }
        }
    }
}

#[test]
fn two_circles_have_at_most_two_lines_in_common() {
    let first = cycle(0.0, 0.0, 1.0);
    // Two that go the same way: the lines above and below, each in the direction of both.
    let [there, back] = [0, 1].map(|i| tangent(first, cycle(5.0, 0.0, 1.0), i).unwrap());
    assert!(there.from.distance(Vec2::new(0.0, -1.0)) < NEAR && there.along().x > 0.0);
    assert!(back.from.distance(Vec2::new(0.0, 1.0)) < NEAR && back.along().x < 0.0);
    for i in 0..24 {
        for far in [0.5, 1.0, 2.0, 5.0, 8.0] {
            for radius in [-4.0, -1.0, 0.0, 1.0, 2.0, 3.0, 6.0] {
                let at = heading(TAU * i as f64 / 24.0) * far;
                let other = cycle(at.x, at.y, radius);
                let lines: Vec<Spear> = (0..2).filter_map(|i| tangent(first, other, i)).collect();
                let differ = (radius - 1.0_f64).abs();
                // One circle inside the other has none with it, and where they touch the two are one.
                let count = match differ.total_cmp(&far) {
                    std::cmp::Ordering::Less => 2,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Greater => 0,
                };
                // A direction of 24 is not exact, and neither is then a touch.
                if count != 1 {
                    assert_eq!(lines.len(), count, "{i} {far} {radius}");
                }
                for s in &lines {
                    assert!(missed(first, *s) < 1e-6 && missed(other, *s) < 1e-6);
                }
                if let [a, b] = lines[..] {
                    assert!(count == 1 || a.along().distance(b.along()) > 1e-6);
                }
            }
        }
    }
    let touch = cycle(3.0, 0.0, 4.0);
    assert!(tangent(first, touch, 0).is_some() && tangent(first, touch, 1).is_none());
}

#[test]
fn a_direction_is_turned_round() {
    let mut c = plane();
    let [a, b, d] = points(&mut c, [(-1.0, 0.0), (1.0, 0.0), (0.0, 2.0)]);
    let (straight, round) = (c.add_line(a, b).unwrap(), c.add_circle(a, b).unwrap());
    let on = [straight, round].map(|id| c.add_point_on(id, Vec2::new(0.25, 1.0)).unwrap());
    let parallel = c.add_parallel(d, straight).unwrap();
    let (was, start) = (c.clone(), c.positions());
    let along = |c: &Construction, id| {
        let ends = run(c, id);
        ends[1] - ends[0]
    };
    assert!(along(&c, straight).x > 0.0 && area(&run(&c, round)) > 0.0);
    c.turn_round(straight).unwrap();
    c.turn_round(round).unwrap();
    assert!(along(&c, straight).x < 0.0 && area(&run(&c, round)) < 0.0);
    // What is parallel turns with it, and no point moves.
    assert!(along(&c, parallel).x < 0.0);
    for id in on {
        assert!(c.positions()[&id].distance(start[&id]) < 1e-12);
    }
    // The direction of a parallel is not its own.
    assert!(c.turn_round(parallel).is_err() && c.turn_round(a).is_err());
    c.turn_round(straight).unwrap();
    c.turn_round(round).unwrap();
    assert_eq!(c, was);
    // Nothing has a direction elsewhere.
    let mut flat = Construction::new();
    let [a, b] = points(&mut flat, [(0.0, 0.0), (1.0, 0.0)]);
    let line = flat.add_line(a, b).unwrap();
    assert!(flat.turn_round(line).is_err());
}

/// A triangle whose sides go round it, and the circle that touches them.
fn triangle() -> (Construction, [ObjectId; 3], ObjectId) {
    let mut c = plane();
    let [a, b, d] = points(&mut c, [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)]);
    let sides = [(a, b), (b, d), (d, a)].map(|(p, q)| c.add_line(p, q).unwrap());
    let round = c
        .add_built(Built::TouchingCircle, sides.to_vec(), Vec::new())
        .unwrap();
    (c, sides, round)
}

#[test]
fn a_figure_is_built_drawn_and_kept_in_a_file() {
    let (mut c, sides, round) = triangle();
    let center = c.add_center(round).unwrap();
    assert!(c.positions()[&center].distance(Vec2::new(1.0, 1.0)) < NEAR);
    let on = c.add_point_on(round, Vec2::new(5.0, 1.0)).unwrap();
    assert!(c.positions()[&on].distance(Vec2::new(2.0, 1.0)) < NEAR);
    assert!(c.add_intersection(sides[0], sides[1], 0).is_ok());
    assert!(c.add_intersection(sides[0], sides[1], 1).is_err());
    assert!(c
        .add_built(Built::CommonTangent, vec![on, center], vec![2.0])
        .is_err());
    assert!(c
        .add_built(
            Built::TouchingCircle,
            vec![round, sides[0], sides[1]],
            Vec::new()
        )
        .is_err());
    assert!(c.add_segment(on, center).is_err());
    // Of two lines in one direction there is no circle with any third.
    let parallel = c.add_parallel(center, sides[0]).unwrap();
    let three = vec![sides[0], parallel, sides[1]];
    assert!(c
        .add_built(Built::TouchingCircle, three, Vec::new())
        .is_err());
    let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back, c);
    assert_eq!(back.positions(), c.positions());
    // A circle has its line and two arrowheads, and a point is in an export what it has grown to.
    let paths = |c: &Construction| crate::export::build_scene(c).unwrap().paths;
    let drawn = paths(&c);
    assert_eq!(drawn.iter().filter(|p| p.runs.len() == 3).count(), 1);
    let more = paths(&grown(&c, 0.5));
    assert_eq!(more.len(), drawn.len() + c.positions().len());
    assert!(c
        .with_plane(PlaneConfig::Laguerre(Laguerre { grow: 3.5 }))
        .is_err());
}

#[test]
fn it_is_entered_from_the_flat_plane_and_left_again() {
    let mut flat = Construction::new();
    let [a, b, d] = points(&mut flat, [(-2.0, 1.0), (3.0, -1.0), (0.5, 2.0)]);
    let (line, circle) = (flat.add_line(a, b).unwrap(), flat.add_circle(a, d).unwrap());
    for near in [Vec2::new(4.0, 0.0), Vec2::new(-4.0, 4.0)] {
        flat.add_point_on(line, near).unwrap();
        flat.add_point_on(circle, near).unwrap();
    }
    flat.add_intersection(line, circle, 1).unwrap();
    let other = flat.add_circle(b, a).unwrap();
    flat.add_intersection(circle, other, 0).unwrap();
    let mut c = flat
        .switched(GeometryFamily::Laguerre, false)
        .unwrap()
        .unwrap();
    let was = flat.positions();
    for (id, at) in c.positions() {
        assert!(was[&id].distance(at) < 1e-12, "{id}");
    }
    c.turn_round(line).unwrap();
    c.turn_round(circle).unwrap();
    let left = c
        .switched(GeometryFamily::Euclidean, false)
        .unwrap()
        .unwrap();
    for id in [line, circle] {
        assert_eq!(left.get(id), flat.get(id));
    }
    for (id, at) in left.positions() {
        assert!(was[&id].distance(at) < 1e-12, "{id}");
    }
    // A line that touches two circles has no place there.
    c.add_built(Built::CommonTangent, vec![a, d], vec![0.0])
        .unwrap();
    let blocked = c.switched(GeometryFamily::Euclidean, false).unwrap();
    assert_eq!(blocked.unwrap_err().objects.len(), 1);
}

#[test]
fn in_space_a_circle_stands_as_high_as_its_radius_in_the_planes_of_its_lines() {
    let (c, sides, _) = triangle();
    for grow in [0.0, 1.5] {
        let c = grown(&c, grow);
        let items = c.plane_items(1.0);
        let top = items.iter().find_map(|item| match item.kind {
            ItemKind::Point { position } if item.id.is_none() => Some(position),
            _ => None,
        });
        let top = top.unwrap();
        assert!(top.sub(Vec3::new(1.0, 1.0, 1.0 + grow)).length() < NEAR);
        // After the rim of the ground, which is one run.
        let planes = items.iter().filter_map(|item| match &item.kind {
            ItemKind::Polyline { runs } if item.id.is_none() && runs.len() > 1 => Some(runs),
            _ => None,
        });
        let planes: Vec<_> = planes.collect();
        assert_eq!(planes.len(), sides.len());
        for rules in planes {
            let (first, second) = (&rules[0], &rules[1]);
            let normal = first[1].sub(first[0]).cross(second[0].sub(first[0]));
            let normal = normal.scale(1.0 / normal.length());
            assert!(normal.dot(top.sub(first[0])).abs() < 1e-6);
            // At 45° to the ground.
            assert!((normal.z.abs() - 0.5_f64.sqrt()).abs() < NEAR);
        }
        // A place under the pointer is where a point would stand.
        let (eye, at) = (Vec3::new(3.0, -6.0, 8.0), Vec3::new(1.0, 2.0, grow));
        let under = c.plane_under(eye, at.sub(eye)).unwrap();
        assert!(under.distance(Vec2::new(1.0, 2.0)) < NEAR);
        // It begins as the flat picture.
        let flat = c.plane_items(0.0);
        let on_ground = |p: &Vec3| p.z == 0.0;
        assert!(flat.iter().all(|item| match &item.kind {
            ItemKind::Point { position } | ItemKind::Label { position } => on_ground(position),
            ItemKind::Polyline { runs } => runs.iter().flatten().all(on_ground),
            ItemKind::Polygon { .. } | ItemKind::Cone { .. } => false,
        }));
    }
}
