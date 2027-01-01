//! Known of the regular hyperbolic octagon with the angles π/4 (the surface of Bolza): its area is 4π by Gauss and Bonnet,
//! its corners are `arcosh(3 + 2√2)` from the middle, and its shortest closed way is `2·arcosh(1 + √2)` long.

use super::*;
use crate::geometry::GeometryFamily;
use crate::kappa::Kappa;
use octagon::Motion;
use std::f64::consts::PI;

const FLATS: [f64; 4] = [0.0, 0.3, 0.8, 1.0];
/// Places in the document that are inside whatever `flat` is.
const PLACES: [(f64, f64); 9] = [
    (0.0, 0.0),
    (3.6, 0.4),
    (-3.5, 1.1),
    (1.0, 3.7),
    (-2.2, -2.4),
    (2.5, -2.3),
    (0.3, -3.6),
    (4.2, 1.7),
    (-1.3, 0.9),
];

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-7
}

fn places() -> Vec<Vec2> {
    let all = PLACES.iter();
    all.map(|(x, y)| Vec2::new(*x, *y) * (1.0 / SCALE))
        .collect()
}

fn surface(flat: f64) -> Construction {
    Construction::new_plane(PlaneConfig::DoubleTorus(DoubleTorus { flat }))
}

fn point(c: &mut Construction, x: f64, y: f64) -> ObjectId {
    c.add_point(Vec2::new(x, y)).unwrap()
}

fn measured(c: &mut Construction, quantity: Quantity, of: &[ObjectId]) -> Option<f64> {
    let id = c.add_measure(quantity, of.to_vec()).unwrap();
    let all = c.measurements(50.0);
    all.into_iter().find(|m| m.id == id).unwrap().value
}

fn distance(octagon: &Octagon, a: Vec2, b: Vec2) -> f64 {
    octagon.path(a, b).map_or(0.0, |path| path.unit)
}

#[test]
fn the_area_is_always_four_pi() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        let area: f64 = (0..8)
            .map(|k| {
                o.plane
                    .triangle(Vec2::ZERO, o.corners[k], o.corners[(k + 1) % 8])
            })
            .sum();
        assert!(close(area, 4.0 * PI), "{flat}: {area}");
        // The angles of the octagon make up the whole way round its corner.
        for k in 0..8 {
            let to = |j: usize| angle(o.plane.to(o.corners[k], o.corners[j % 8]));
            let opened = (to(k + 7) - to(k + 1)).rem_euclid(TAU);
            assert!(close(opened * 8.0, o.total), "{flat}: {opened}");
        }
    }
    assert!(close(Octagon::new(0.0).total, 2.0 * PI));
    assert!(close(Octagon::new(1.0).total, 6.0 * PI));
    let o = Octagon::new(0.0);
    let out = (3.0 + 2.0 * 2.0_f64.sqrt()).acosh();
    assert!(close(o.plane.distance(Vec2::ZERO, o.corners[3]), out));
}

#[test]
fn every_side_is_glued_exactly_onto_the_one_opposite() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        for k in 0..8 {
            let (from, to) = (o.corners[(k + 7) % 8], o.corners[k]);
            let (way, length) = o.plane.way(from, to).unwrap();
            for i in 0..=10 {
                let p = o.plane.along(from, way, length * i as f64 / 10.0);
                assert!(o.depth(k, p).abs() < 1e-12);
                let q = o.sides[k].at(p);
                assert!(o.depth(opposite(k), q).abs() < 1e-12);
                // The place opposite is the mirror image in the line between the two sides.
                let across = heading(k as f64 * FRAC_PI_4);
                let mirrored = p - across * (2.0 * (p.x * across.x + p.y * across.y));
                assert!(q.distance(mirrored) < 1e-12, "{flat} {k} {i}");
                assert!(o.sides[opposite(k)].at(q).distance(p) < 1e-12);
            }
        }
    }
    // Once round the corner leads back where nothing is gathered there.
    let o = Octagon::new(0.0);
    let round = o.round_about(o.corners[0]);
    let last = round[7]
        .0
        .after(o.sides[(round_out(&o, round[7].1) + 4) % 8]);
    assert!(last.is(Motion::stay(o.plane)));
}

