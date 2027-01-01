//! A figure repeated by a group of maps, and the limit set of the group: the places where the copies pile up.
//!
//! The group is given by mirrors, which are circles and lines, and by Möbius maps. Its maps are gone through step by step, a
//! step being one of these more, and each is known by where it takes one place of the space over the plane (the matrix
//! `h h*` of a frame `h`, four real numbers with `A D - |B|² = 1`). That place is taken to other ones by other maps, and its
//! height over the plane, `1 / D`, is how large things are there. Where that is too small to be seen the search ends, and
//! what is under it is a point of the limit set.

use std::collections::HashMap;

use super::{
    conj, product, sphere_run, times, Cycle, Mobius, Pencil, Spot, Track, EQUATOR, LEAST_CIRCLE_PX,
    REACH,
};
use crate::space::Vec3;
use crate::Vec2;

/// The most maps of a group that are gone through, and the most copies that are drawn.
const MOST_MAPS: usize = 20_000;
const MOST_COPIES: usize = 6_000;
/// Two places of the space, or two circles of size 1, whose numbers differ by no more than this are one.
const ONE: f64 = 1e-5;
/// The numbers are found again by this sum of them, in which hardly any two different ones agree.
const ODD: [f64; 4] = [0.831_470, 0.555_570, -0.980_785, 0.707_107];
/// A place farther out than this, in units and in pixels, is not followed to where the copies get smaller and smaller.
const FAR: f64 = 30.0;
const FAR_PX: f64 = 1500.0;
/// When there are too many maps, what is no larger than this many of the least sizes counts as a point of the limit set.
const COARSE: f64 = 8.0;
/// The least size on the sphere, whose radius is 1.
const LEAST_ON_SPHERE: f64 = 0.006;
/// Half the width of a point of the limit set, and the radius of a copy of a point, in pixels and on the sphere.
const DOT_PX: f64 = 0.5;
const POINT_PX: f64 = 2.0;
const DOT: f64 = 0.0015;
const POINT: f64 = 0.01;
/// How often the place that is taken along is moved to the middle of its images.
const ROUNDS: usize = 64;
/// No letter of a word.
const NONE: usize = usize::MAX;

/// A map of the plane with infinity: a Möbius map, of `z̄` when it `flips`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Map {
    by: Mobius,
    flips: bool,
}

/// A place of the space over the plane: `A, Re B, Im B, D`.
type Place = [f64; 4];

impl Map {
    pub(super) fn mirror(c: Cycle) -> Option<Self> {
        Some(Self {
            by: Mobius::new(c.mirror())?,
            flips: true,
        })
    }

    pub(super) fn of(by: Mobius) -> Self {
        Self { by, flips: false }
    }

    fn seen_by(self, m: Mobius) -> Mobius {
        if self.flips {
            Mobius(m.0.map(conj))
        } else {
            m
        }
    }

    /// This map after another.
    fn after(self, first: Self) -> Self {
        Self {
            by: self.by.after(self.seen_by(first.by)),
            flips: self.flips != first.flips,
        }
    }

    fn back(self) -> Self {
        Self {
            by: self.seen_by(self.by.back()),
            flips: self.flips,
        }
    }

    fn spot(self, s: Spot) -> Spot {
        let s = if self.flips {
            Spot::new(conj(s.z), conj(s.w))
        } else {
            s
        };
        self.by.spot(s)
    }

    fn track(self, t: &Track) -> Track {
        Track {
            frame: Mobius(product(self.by.0, self.seen_by(t.frame).0)),
            ..*t
        }
    }

    /// Where it takes the place that a frame has.
    fn place(self, frame: Mobius) -> Place {
        let [a, b, c, d] = self.by.after(self.seen_by(frame)).0;
        let square = |v: Vec2| v.x * v.x + v.y * v.y;
        let side = times(a, conj(c)) + times(b, conj(d));
        [square(a) + square(b), side.x, side.y, square(c) + square(d)]
    }
}

