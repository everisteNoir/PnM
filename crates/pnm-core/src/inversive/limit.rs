//! A figure repeated by a group of maps, and the limit set of the group: the places where the copies pile up.
//!
//! The group is given by mirrors, which are circles and lines, and by Möbius maps. Its maps are gone through step by step, a
//! step being one of these more, and each is known by where it takes one place of the space over the plane (the matrix
//! `h h*` of a frame `h`, four real numbers with `A D - |B|² = 1`). That place is taken to other ones by other maps, and its
//! height over the plane, `1 / D`, is how large things are there. Where that is too small to be seen the search ends, and
//! what is under it is a point of the limit set.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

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
const ODD: [f64; 4] = [0.831_470, 0.555_570, -0.980_785, 0.195_090];
/// The height, in pixels, under which a place is a point of the limit set. Points that follow each other are a few times as far
/// apart, so this is less than a pixel.
const LEAST_PX: f64 = 0.5;
/// A place farther out than this, in units and in pixels, is followed only while it is high beside how far out it is, and
/// up to so many times as far.
const FAR: f64 = 30.0;
const FAR_PX: f64 = 1500.0;
const FARTHEST: f64 = 1000.0;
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

/// A hasher for small whole numbers. Tens of thousands of them are looked up for every picture, so it has to be quick, and
/// nobody chooses them to be alike.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let (whole, rest) = bytes.as_chunks::<8>();
        for eight in whole {
            self.write_i64(i64::from_le_bytes(*eight));
        }
        for byte in rest {
            self.write_i64(i64::from(*byte));
        }
    }

    fn write_i64(&mut self, number: i64) {
        let mixed = (self.0 ^ number as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = mixed ^ (mixed >> 32);
    }
}

type QuickState = BuildHasherDefault<Quick>;

/// Which places, or circles, there have been.
#[derive(Default)]
struct Seen {
    /// The last one of each bin.
    bins: HashMap<i64, usize, QuickState>,
    /// Each with the one before it in its bin.
    all: Vec<([f64; 4], usize)>,
}

impl Seen {
    fn is_new(&mut self, v: [f64; 4]) -> bool {
        let sum: f64 = v.iter().zip(ODD).map(|(v, odd)| v * odd).sum();
        let at = sum / (16.0 * ONE);
        let bin = at.floor();
        let beside = bin + if at - bin < 0.5 { -1.0 } else { 1.0 };
        for bin in [bin, beside] {
            let mut next = self.bins.get(&(bin as i64)).copied().unwrap_or(NONE);
            while next != NONE {
                let (w, before) = self.all[next];
                if v.iter().zip(w).all(|(a, b)| (a - b).abs() <= ONE) {
                    return false;
                }
                next = before;
            }
        }
        let before = self.bins.insert(bin as i64, self.all.len());
        self.all.push((v, before.unwrap_or(NONE)));
        true
    }
}

/// Which strokes of the limit set there have been, by the squares as wide as a point of it that their ends are in. Many maps lead
/// to the same one.
struct Strokes<const N: usize> {
    width: f64,
    had: HashSet<[[i64; N]; 2], QuickState>,
}

impl<const N: usize> Strokes<N> {
    fn new(width: f64) -> Self {
        let had = HashSet::default();
        Self { width, had }
    }