/// The side that is crossed anticlockwise from a corner: the one of the same number.
fn round_out(o: &Octagon, corner: Vec2) -> usize {
    (0..8)
        .find(|k| o.corners[*k].distance(corner) < 1e-9)
        .unwrap()
}

#[test]
fn the_shortest_closed_way_goes_from_a_side_to_the_one_opposite() {
    let least = 2.0 * (1.0 + 2.0_f64.sqrt()).acosh();
    let o = Octagon::new(0.0);
    let axis = o.line(Vec2::ZERO, Vec2::new(1.0, 0.0)).unwrap();
    assert!(axis.closed);
    let (lo, hi) = axis.range();
    assert!(close(hi - lo, least), "{}", hi - lo);
    // No way that leads back through up to three sides takes a place back to itself sooner.
    let stay = Motion::stay(o.plane);
    let (mut last, mut words) = (vec![stay], Vec::new());
    for _ in 0..3 {
        let longer = last
            .iter()
            .flat_map(|word| o.sides.map(|side| word.after(side)));
        last = longer.collect();
        words.extend(last.iter().copied());
    }
    for word in words.iter().filter(|word| !word.is(stay)) {
        for p in places() {
            assert!(o.plane.distance(p, word.at(p)) > least - 1e-9);
        }
    }
    // Flat, half of it is the height `r` of a triangle of the octagon: 8·r²·tan(π/8) = 4π.
    let flat = Octagon::new(1.0);
    let axis = flat.line(Vec2::ZERO, Vec2::new(0.0, 1.0)).unwrap();
    let height = (PI / 2.0 / (PI / 8.0).tan()).sqrt();
    assert!(axis.closed && close(axis.range().1, 2.0 * height));
}

#[test]
fn a_distance_does_not_depend_on_the_copy_of_a_point() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        let places = places();
        for (i, a) in places.iter().enumerate() {
            for b in &places[i + 1..] {
                let d = distance(&o, *a, *b);
                assert!(close(d, distance(&o, *b, *a)));
                assert!(d <= o.plane.distance(*a, *b) + 1e-12);
                for c in &places {
                    let round = distance(&o, *a, *c) + distance(&o, *c, *b);
                    assert!(d <= round + 1e-9, "{flat} {a:?} {b:?} {c:?}");
                }
            }
            for k in 0..8 {
                let (from, to) = (o.corners[(k + 7) % 8], o.corners[k]);
                let (way, length) = o.plane.way(from, to).unwrap();
                let side = o.plane.along(from, way, 0.3 * length);
                let other = o.sides[k].at(side);
                assert!(distance(&o, side, other) == 0.0 && o.same(side, other));
                assert!(close(distance(&o, *a, side), distance(&o, *a, other)));
                assert!(close(distance(&o, *a, from), distance(&o, *a, to)));
            }
            // Where the corner is smooth, a place outside is the copy of one place inside.
            if flat == 0.0 {
                let over = o.sides[3].at(o.sides[1].at(*a));
                assert!(distance(&o, o.home(over).unwrap(), *a) < 1e-7);
            }
        }
    }
}

#[test]
fn a_way_past_the_corner_goes_through_it_when_the_corner_is_sharp() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        // Half a unit from the corner, in the middle of the octagon's corner `k`.
        let near = |k: usize| {
            let (way, _) = o.plane.way(o.corners[k], Vec2::ZERO).unwrap();
            o.plane.along(o.corners[k], way, 0.5)
        };
        // Round the corner come the corners 0, 3, 6, 1, 4 of the octagon: the last is half way round.
        let path = o.path(near(0), near(4)).unwrap();
        assert!(close(path.unit, 1.0), "{flat}: {}", path.unit);
        assert_eq!(path.bent, flat > 0.0);
    }
    let o = Octagon::new(1.0);
    let near = |k: usize| o.corners[k] * (1.0 - 0.5 / o.corners[k].length());
    // Next to each other they see each other under 3π/4, so they are 2·½·sin(3π/8) apart.
    let path = o.path(near(0), near(3)).unwrap();
    assert!(close(path.unit, (3.0 * PI / 8.0).sin()) && !path.bent);
}

