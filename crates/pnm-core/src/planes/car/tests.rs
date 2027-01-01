use super::ways::{bend, straight, to_left, to_right, Piece, Pose, Way};
use super::*;
use crate::planes::PlaneConfig;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Numbers between 0 and 1 that are the same in every run.
struct Dice(u64);

impl Dice {
    fn throw(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.throw()
    }

    fn pose(&mut self, far: f64) -> Pose {
        let at = Vec2::new(self.between(-far, far), self.between(-far, far));
        let heading = self.between(-PI, PI);
        Pose { at, heading }
    }
}

fn shortest(to: Pose, reverse: bool) -> Way {
    Way::between(Pose::START, to, 1.0, reverse).unwrap()
}

/// Every way arrives where it should, for a turning circle of any size and however far the cars are from each other.
#[test]
fn a_way_leads_from_one_car_to_the_other() {
    let mut dice = Dice(7);
    for circle in [0.01, 0.4, 1.0, 3.0] {
        for reverse in [false, true] {
            for far in [0.1, 2.0, 10.0, 1.0e4] {
                for _ in 0..60 {
                    let (from, to) = (dice.pose(far), dice.pose(far));
                    let way = Way::between(from, to, circle, reverse).unwrap();
                    let end = way.at(1.0);
                    assert!(end.at.distance(to.at) < 1e-7 * (1.0 + far));
                    assert!(bend(end.heading - to.heading).abs() < 1e-7);
                    assert!(way.length() >= from.at.distance(to.at) * (1.0 - 1e-9));
                    let back = way.pieces.iter().any(|p| p.length < 0.0);
                    assert!(reverse || !back);
                }
            }
        }
    }
}

#[test]
fn reverse_is_never_longer() {
    let mut dice = Dice(11);
    let mut shorter = 0;
    for _ in 0..1500 {
        let to = dice.pose(5.0);
        let (one, both) = (shortest(to, false).length(), shortest(to, true).length());
        assert!(both <= one * (1.0 + 1e-12), "{to:?}: {both} > {one}");
        shorter += usize::from(both < one - 1e-6);
    }
    assert!(shorter > 750);
}

/// With reverse it is as far back as it was there.
#[test]
fn with_reverse_there_is_as_far_as_back() {
    let mut dice = Dice(13);
    for _ in 0..1000 {
        let (a, b) = (dice.pose(4.0), dice.pose(4.0));
        let length = |from, to| Way::between(from, to, 1.0, true).unwrap().length();
        assert!((length(a, b) - length(b, a)).abs() < 1e-7);
    }
    let (a, b) = (
        Pose::START,
        Pose {
            at: Vec2::new(4.0, 0.0),
            heading: 0.0,
        },
    );
    assert!((Way::between(a, b, 1.0, false).unwrap().length() - 4.0).abs() < 1e-9);
    assert!(Way::between(b, a, 1.0, false).unwrap().length() > 9.0);
}

/// Lengths that are known: straight on, to the side, and turning round on the spot.
#[test]
fn some_ways_are_known() {
    let to = |x: f64, y: f64, heading: f64| Pose {
        at: Vec2::new(x, y),
        heading,
    };
    let close = |way: Way, length: f64| {
        let is = way.length();
        assert!((is - length).abs() < 1e-7, "{is} is not {length}");
    };
    close(shortest(to(3.0, 0.0, 0.0), false), 3.0);
    close(shortest(to(-3.0, 0.0, 0.0), true), 3.0);
    close(shortest(to(0.0, 2.0, PI), false), PI);
    // Round on the spot: with reverse three arcs of 60 degrees.
    close(shortest(to(0.0, 0.0, PI), true), PI);
    close(shortest(to(0.0, 0.0, PI), false), 7.0 * PI / 3.0);
    close(shortest(to(0.0, 0.0, 0.0), false), 0.0);
    // Two arcs with nothing between them, where the circles just touch.
    let end = Pose::START.driven(to_left(1.3)).driven(to_right(1.1));
    close(shortest(end, false), 2.4);
}