    fn is_new(&mut self, from: [f64; N], to: [f64; N]) -> bool {
        let square = |at: [f64; N]| at.map(|v| (v / self.width).round() as i64);
        self.had.insert([square(from), square(to)])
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
        let found = self.found(by, &|place| flat_size(place, pixels));
        let mut out: Vec<f64> = Vec::new();
        let mut add = |run: &[f64]| {
            if !out.is_empty() && !run.is_empty() {
                out.extend([f64::NAN, f64::NAN]);
            }
            out.extend_from_slice(run);
        };
        let within = |s: Spot, far: f64| s.at().filter(|p| p.length() <= far);
        let large = |c: Cycle| c.a.abs() * LEAST_CIRCLE_PX <= pixels;
        self.copies(&found, &large, &mut |copy| {
            let mut run = Vec::new();
            match copy {
                Ok(track) => pencil.track(&track, Mobius::IDENTITY, &mut run),
                Err(spot) => {
                    if let Some(p) = within(spot, REACH) {
                        let r = POINT_PX / pixels;
                        let corner = |k: i32| p + super::unit(f64::from(k) * 0.25 * super::PI) * r;
                        run.extend((0..=8).map(corner).flat_map(|p| [p.x, p.y]));
                    }
                }
            }
            add(&run);
        });
        // Farther out the search has ended too early to say where the points are.
        let (half, far) = (DOT_PX / pixels, FAR.max(FAR_PX / pixels));
        let mut strokes = Strokes::new(2.0 * half);
        for (at, end) in &found.limit {
            let Some(p) = within(*at, far) else {
                continue;
            };
            let end = end.and_then(|end| within(end, far));
            let end = end.filter(|q| q.distance(p) > half);
            let q = end.unwrap_or(p);
            if strokes.is_new([p.x, p.y], [q.x, q.y]) {
                match end {
                    Some(q) => add(&[p.x, p.y, q.x, q.y]),
                    None => add(&[p.x - half, p.y, p.x + half, p.y]),
                }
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
        let mut strokes = Strokes::new(2.0 * DOT);
        for (at, end) in &found.limit {
            let p = at.on_sphere();
            let end = end.map(Spot::on_sphere).filter(|q| {
                let way = q.sub(p).length();
                way > DOT
            });
            let q = end.unwrap_or(p);
            if !strokes.is_new([p.x, p.y, p.z], [q.x, q.y, q.z]) {
                continue;
            }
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

/// How large things are at a place in the flat picture, in the least sizes that are seen.
fn flat_size([a, _, _, d]: Place, pixels: f64) -> f64 {
    let far = FAR.max(FAR_PX / pixels);
    let (height, out) = (1.0 / d, (a / d).sqrt());
    if out > far && (height < 0.25 * out || out > FARTHEST * far) {
        0.0
    } else {
        height * pixels / LEAST_PX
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

#[cfg(test)]
mod tests {
    use super::super::{across, kissing, packed_circles};
    use super::*;
    use crate::geometry::GeometryFamily;
    use crate::space::ItemKind;
    use crate::{Construction, GeometryError, History, ObjectId, ObjectKind};

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn circle(x: f64, y: f64, r: f64) -> Cycle {
        Cycle {
            a: 1.0 / r,
            b: v(x, y) * (-1.0 / r),
            d: (x * x + y * y - r * r) / r,
        }
    }

    /// The line through the origin at so many degrees.
    fn line(degrees: f64) -> Cycle {
        let (up, along) = degrees.to_radians().sin_cos();
        Cycle {
            a: 0.0,
            b: v(-up, along),
            d: 0.0,
        }
    }

    fn mirrors(of: &[Cycle]) -> Group {
        let maps = of.iter().map(|c| Map::mirror(*c).unwrap());
        Group::new(maps.collect(), Vec::new())
    }

    fn found(group: &Group, pixels: f64) -> Found {
        group.found(Mobius::IDENTITY, &|place| flat_size(place, pixels))
    }

    #[test]
    fn a_map_after_its_inverse_is_none() {
        let turn = Mobius::new([v(1.0, 0.5), v(0.3, -2.0), v(0.1, 0.4), v(1.5, 0.0)]).unwrap();
        let both = [Map::of(turn), Map::mirror(circle(1.0, -0.5, 1.7)).unwrap()];
        let twice = both[0].after(both[1]);
        for map in [both[0], both[1], twice] {
            for p in [v(0.3, 0.4), v(-2.0, 1.0)] {
                let (there, again) = (map.spot(Spot::of(p)), map.after(map.back()));
                assert!(map.back().spot(there).at().unwrap().distance(p) < 1e-12);
                assert!(!again.flips);
                assert!(again.spot(Spot::of(p)).at().unwrap().distance(p) < 1e-12);
            }
        }
        // One after the other is what the word says.
        let p = Spot::of(v(0.7, 0.2));
        assert!(twice.spot(p).is(both[0].spot(both[1].spot(p))));
    }

    #[test]
    fn two_mirrors_that_are_apart_have_two_limit_points() {
        // The points that the inversions in both circles exchange: x² = 3² - 1.
        let found = found(
            &mirrors(&[circle(-3.0, 0.0, 1.0), circle(3.0, 0.0, 1.0)]),
            1e6,
        );
        let mut at: Vec<Vec2> = found.limit.iter().map(|(s, _)| s.at().unwrap()).collect();
        at.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(at.len(), 2);
        assert!(at[0].distance(v(-(8.0_f64.sqrt()), 0.0)) < 1e-5);
        assert!(at[1].distance(v(8.0_f64.sqrt(), 0.0)) < 1e-5);
    }

    #[test]
    fn a_map_that_stretches_leads_to_its_two_fixed_points() {
        let twice = Mobius::new([v(2.0, 0.0), Vec2::ZERO, Vec2::ZERO, v(1.0, 0.0)]).unwrap();
        let group = Group::new(Vec::new(), vec![Map::of(twice)]);
        let found = found(&group, 100.0);
        let ends: Vec<Option<Vec2>> = found.limit.iter().map(|(s, _)| s.at()).collect();
        assert_eq!(ends.len(), 2);
        let near = ends.iter().flatten().filter(|p| p.length() < 0.01).count();
        let far = ends
            .iter()
            .filter(|p| p.is_none_or(|p| p.length() > 1e3))
            .count();
        assert_eq!((near, far), (1, 1));
    }

    #[test]
    fn mirrors_at_right_angles_to_a_circle_have_their_limit_points_on_it() {
        // Three apart, with their centres on the real line.
        let apart = [
            circle(-4.0, 0.0, 1.0),
            circle(0.0, 0.0, 1.5),
            circle(4.0, 0.0, 2.0),
        ];
        let some = found(&mirrors(&apart), 1e4).limit;
        assert!(some.len() > 20);
        for (at, _) in some {
            assert!(at.at().unwrap().y.abs() < 1e-3);
        }
        // Three that touch one another: the circle through the places where they do, with the centre (0, 1/√3).
        let root = 3.0_f64.sqrt();
        let touching = [
            circle(-1.0, 0.0, 1.0),
            circle(1.0, 0.0, 1.0),
            circle(0.0, root, 1.0),
        ];
        let all = found(&mirrors(&touching), 300.0).limit;
        let off = |s: Spot| {
            let p = s.at().unwrap();
            (p.distance(v(0.0, 1.0 / root)) - 1.0 / root).abs()
        };
        assert!(all.len() > 300);
        assert!(all.iter().all(|(at, _)| off(*at) < 3e-3));
        // The strokes up to where two mirrors touch end there exactly.
        let ends: Vec<Spot> = all.iter().filter_map(|(_, end)| *end).collect();
        assert!(ends.len() > 100);
        assert!(ends.iter().all(|end| off(*end) < 1e-6));
    }

    #[test]
    fn mirrors_that_cross_make_a_finite_kaleidoscope() {
        for n in 2..9_usize {
            let group = mirrors(&[line(0.0), line(180.0 / n as f64)]);
            let found = found(&group, 100.0);
            assert_eq!((found.maps.len(), found.limit.len()), (2 * n, 0));
            // The farthest is n steps away.
            assert_eq!(found.maps.iter().map(|(_, steps)| *steps).max(), Some(n));
        }
    }

    /// Four circles that touch one another, and the four mirrors through three of their places each.
    fn packing() -> ([Cycle; 4], [Cycle; 4], [Cycle; 4]) {
        let at = [v(1.0, 0.5), v(-1.5, 1.0), v(0.5, -2.0)].map(Spot::of);
        let start = kissing(at).unwrap();
        let [a, b, c, round] = start;
        let d = a.plus(b).plus(c).plus(round.scaled(2.0));
        let mirror = |p, q, r| across([p, q, r]).sized().unwrap();
        let through = [
            mirror(b, c, d),
            mirror(c, d, a),
            mirror(d, a, b),
            mirror(a, b, c),
        ];
        (start, [a, b, c, d], through)
    }

    #[test]
    fn four_mirrors_that_touch_one_another_have_a_packing_of_circles_for_their_limit_set() {
        let (start, four, through) = packing();
        for (i, one) in through.iter().enumerate() {
            for other in &through[..i] {
                assert!((one.dot(*other).abs() - 1.0).abs() < 1e-9);
            }
        }
        let mut group = mirrors(&through);
        let all = found(&group, 100.0);
        assert!(all.maps.len() > 1000 && all.maps.len() <= MOST_MAPS + 8);
        // No limit point is inside a circle of the packing. The sign of the outside is that at a place of two others.
        let value = |c: Cycle, s: Spot| c.dot(s.form());
        let side = value(start[0], Spot::of(v(0.5, -2.0))).signum();
        for c in packed_circles(start, 5, 0.0) {
            assert!(all.limit.iter().all(|(s, _)| side * value(c, *s) > -2e-3));
        }
        // And every circle is among them.
        for c in packed_circles(start, 2, 0.0) {
            let on = all.limit.iter().filter(|(s, _)| value(c, *s).abs() < 0.01);
            assert!(on.count() > 30);
        }
        // What the group repeats of the four circles are circles of the packing, each once.
        group.curves = four
            .iter()
            .map(|c| Track::whole(super::super::frame_of(*c).unwrap(), true))
            .collect();
        group.depth = 4;
        let known = packed_circles(start, 7, 0.0);
        let same = |a: Cycle, b: Cycle| {
            let gap = |side: f64| a.plus(b.scaled(side)).largest();
            gap(1.0).min(gap(-1.0)) < 1e-6 * a.largest()
        };
        let mut copies: Vec<Cycle> = Vec::new();
        group.copies(&all, &|_| true, &mut |copy| {
            copies.extend(copy.map(|t| t.cycle()))
        });
        assert!(copies.len() > 50);
        for (i, copy) in copies.iter().enumerate() {
            assert!(known.iter().any(|c| same(*copy, *c)));
            assert!(!copies[..i].iter().any(|c| same(*copy, *c)));
        }
    }

    #[test]
    fn strokes_that_fall_on_each_other_are_drawn_once() {
        // Mirrors that cross, but at no part of a full turn, have images over images.
        let corners = [(1.2, 1.2), (-1.2, 1.2), (-1.2, -1.2), (1.2, -1.2)];
        let group = mirrors(&corners.map(|(x, y)| circle(x, y, 1.3)));
        let pixels = 60.0;
        let drawn = group.draw(
            Mobius::IDENTITY,
            &Pencil {
                pixels,
                tolerance: 0.25,
            },
        );
        let points = drawn.iter().filter(|v| !v.is_nan()).count() / 2;
        let limit = found(&group, pixels).limit;
        assert!(points < limit.len(), "{points} of {}", limit.len());
        // And nothing is left out.
        for p in limit.iter().filter_map(|(at, _)| at.at()) {
            let near = |q: &[f64]| (q[0] - p.x).hypot(q[1] - p.y) * pixels < 3.0;
            assert!(p.length() > 20.0 || drawn.windows(2).any(near), "{p:?}");
        }
    }

    #[test]
    fn the_work_has_a_bound() {
        // Three circles that cross anyhow: there is no end of different maps.
        let crossing = [
            circle(-1.0, 0.0, 1.7),
            circle(1.0, 0.0, 1.9),
            circle(0.0, 1.0, 1.45),
        ];
        let mut group = mirrors(&crossing);
        let all = found(&group, 100.0);
        assert!(all.maps.len() >= MOST_MAPS && all.maps.len() < MOST_MAPS + 8);
        group.spots = vec![Spot::of(v(0.2, 0.3))];
        group.depth = 60;
        let mut count = 0;
        group.copies(&all, &|_| true, &mut |_| count += 1);
        assert_eq!(count, MOST_COPIES);
    }

    fn document() -> (Construction, Vec<ObjectId>) {
        let mut c = Construction::new_inversive();
        let at = [
            (-3.0, 0.0),
            (-1.0, 0.0),
            (3.0, 0.0),
            (1.0, 0.0),
            (0.0, 3.0),
            (0.0, 1.0),
        ];
        let p = at.map(|(x, y)| c.add_point(v(x, y)).unwrap());
        let circles = [(0, 1), (2, 3), (4, 5)].map(|(a, b)| c.add_circle(p[a], p[b]).unwrap());
        (c, p.into_iter().chain(circles).collect())
    }

    #[test]
    fn a_limit_set_is_an_object_of_the_document() {
        let (mut c, ids) = document();
        let of = |mirrors: &[usize], figure: &[usize], depth| ObjectKind::LimitSet {
            mirrors: mirrors.iter().map(|i| ids[*i]).collect(),
            maps: Vec::new(),
            figure: figure.iter().map(|i| ids[*i]).collect(),
            depth,
        };
        for wrong in [
            of(&[], &[6], 3),
            of(&[6, 6], &[], 3),
            of(&[0, 6], &[], 3),
            of(&[6, 7], &[7, 7], 3),
            of(&[6, 7], &[], 61),
        ] {
            assert!(c.add_inversive(wrong).is_err());
        }
        let mut history = History::new();
        let id = history
            .add_inversive(&mut c, vec![of(&[6, 7, 8], &[6, 7, 8, 1], 2)])
            .unwrap()[0];
        let drawn = |c: &Construction| {
            let curves = c.view_curves(c.view_map(), 80.0, 0.25);
            let of_it = curves.into_iter().find(|(of, _)| *of == id);
            of_it
                .unwrap()
                .1
                .split(|n| n.is_nan())
                .filter(|run| !run.is_empty())
                .count()
        };
        // Three circles, and 3 + 6 + 12 in them, each once; the point and its copies by 1 + 3 + 6 maps, but the one on its own
        // mirror comes twice. The rest are the limit points.
        let two = drawn(&c);
        history.set_circle_count(&mut c, id, 0, 0.0).unwrap();
        let none = drawn(&c);
        assert_eq!(two - none, 6 + 12 + 9);
        history.undo(&mut c);
        assert_eq!(drawn(&c), two);
        let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(back, c);
        crate::export::to_svg(&c, &Default::default()).unwrap();
        // The limit points are on the sphere too.
        let items = c.riemann_sphere_items();
        let item = items.iter().find(|item| item.id == Some(id.0)).unwrap();
        let ItemKind::Polyline { runs } = &item.kind else {
            panic!("no runs");
        };
        assert!(runs.len() > 3 + 18);
        assert!(runs
            .iter()
            .flatten()
            .all(|p| (p.length() - 1.0).abs() < 1e-3));
        // It goes with one of its mirrors, and has no place in the flat plane.
        let away = c.switched(GeometryFamily::Euclidean, false).unwrap();
        assert_eq!(away.unwrap_err().objects, [id]);
        c.remove_object(ids[0]).unwrap();
        assert!(c.get(id).is_none());
    }

    #[test]
    fn a_mobius_map_is_given_by_three_points_and_their_images() -> Result<(), GeometryError> {
        let mut c = Construction::new_inversive();
        let at = [
            (1.0, 0.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (2.0, 0.0),
            (0.0, 2.0),
            (-2.0, 0.0),
        ];
        let ids = at.map(|(x, y)| c.add_point(v(x, y)).unwrap());
        let kind = |maps| ObjectKind::LimitSet {
            mirrors: Vec::new(),
            maps,
            figure: vec![ids[1]],
            depth: 1,
        };
        let [a, b, ..] = ids;
        assert!(c
            .add_inversive(kind(vec![[a, a, b, a, b, ids[3]]]))
            .is_err());
        let id = c.add_inversive(kind(vec![ids]))?;
        // The point i, 2 i and i / 2, and the limit point 0; the other one is infinity.
        let curves = c.view_curves(c.view_map(), 80.0, 0.25);
        let (_, run) = curves.iter().find(|(of, _)| *of == id).unwrap();
        let runs = run.split(|n| n.is_nan()).filter(|run| !run.is_empty());
        let middles: Vec<f64> = runs
            .map(|run| {
                let y = run.iter().skip(1).step_by(2);
                let (low, high) = y.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), y| {
                    (l.min(*y), h.max(*y))
                });
                (low + high) / 2.0
            })
            .collect();
        assert_eq!(middles.len(), 4);
        for (middle, y) in middles.iter().zip([1.0, 2.0, 0.5, 0.0]) {
            assert!((middle - y).abs() < 0.01, "{middles:?}");
        }
        Ok(())
    }
}