#[test]
fn circles_go_on_round_the_corner() {
    let o = Octagon::new(0.0);
    for radius in [0.4_f64, 1.5, 3.0] {
        for center in places() {
            let round = o.circle(center, radius).unwrap();
            let total: f64 = round.arcs.iter().map(|a| a.sweep).sum();
            assert!((total - TAU).abs() < 1e-5, "{radius} {center:?} {total}");
            assert!((round.length(o.plane) - TAU * radius.sinh()).abs() < 1e-4);
            assert!((round.area(o.plane) - TAU * (radius.cosh() - 1.0)).abs() < 1e-4);
        }
    }
    let o = Octagon::new(1.0);
    // About the corner there is three times as much of everything.
    let round = o.circle(o.corners[2], 0.5).unwrap();
    assert!(close(round.length(o.plane), 3.0 * PI));
    assert!(close(round.area(o.plane), 0.75 * PI));
    // With the corner ½ inside, the 4π that are behind it are ½ away from there.
    let near = o.corners[0] * (1.0 - 0.5 / o.corners[0].length());
    let round = o.circle(near, 1.0).unwrap();
    assert!(
        close(round.length(o.plane), 4.0 * PI),
        "{}",
        round.length(o.plane)
    );
    assert!(close(round.area(o.plane), 1.5 * PI));
    assert!(close(round.total, 6.0 * PI));
    // Its arcs follow each other without a gap.
    for flat in FLATS {
        let o = Octagon::new(flat);
        for center in places() {
            let round = o.circle(center, 2.0).unwrap();
            let next = round.arcs.iter().cycle().skip(1);
            for (arc, next) in round.arcs.iter().zip(next) {
                let (end, start) = (arc.at(o.plane, arc.sweep), next.at(o.plane, 0.0));
                let star = o.star(end);
                let gap = star.fans.iter().map(|f| f.at.distance(start));
                assert!(
                    gap.fold(f64::INFINITY, f64::min) < 1e-5,
                    "{flat} {center:?}"
                );
            }
        }
    }
}

#[test]
fn a_triangle_over_a_side_has_the_area_its_angles_say() {
    let mut c = surface(0.0);
    let ids = [
        point(&mut c, 3.5, 0.3),
        point(&mut c, -3.4, 0.5),
        point(&mut c, 3.2, 1.4),
    ];
    let triangle = c.add_polygon(&ids).unwrap();
    for i in 0..3 {
        let (a, b) = (ids[(i + 1) % 3], ids[(i + 2) % 3]);
        c.add_angle(a, ids[i], b).unwrap();
    }
    let area = c.add_measure(Quantity::Area, vec![triangle]).unwrap();
    for flat in FLATS {
        let c = c
            .with_plane(PlaneConfig::DoubleTorus(DoubleTorus { flat }))
            .unwrap();
        let plane = DoubleTorus { flat };
        let inner = |size: f64| size.min(TAU - size);
        let sum: f64 = plane.angles(&c).iter().map(|a| inner(a.4)).sum();
        let all = c.measurements(50.0);
        let value = all.iter().find(|m| m.id == area).unwrap().value.unwrap();
        // The missing angle is the curvature times the area.
        assert!(
            close(PI - sum, (1.0 - flat) * value),
            "{flat}: {sum} {value}"
        );
        assert!(value > 0.01);
        let drawn: HashMap<_, _> = c
            .view_curves(c.view_map(), 50.0, 0.25)
            .into_iter()
            .collect();
        let rings = drawn[&triangle]
            .chunks(2)
            .filter(|p| p[0].is_nan() && p[1] == RING);
        assert_eq!(rings.count(), 1);
    }
}

#[test]
fn a_triangle_round_a_hole_has_no_inside() {
    let mut c = surface(0.0);
    let ids = [
        point(&mut c, -2.5, 0.0),
        point(&mut c, 0.0, 0.0),
        point(&mut c, 2.5, 0.0),
    ];
    let triangle = c.add_polygon(&ids).unwrap();
    assert_eq!(measured(&mut c, Quantity::Area, &[triangle]), None);
    let round = measured(&mut c, Quantity::Perimeter, &[triangle]).unwrap();
    assert!(close(round, 2.0 * (1.0 + 2.0_f64.sqrt()).acosh()));
}