/// Ways that are thrown at random and always arrive: three stretches, and then the shortest from there.
#[test]
fn no_other_way_is_shorter() {
    let mut dice = Dice(17);
    for _ in 0..600 {
        let to = dice.pose(3.0);
        for reverse in [false, true] {
            let best = shortest(to, reverse).length();
            let (mut pose, mut gone) = (Pose::START, 0.0);
            for _ in 0..3 {
                let steer = [-1.0, 0.0, 1.0][(dice.throw() * 3.0) as usize];
                let low = if reverse { -2.0 } else { 0.0 };
                let length = dice.between(low, 2.0);
                pose = pose.driven(Piece { steer, length });
                gone += f64::abs(length);
                let rest = Way::between(pose, to, 1.0, reverse).unwrap().length();
                assert!(
                    best <= gone + rest + 1e-7,
                    "{to:?} {reverse}: {best} > {}",
                    gone + rest
                );
            }
        }
    }
}

/// A search that knows no formula: from the start over a lattice of places and headings, step by step, always on from the one that
/// is nearest. What it finds is never shorter but for the size of its cells, and nearly as short.
#[test]
fn a_search_over_all_ways_finds_the_same() {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    const STEP: f64 = PI / 24.0;
    const CELL: f64 = 0.06;
    const MOST: f64 = 3.2;
    for reverse in [false, true] {
        type Key = (i32, i32, i32);
        let key = |p: Pose| -> Key {
            let turn = (bend(p.heading) / STEP).round() as i32;
            (
                (p.at.x / CELL).round() as i32,
                (p.at.y / CELL).round() as i32,
                turn.rem_euclid(48),
            )
        };
        let mut found: HashMap<Key, (u32, Pose)> = HashMap::new();
        let mut next = BinaryHeap::from([(Reverse(0u32), key(Pose::START))]);
        found.insert(key(Pose::START), (0, Pose::START));
        while let Some((Reverse(steps), at)) = next.pop() {
            let (known, pose) = found[&at];
            if known < steps || f64::from(steps + 1) * STEP > MOST {
                continue;
            }
            let ways: &[f64] = if reverse { &[1.0, -1.0] } else { &[1.0] };
            for way in ways {
                for steer in [-1.0, 0.0, 1.0] {
                    let to = pose.driven(Piece {
                        steer,
                        length: way * STEP,
                    });
                    let key = key(to);
                    if found.get(&key).is_none_or(|(known, _)| *known > steps + 1) {
                        found.insert(key, (steps + 1, to));
                        next.push((Reverse(steps + 1), key));
                    }
                }
            }
        }
        assert!(found.len() > 3000);
        let (mut sum, mut count) = (0.0, 0);
        for (steps, pose) in found.values() {
            let (long, best) = (f64::from(*steps) * STEP, shortest(*pose, reverse).length());
            assert!(best <= long + 1e-7, "{pose:?} {reverse}: {best} > {long}");
            sum += long - best;
            count += 1;
        }
        // It goes in steps and through the middles of cells, and is hardly longer for it.
        assert!(sum / f64::from(count) < 0.25, "{}", sum / f64::from(count));
    }
}

#[test]
fn without_a_turning_circle_it_is_euclid() {
    let mut dice = Dice(19);
    for _ in 0..200 {
        let (from, to) = (dice.pose(5.0), dice.pose(5.0));
        for reverse in [false, true] {
            let length = |circle| Way::between(from, to, circle, reverse).unwrap().length();
            let d = from.at.distance(to.at);
            assert_eq!(length(0.0), d);
            // And it comes there evenly.
            assert!((length(1e-6) - d).abs() < 2e-5);
        }
    }
    let ring = &Car {
        circle: 0.0,
        reverse: false,
    }
    .region(Pose::START, 2.0)
    .0[0];
    assert!(ring.iter().all(|p| (p.length() - 2.0).abs() < 1e-12));
}