/// A frame for a place.
fn frame_at([_, x, y, d]: Place) -> Mobius {
    let root = d.sqrt();
    Mobius([
        Vec2::new(1.0 / root, 0.0),
        Vec2::new(x, y) * (1.0 / root),
        Vec2::ZERO,
        Vec2::new(root, 0.0),
    ])
}

/// The point of the plane under a place that is close to it.
fn under([a, x, y, d]: Place) -> Spot {
    if a >= d {
        Spot::new(Vec2::new(a, 0.0), Vec2::new(x, -y))
    } else {
        Spot::new(Vec2::new(x, y), Vec2::new(d, 0.0))
    }
}

/// The two points that a map keeps where they are, one when they are the same; none for a turn, which goes nowhere.
fn fixed(m: Mobius) -> Option<[Spot; 2]> {
    let [a, b, c, d] = m.0;
    let half = (a + d) * 0.5;
    // λ² - 2 half λ + 1 = 0.
    let part = times(half, half) - Vec2::new(1.0, 0.0);
    let turns = half.y.abs() <= ONE && part.x < -ONE;
    if turns {
        return None;
    }
    let long = part.length();
    let root = Vec2::new(
        ((long + part.x) * 0.5).max(0.0).sqrt(),
        ((long - part.x) * 0.5).max(0.0).sqrt().copysign(part.y),
    );
    let of = |value: Vec2| {
        let (one, two) = ((b, value - a), (value - d, c));
        let size = |(z, w): (Vec2, Vec2)| z.length().hypot(w.length());
        let (z, w) = if size(one) > size(two) { one } else { two };
        (z.length().hypot(w.length()) > 0.0).then(|| Spot::new(z, w))
    };
    Some([of(half + root)?, of(half - root)?])
}

/// Which places, or circles, there have been.
#[derive(Default)]
struct Seen(HashMap<i64, Vec<[f64; 4]>>);

impl Seen {
    fn is_new(&mut self, v: [f64; 4]) -> bool {
        let sum: f64 = v.iter().zip(ODD).map(|(v, odd)| v * odd).sum();
        let at = sum / (16.0 * ONE);
        let bin = at.floor();
        let beside = bin + if at - bin < 0.5 { -1.0 } else { 1.0 };
        let close = |w: &[f64; 4]| v.iter().zip(w).all(|(a, b)| (a - b).abs() <= ONE);
        let known = [bin, beside].iter().any(|bin| {
            let there = self.0.get(&(*bin as i64));
            there.is_some_and(|there| there.iter().any(close))
        });
        if !known {
            self.0.entry(bin as i64).or_default().push(v);
        }
        !known
    }
}

/// What an object of this kind is made of.
#[derive(Debug, Clone)]
pub(super) struct Group {
    /// Each with the number of its inverse.
    steps: Vec<(Map, usize)>,
    /// The points that one mirror after another, or one Möbius map again and again, leads to.
    ends: Vec<Vec<Option<[Spot; 2]>>>,
    /// The place that is taken along, near the middle of the group and on none of its mirrors or axes.
    frame: Mobius,
    pub(super) curves: Vec<Track>,
    pub(super) spots: Vec<Spot>,
    pub(super) depth: u8,
}

/// The maps with their steps, and the limit set as points and as short strokes between two of them.
#[derive(Default)]
pub(super) struct Found {
    pub(super) maps: Vec<(Map, usize)>,
    pub(super) limit: Vec<(Spot, Option<Spot>)>,
}

/// A map that has been reached, with its last two letters and how long these two have taken turns.
#[derive(Clone, Copy)]
struct Word {
    map: Map,
    steps: usize,
    last: usize,
    before: usize,
    run: usize,
}