#[test]
fn a_perpendicular_stands_on_the_nearest_place() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        let axis = o.line(Vec2::ZERO, Vec2::new(1.0, 0.0)).unwrap();
        for p in places().into_iter().skip(1) {
            let upright = o.perpendicular(p, &axis).unwrap();
            let foot = o.meetings(Curve::Straight(&upright), Curve::Straight(&axis))[0];
            let away = distance(&o, p, foot);
            let (lo, hi) = axis.range();
            let along = (0..400).map(|i| lo + (hi - lo) * f64::from(i) / 400.0);
            let least = along
                .map(|s| distance(&o, p, axis.at(o.plane, s).0))
                .fold(f64::INFINITY, f64::min);
            assert!(away <= least + 1e-9, "{flat} {p:?}: {away} {least}");
            assert!(least - away < 1e-3);
        }
    }
}

#[test]
fn curves_meet_where_both_of_them_are() {
    for flat in FLATS {
        let o = Octagon::new(flat);
        let [across, up] =
            [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)].map(|way| o.line(Vec2::ZERO, way).unwrap());
        let met = o.meetings(Curve::Straight(&across), Curve::Straight(&up));
        assert!(met.len() == 1 && met[0].length() < 1e-9, "{met:?}");
        // The axis leaves a circle about the middle twice.
        let round = o.circle(Vec2::ZERO, 0.8).unwrap();
        let met = o.meetings(Curve::Straight(&across), Curve::Round(&round));
        assert_eq!(met.len(), 2);
        assert!(met.iter().all(|p| close(distance(&o, *p, Vec2::ZERO), 0.8)));
        let other = o.circle(places()[8], 0.8).unwrap();
        let met = o.meetings(Curve::Round(&round), Curve::Round(&other));
        assert_eq!(met.len(), 2);
        for p in met {
            assert!(close(distance(&o, p, Vec2::ZERO), 0.8));
            assert!(close(distance(&o, p, places()[8]), 0.8));
        }
    }
    // With curvature -1, lines are those of the disk: a unit from the middle is at 2·tanh(½) in the chart.
    let one = Kappa(-1.0).along(Vec2::ZERO, Vec2::new(1.0, 0.0), 1.0);
    assert!(close(one.x, 2.0 * 0.5_f64.tanh()));
}

#[test]
fn a_figure_is_built_drawn_and_kept_in_a_file() {
    for flat in FLATS {
        let mut c = surface(flat);
        let ids: Vec<ObjectId> = PLACES.iter().map(|p| point(&mut c, p.0, p.1)).collect();
        let segment = c.add_segment(ids[1], ids[2]).unwrap();
        let line = c.add_line(ids[3], ids[4]).unwrap();
        let ray = c.add_ray(ids[0], ids[5]).unwrap();
        let circle = c.add_circle(ids[0], ids[8]).unwrap();
        c.add_midpoint(ids[1], ids[2]).unwrap();
        c.add_center(circle).unwrap();
        c.add_perpendicular(ids[6], line).unwrap();
        c.add_intersection(line, circle, 0).unwrap();
        c.add_angle(ids[1], ids[0], ids[3]).unwrap();
        let polygon = c.add_polygon(&[ids[0], ids[5], ids[1]]).unwrap();
        for near in [Vec2::new(3.0, 1.0), Vec2::new(-9.0, 2.0)] {
            for curve in [segment, line, ray, circle] {
                let on = c.add_point_on(curve, near).unwrap();
                let at = c.positions()[&on];
                let t = DoubleTorus { flat }.project(&c, curve, at).unwrap();
                let (lo, hi) = DoubleTorus { flat }.range(&c, curve).unwrap();
                assert!(t >= lo - 1e-9 && t <= hi + 1e-9);
            }
        }
        measured(&mut c, Quantity::Distance, &[ids[1], ids[2]]).unwrap();
        measured(&mut c, Quantity::Length, &[circle]).unwrap();
        measured(&mut c, Quantity::Radius, &[circle]).unwrap();
        measured(&mut c, Quantity::Area, &[polygon]).unwrap();
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        assert_eq!(back.positions(), c.positions());
        let drawn = c.view_curves(c.view_map(), 50.0, 0.25);
        assert_eq!(drawn.len(), 6);
        for (id, run) in drawn {
            let inside = |p: &[f64]| {
                let p = Vec2::new(p[0], p[1]) * (1.0 / SCALE);
                p.x.is_nan()
                    || Octagon::new(flat)
                        .home(p)
                        .is_some_and(|h| h.distance(p) < 1e-6)
            };
            assert!(run.chunks(2).all(inside), "{flat} {id}");
        }
        crate::export::to_svg(&c, &Default::default()).unwrap();
    }
}