/// The shortest way to a place when the car may stand there as it likes, by trying all headings.
fn least_by_trying(to: Vec2, reverse: bool) -> f64 {
    let length = |heading: f64| shortest(Pose { at: to, heading }, reverse).length();
    let n = 180;
    let all = (0..n).map(|i| f64::from(i) * TAU / f64::from(n));
    let best = all
        .map(|a| (length(a), a))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    let (mut least, mut at, mut step) = (best.0, best.1, TAU / f64::from(n) / 2.0);
    while step > 1e-9 {
        for to in [at - step, at + step] {
            if length(to) < least {
                (least, at) = (length(to), to);
            }
        }
        step *= 0.7;
    }
    least
}

#[test]
fn the_shortest_drive_to_a_place_is_known() {
    let mut dice = Dice(23);
    for reverse in [false, true] {
        for _ in 0..40 {
            let to = dice.pose(3.0).at;
            let (is, tried) = (reach::least(to, reverse), least_by_trying(to, reverse));
            // What is drawn of the border are chords, so with reverse it is a little inside.
            let slack = if reverse { 4e-3 } else { 1e-6 };
            assert!(
                (is - tried).abs() < slack,
                "{to:?} {reverse}: {is} is not {tried}"
            );
        }
    }
}

/// To the side a short drive with reverse gets a quarter of the square of its length.
#[test]
fn to_the_side_it_is_slow() {
    for length in [0.1, 0.2] {
        let least = reach::least(Vec2::new(0.0, length * length / 4.0), true);
        assert!(
            (least - length).abs() < 0.01 * length,
            "{least} is not {length}"
        );
    }
}