impl Group {
    pub(super) fn new(mirrors: Vec<Map>, maps: Vec<Map>) -> Self {
        let mut steps: Vec<(Map, usize)> = Vec::new();
        for map in mirrors {
            steps.push((map, steps.len()));
        }
        for map in maps {
            let at = steps.len();
            steps.extend([(map, at + 1), (map.back(), at)]);
        }
        let end = |i: usize, j: usize| {
            let (one, two) = (steps[i].0, steps[j].0);
            match (one.flips, two.flips) {
                (true, true) if i != j => fixed(one.after(two).by),
                (false, false) if i == j => fixed(one.by),
                _ => None,
            }
        };
        let all = 0..steps.len();
        let ends = all
            .clone()
            .map(|i| all.clone().map(|j| end(i, j)).collect())
            .collect();
        let mut at: Place = [1.0, 0.0, 0.0, 1.0];
        for _ in 0..ROUNDS {
            let frame = frame_at(at);
            let images = steps.iter().map(|(map, _)| map.place(frame));
            let sum = images.fold(at, |sum, p| std::array::from_fn(|k| sum[k] + p[k]));
            let size = sum[0] * sum[3] - sum[1] * sum[1] - sum[2] * sum[2];
            at = sum.map(|v| v / size.sqrt());
        }
        let aside = Mobius([
            Vec2::new(1.1, 0.0),
            Vec2::new(0.17, 0.23),
            Vec2::ZERO,
            Vec2::new(1.0 / 1.1, 0.0),
        ]);
        Self {
            frame: frame_at(at).after(aside),
            steps,
            ends,
            curves: Vec::new(),
            spots: Vec::new(),
            depth: 0,
        }
    }

    /// Goes through the group as `by` shows it. What is of `size` 1 or more is followed.
    pub(super) fn found(&self, by: Mobius, size: &dyn Fn(Place) -> f64) -> Found {
        let start = Map::of(by);
        let mut seen = [Seen::default(), Seen::default()];
        seen[0].is_new(start.place(self.frame));
        let mut words = vec![Word {
            map: start,
            steps: 0,
            last: NONE,
            before: NONE,
            run: 0,
        }];
        let mut limit = Vec::new();
        let mut next = 0;
        while next < words.len() && words.len() < MOST_MAPS {
            let word = words[next];
            next += 1;
            for (letter, (step, back)) in self.steps.iter().enumerate() {
                if word.last == *back {
                    continue;
                }
                let map = word.map.after(*step);
                let place = map.place(self.frame);
                if !place.iter().all(|v| v.is_finite())
                    || !seen[usize::from(map.flips)].is_new(place)
                {
                    continue;
                }
                let run = if letter == word.before {
                    word.run + 1
                } else {
                    1
                };
                if size(place) >= 1.0 {
                    words.push(Word {
                        map,
                        steps: word.steps + 1,
                        last: letter,
                        before: word.last,
                        run,
                    });
                    continue;
                }
                // Two mirrors that touch lead to their point slowly. From here on the steps are too small to be seen, and
                // together they are a stroke up to it.
                let at = under(place);
                let ends = (run > 1).then(|| self.ends[letter][word.last]).flatten();
                let end = ends.map(|ends| {
                    let [one, two] = ends.map(|s| map.spot(s));
                    let far = |s: Spot| s.against(at).length();
                    if far(one) < far(two) {
                        one
                    } else {
                        two
                    }
                });
                limit.push((at, end));
            }
        }
        for word in &words[next..] {
            let place = word.map.place(self.frame);
            if size(place) < COARSE {
                limit.push((under(place), None));
            }
        }
        Found {
            maps: words.iter().map(|w| (w.map, w.steps)).collect(),
            limit,
        }
    }

    /// The copies of the figure, each circle once: what is not a whole circle as it is, and the points. `large` says whether a
    /// circle is to be drawn.
    fn copies(
        &self,
        found: &Found,
        large: &dyn Fn(Cycle) -> bool,
        each: &mut dyn FnMut(Result<Track, Spot>),
    ) {
        let (mut seen, mut count) = (Seen::default(), 0);
        for (map, steps) in &found.maps {
            if *steps > usize::from(self.depth) || count >= MOST_COPIES {
                return;
            }
            for track in &self.curves {
                let copy = map.track(track);
                if copy.is_whole() {
                    let c = copy.cycle();
                    let v = [c.a, c.b.x, c.b.y, c.d];
                    let side: f64 = v.iter().zip(ODD).map(|(v, odd)| v * odd).sum();
                    if !large(c) || !seen.is_new(v.map(|v| v * side.signum())) {
                        continue;
                    }
                }
                count += 1;
                each(Ok(copy));
            }
            for spot in &self.spots {
                count += 1;
                each(Err(map.spot(*spot)));
            }
        }
    }