#[test]
fn the_sides_stay_glued_while_the_curvature_gathers() {
    let (was, now) = (Octagon::new(0.0), Octagon::new(0.6));
    let p = was.plane.along(
        was.corners[0],
        was.plane.way(was.corners[0], was.corners[1]).unwrap().0,
        0.7,
    );
    let q = was.sides[1].at(p);
    let mut c = surface(0.0);
    for at in [p, q] {
        point(&mut c, at.x * SCALE, at.y * SCALE);
    }
    let c = c
        .with_plane(PlaneConfig::DoubleTorus(DoubleTorus { flat: 0.6 }))
        .unwrap();
    let at: Vec<Vec2> = c.positions().values().map(|p| *p * (1.0 / SCALE)).collect();
    assert!(now.same(at[0], at[1]));
    let refused = PlaneConfig::DoubleTorus(DoubleTorus { flat: 1.5 });
    assert!(c.with_plane(refused).is_err());
}

#[test]
fn it_is_entered_from_the_flat_plane_and_left_again() {
    let mut c = Construction::new();
    let (a, b) = (point(&mut c, -2.0, 1.0), point(&mut c, 3.0, -1.0));
    c.add_line(a, b).unwrap();
    let outside = point(&mut c, 9.0, 0.0);
    let blocked = c.switched(GeometryFamily::DoubleTorus, false).unwrap();
    assert_eq!(blocked.unwrap_err().objects, vec![outside]);
    let glued = c
        .switched(GeometryFamily::DoubleTorus, true)
        .unwrap()
        .unwrap();
    assert_eq!(glued.objects().len(), 3);
    let flat = glued.switched(GeometryFamily::Euclidean, false).unwrap();
    assert_eq!(flat.unwrap().objects().len(), 3);
    // A file with a point outside the octagon is refused.
    let mut wrong = glued.clone();
    wrong.objects[0].kind = ObjectKind::Point {
        position: Vec2::new(30.0, 0.0),
    };
    assert!(Construction::from_json(&wrong.to_json().unwrap_or_default()).is_err());
    assert_eq!(glued.ask_plane("copies", &[1.0, 1.0]).len(), 2);
    assert!(glued
        .ask_plane("preview", &[0.0, 3.5, 0.0, -3.5, 0.0])
        .iter()
        .any(|v| v.is_nan()));
    // Eight ways through the middle; the rings are broken by the sides once they are as far out as these. Every other ring
    // stays when the steps between them double.
    let grid = glued.ask_plane("grid", &[-9.0, -9.0, 9.0, 9.0, 1.0]);
    let begun = |fades: f64| {
        grid.chunks(2)
            .filter(|p| p[0].is_nan() && p[1] == fades)
            .count()
    };
    assert_eq!(begun(0.0), 8 + 3 * 8);
    assert_eq!(begun(1.0), 4 * 8);
    let sides = glued.ask_plane("sides", &[]);
    assert_eq!(sides.chunks(2).filter(|p| p[0].is_nan()).count(), 7);
}