/// What is inside of an odd number of rings can be reached, and nothing else.
#[test]
fn the_rings_hold_what_is_in_reach() {
    let mut dice = Dice(29);
    for reverse in [false, true] {
        for length in [0.3, 1.0, 2.5, 3.5, 4.4, 5.0, 5.8, 6.2, 6.4, 7.0, 9.0] {
            let rings = reach::rings(length, reverse);
            let sizes: Vec<usize> = rings.iter().map(Vec::len).collect();
            assert!(
                (1..4).contains(&sizes.len()) && sizes.iter().all(|n| *n > 8),
                "{length}: {sizes:?}"
            );
            for ring in &rings {
                assert!(ring[0].distance(ring[ring.len() - 1]) < 1e-9);
                let longest = ring
                    .windows(2)
                    .map(|p| p[0].distance(p[1]))
                    .fold(0.0, f64::max);
                assert!(
                    longest < 0.08 * length + 0.1,
                    "{length} {reverse}: {longest}"
                );
            }
            let inside = |p: Vec2| {
                let crossed = |s: &&[Vec2]| {
                    (s[0].y > p.y) != (s[1].y > p.y)
                        && p.x < s[0].x + (s[1].x - s[0].x) * (p.y - s[0].y) / (s[1].y - s[0].y)
                };
                rings
                    .iter()
                    .flat_map(|ring| ring.windows(2))
                    .filter(crossed)
                    .count()
                    % 2
                    == 1
            };
            for _ in 0..50 {
                let far = length.min(3.0) * 1.1;
                let to = dice.pose(far).at;
                let least = reach::least(to, reverse);
                if (least - length).abs() > 0.02 {
                    assert_eq!(
                        inside(to),
                        least < length,
                        "{to:?} {length} {reverse} {least}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_place_on_a_way_is_found_again() {
    let mut dice = Dice(31);
    for _ in 0..500 {
        let way = shortest(dice.pose(4.0), true);
        let at = dice.throw();
        let (place, near) = (way.at(at).at, way.at(way.nearest(way.at(at).at)).at);
        assert!(place.distance(near) < 1e-7);
        let drawn = way.drawn(0.002);
        assert!(drawn.last().unwrap().at.distance(way.at(1.0).at) < 1e-9);
    }
    let round = [to_left(FRAC_PI_2), straight(1.0), to_right(FRAC_PI_2)];
    let end = round.iter().fold(Pose::START, |at, p| at.driven(*p));
    assert!(end.at.distance(Vec2::new(2.0, 3.0)) < 1e-12 && end.heading.abs() < 1e-12);
}

fn plane(circle: f64, reverse: bool) -> Construction {
    Construction::new_plane(PlaneConfig::Car(Car { circle, reverse }))
}

fn car(c: &mut Construction, x: f64, y: f64, heading: f64) -> (ObjectId, ObjectId) {
    let at = c.add_point(Vec2::new(x, y)).unwrap();
    (
        at,
        c.add_built(Built::Car, vec![at], vec![heading]).unwrap(),
    )
}

#[test]
fn cars_ways_and_regions_are_built_pulled_and_kept_in_the_file() {
    let mut c = plane(1.0, false);
    let ((_, a), (b_at, b)) = (car(&mut c, 0.0, 0.0, 0.0), car(&mut c, 0.0, 2.0, PI));
    let way = c.add_built(Built::Drive, vec![a, b], Vec::new()).unwrap();
    let region = c.add_built(Built::InReach, vec![a], vec![2.0]).unwrap();
    let length = c.add_measure(Quantity::Length, vec![way]).unwrap();
    let on = c.add_point_on(way, Vec2::new(1.0, 1.0)).unwrap();
    assert!(c.positions()[&on].distance(Vec2::new(1.0, 1.0)) < 1e-9);
    let value = |c: &Construction| {
        c.measurements(50.0)
            .iter()
            .find(|m| m.id == length)
            .unwrap()
            .value
            .unwrap()
    };
    assert!((value(&c) - PI).abs() < 1e-9);
    // Turned by a right angle it stands across the way, and the way is longer.
    c.pull_built(b, None, [Vec2::new(-0.5, 2.0), Vec2::new(0.0, 2.5)], 0.1)
        .unwrap();
    assert!(value(&c) > 4.0);
    c.pull_built(
        region,
        None,
        [Vec2::new(2.0, 0.0), Vec2::new(5.0, 0.0)],
        0.1,
    )
    .unwrap();
    assert!(
        matches!(&c.get(region).unwrap().kind, ObjectKind::Built { numbers, .. } if (numbers[0] - 5.0).abs() < 1e-9)
    );
    // One car to a point, ways only between two cars, and nothing of another geometry.
    assert!(c.add_built(Built::Car, vec![b_at], vec![0.0]).is_err());
    assert!(c.add_built(Built::Drive, vec![a, a], Vec::new()).is_err());
    assert!(c
        .add_built(Built::Drive, vec![a, b_at], Vec::new())
        .is_err());
    assert!(c.add_built(Built::InReach, vec![a], vec![0.0]).is_err());
    assert!(c.add_built(Built::Galaxy, vec![b_at], Vec::new()).is_err());
    let json = c.to_json().unwrap();
    let again = Construction::from_json(&json).unwrap();
    assert_eq!(again.objects, c.objects);
    assert_eq!(again.geometry, c.geometry);
    let svg = crate::export::to_svg(&c, &Default::default()).unwrap();
    let paths = svg.matches("<path").count() + svg.matches("<polyline").count();
    assert!(paths >= 4, "{svg}");
    // Other settings keep the cars and change the ways.
    let was = value(&c);
    let free = c
        .with_plane(PlaneConfig::Car(Car {
            circle: 1.0,
            reverse: true,
        }))
        .unwrap();
    assert!(value(&free) < was);
    let euclid = c
        .with_plane(PlaneConfig::Car(Car {
            circle: 0.0,
            reverse: true,
        }))
        .unwrap();
    assert_eq!(value(&euclid), 2.0);
    assert!(c
        .with_plane(PlaneConfig::Car(Car {
            circle: -1.0,
            reverse: true
        }))
        .is_err());
}