    /// All of it as polylines of the picture, with NaN between them.
    pub(super) fn draw(&self, by: Mobius, pencil: &Pencil) -> Vec<f64> {
        let pixels = pencil.pixels;
        let far = FAR.max(FAR_PX / pixels);
        let size = |[a, _, _, d]: Place| {
            let (height, out) = (1.0 / d, (a / d).sqrt());
            if out > far && height < 0.25 * out {
                0.0
            } else {
                height * pixels / LEAST_CIRCLE_PX
            }
        };
        let found = self.found(by, &size);
        let mut out: Vec<f64> = Vec::new();
        let mut add = |run: &[f64]| {
            if !out.is_empty() && !run.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend_from_slice(run);
        };
        let near = |s: Spot| s.at().filter(|p| p.length() <= REACH);
        let large = |c: Cycle| c.a.abs() * LEAST_CIRCLE_PX <= pixels;
        self.copies(&found, &large, &mut |copy| {
            let mut run = Vec::new();
            match copy {
                Ok(track) => pencil.track(&track, Mobius::IDENTITY, &mut run),
                Err(spot) => {
                    if let Some(p) = near(spot) {
                        let r = POINT_PX / pixels;
                        let corner = |k: i32| p + super::unit(f64::from(k) * 0.25 * super::PI) * r;
                        run.extend((0..=8).map(corner).flat_map(|p| [p.x, p.y]));
                    }
                }
            }
            add(&run);
        });
        let half = DOT_PX / pixels;
        for (at, end) in &found.limit {
            let Some(p) = near(*at) else {
                continue;
            };
            match end.and_then(near) {
                Some(q) if q.distance(p) > half => add(&[p.x, p.y, q.x, q.y]),
                _ => add(&[p.x - half, p.y, p.x + half, p.y]),
            }
        }
        out
    }

    /// The same on the Riemann sphere.
    pub(super) fn on_sphere(&self, by: Mobius) -> Vec<Vec<Vec3>> {
        let size = |[a, _, _, d]: Place| 2.0 / (a / EQUATOR + d * EQUATOR) / LEAST_ON_SPHERE;
        let found = self.found(by, &size);
        let mut out = Vec::new();
        self.copies(&found, &super::seen_on_sphere, &mut |copy| match copy {
            Ok(t) => out.push(sphere_run(t.cycle(), (!t.is_whole()).then_some(&t))),
            Err(spot) => {
                let at = spot.on_sphere();
                let (e, f) = beside(at);
                let corner = |k: i32| {
                    let (up, along) = (f64::from(k) * 0.25 * super::PI).sin_cos();
                    at.add(e.scale(along * POINT)).add(f.scale(up * POINT))
                };
                out.push((0..=8).map(corner).collect());
            }
        });
        for (at, end) in &found.limit {
            let p = at.on_sphere();
            let end = end.map(Spot::on_sphere).filter(|q| {
                let way = q.sub(p).length();
                way > DOT
            });
            out.push(match end {
                Some(q) => vec![p, q],
                None => {
                    let (e, _) = beside(p);
                    vec![p.sub(e.scale(DOT)), p.add(e.scale(DOT))]
                }
            });
        }
        out
    }
}

/// Two directions along the sphere at one of its points.
fn beside(at: Vec3) -> (Vec3, Vec3) {
    let e = if at.z.abs() < 0.9 {
        Vec3::new(-at.y, at.x, 0.0)
    } else {
        Vec3::new(0.0, -at.z, at.y)
    };
    let e = e.scale(1.0 / e.length());
    (e, at.cross(e))
}