#[test]
fn the_octagon_closes_into_a_surface_with_two_holes() {
    for flat in FLATS {
        let (o, surface) = (Octagon::new(flat), Surface::new(flat));
        let place = |p: Vec2| surface.place(p, 1.0);
        for k in 0..8 {
            let (from, to) = (o.corners[(k + 7) % 8], o.corners[k]);
            let (way, length) = o.plane.way(from, to).unwrap();
            for share in [0.02, 0.3, 0.45, 0.499, 0.6, 0.97] {
                let p = o.plane.along(from, way, length * share);
                let away = place(p).sub(place(o.sides[k].at(p))).length();
                assert!(away < 1e-9, "{flat} {k} {share}: {away}");
            }
        }
        // Six points stay where they are in the half turn about the long axis, and only they.
        let on_axis = |p: Vec2| {
            let at = place(p);
            at.x.hypot(at.y)
        };
        let mut heights = vec![place(Vec2::ZERO).z, place(o.corners[5]).z];
        assert!(on_axis(Vec2::ZERO) < 1e-6 && on_axis(o.corners[5]) < 1e-3);
        for k in 0..4 {
            let middle = heading(k as f64 * FRAC_PI_4) * o.edge(0.0);
            assert!(on_axis(middle) < 1e-3, "{flat} {k}");
            heights.push(place(middle).z);
        }
        heights.sort_by(f64::total_cmp);
        assert!(heights.windows(2).all(|h| h[1] - h[0] > 0.3), "{heights:?}");
        for p in places().into_iter().skip(1) {
            let (at, turned) = (place(p), place(p * -1.0));
            assert!(at.x + turned.x < 1e-9 && at.y + turned.y < 1e-9);
            assert!((at.z - turned.z).abs() < 1e-9 && on_axis(p) > 1e-2);
            // It has no tears: a small step is a small step. The steepest place stretches about twentyfold.
            for way in 0..6 {
                let step = heading(f64::from(way)) * 1e-4;
                assert!(place(p + step).sub(at).length() < 30.0 * 1e-4);
            }
            // It rises evenly from the flat octagon.
            assert_eq!(surface.place(p, 0.0), Vec3::new(p.x, p.y, 0.0));
            let (low, high) = (surface.place(p, 0.5), surface.place(p, 0.5 + 1e-6));
            assert!(high.sub(low).length() < 1e-5);
        }
    }
}

#[test]
fn points_all_round_a_circle_are_held_where_they_are_put() {
    for flat in FLATS {
        let mut c = surface(flat);
        let middle = Vec2::new(0.3, 0.2);
        let (center, rim) = (
            point(&mut c, middle.x, middle.y),
            point(&mut c, middle.x + 2.3, middle.y),
        );
        let circle = c.add_circle(center, rim).unwrap();
        for i in 1..24 {
            let way = heading(f64::from(i) * TAU / 24.0);
            let on = c.add_point_on(circle, middle + way * 2.3).unwrap();
            let at = c.positions()[&on];
            assert!(at.distance(middle + way * 2.3) < 0.4, "{flat} {i} {at:?}");
            assert!(c.add_segment(rim, on).is_ok(), "{flat} {i}");
        }
    }
}

#[test]
fn the_figure_is_seen_and_touched_in_space() {
    let mut c = surface(0.0);
    let ids: Vec<ObjectId> = PLACES[..4]
        .iter()
        .map(|p| point(&mut c, p.0, p.1))
        .collect();
    let segment = c.add_segment(ids[1], ids[2]).unwrap();
    c.add_polygon(&[ids[0], ids[1], ids[3]]).unwrap();
    c.add_angle(ids[1], ids[0], ids[3]).unwrap();
    measured(&mut c, Quantity::Length, &[segment]);
    for rise in [0.0, 0.4, 1.0] {
        let items = c.plane_items(rise);
        assert!(items.iter().all(|item| item.validate().is_ok()));
        assert!(items.iter().any(|item| item.id == Some(segment.0)));
    }
    // A name that is hidden is not written here either; the point stays.
    let style = crate::Style {
        name_hidden: true,
        ..Default::default()
    };
    c.set_style(ids[0], Some(style)).unwrap();
    let items = c.plane_items(1.0);
    let name = |id: ObjectId| &items.iter().find(|i| i.id == Some(id.0)).unwrap().label;
    assert!(name(ids[0]).is_none() && name(ids[1]).is_some());
    // The middle of the octagon is the top: a ray straight down meets a place beside it first.
    let down = Vec3::new(0.0, 0.0, -1.0);
    let found = c.plane_under(Vec3::new(0.02, 0.01, 9.0), down).unwrap();
    assert!(found.length() < 0.5, "{found:?}");
    let missed = c.plane_under(Vec3::new(5.0, 0.0, 9.0), down);
    assert!(missed.is_none());
}
