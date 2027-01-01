import { FOLDERS, geometryOf, type EntryId, type GeometryId } from './geometries';
import type { InversiveObject, PnmEngine } from './types';
import crane from './crane.fold?raw';

/** A ready-made construction, built with the same engine calls the tools make, so it is always a valid document. */
export interface Example {
  id: string;
  title: string;
  /** The geometry it shows, whose folder in the menu it is in. */
  of: GeometryId | EntryId;
  /** What there is to see and to do, said when it opens. */
  blurb: string;
  /** Which view it opens in. */
  kind: '2D' | '3D';
  /** Where its 3D view is seen from at first, when that is not where every other one is: around, and from how high, in radians, and how near. */
  seen?: [yaw: number, pitch: number, zoom: number];
  /** Of a projective figure: opened with its dual beside it. */
  dual?: true;
  build: (engine: PnmEngine) => void;
}

const steps = (engine: PnmEngine, list: object[]): void => engine.set_timeline(JSON.stringify(list));
/** A square sheet of paper with its corners at ±4: those are 1 to 4, and the sides AB, BC, CD and DA from 9 on. */
const paper = (engine: PnmEngine): void => void engine.enter_paper('square', undefined, true);
const [A, B, C, D, , , , , , BC, CD, DA] = Array.from({ length: 12 }, (_, i) => i + 1);
/** The crease that does what is said; of several the one with this number. */
const fold = (engine: PnmEngine, index: number, ...onto: [point: number, target: number][]): number => engine.add_fold(onto.map(([point, target]) => ({ type: 'onto', point, target })), index, [], [], 0, 0)[0];
/**
 * The limbs of the lonely crane from its head round to its tail, each lying along an axis of its own that begins in the middle of the star:
 * how far the pleat after it is folded, and its creases, from and to and how far each is folded, a mountain below zero. The two layers of a
 * limb stay 8° apart. Where both of them bend, as in the arm, its ridge has to give way a little.
 */
const LIMBS: readonly [pleat: number, creases: [x: number, y: number, tox: number, toy: number, angle: number][]][] = [
  [156, [[0, 0, 1.9779, 0, -172], [1.9779, 0, 1.8075, 0.5165, 172], [1.9779, 0, 2.9529, 0, 172], [2.9529, 0, 2.7808, 0.2753, -172], [2.9529, 0, 3.9, 0, -172]]],
  [132, [[0, 0, 1.9779, 0, -172], [1.9779, 0, 1.5063, 0.5876, 172], [1.9779, 0, 1.5063, -0.5876, 172], [1.9779, 0, 2.6464, 0, 172], [2.6464, 0, 2.2991, 0.3926, -172],
    [2.6464, 0, 2.2991, -0.3926, -172], [2.6464, 0, 3.4821, 0, -172], [3.4821, 0, 3.1448, 0.1831, 172], [3.4821, 0, 3.1448, -0.1831, 172], [3.4821, 0, 3.9, 0, 172]]],
  [120, [[0, 0, 2.1729, 0, -172], [2.1729, 0, 1.5424, 0.5768, 172], [2.1729, 0, 1.7058, -0.5382, 172], [2.1729, 0, 2.3957, 0.0258, 172],
    [2.3957, 0.0258, 2.366, 0.3785, 48], [2.3957, 0.0258, 2.4287, -0.3663, -48], [2.3957, 0.0258, 2.7857, 0.0464, 172], [2.7857, 0.0464, 2.7807, 0.275, 48],
    [2.7857, 0.0464, 2.7927, -0.2768, -48], [2.7857, 0.0464, 3.2314, 0.0422, 172], [3.2314, 0.0422, 3.2358, 0.1625, 42], [3.2314, 0.0422, 3.2238, -0.1696, -42],
    [3.2314, 0.0422, 3.9, 0, 172]]],
  [132, [[0, 0, 1.9779, 0, -172], [1.9779, 0, 1.7622, 0.5272, 172], [1.9779, 0, 1.7622, -0.5272, 172], [1.9779, 0, 3.9, 0, 172]]],
  [0, [[0, 0, 2.4514, 0, -172], [2.4514, 0, 1.6672, 0.544, 172], [2.4514, 0, 3.9, 0, 172]]],
];
const inversive = (engine: PnmEngine, ...kinds: InversiveObject['kind'][]): number[] => [...engine.add_inversive(JSON.stringify(kinds))];

export const EXAMPLES: readonly Example[] = [
  {
    id: 'waves',
    title: 'Waves',
    of: 'euclidean',
    blurb: 'Two graphs driven by one slider. Press the presentation button and play.',
    kind: '2D',
    build: (engine) => {
      engine.set_parameter('a', 1.5, 0.2, 4);
      engine.add_function('sin(a*x)');
      engine.add_function('0.5*sin(a*x + 1.2)');
      steps(engine, [
        { action: 'param', param: 'a', from: 0.5, to: 3.5, easing: 'smooth', duration_ms: 5000, caption: 'One slider, two waves' },
        { action: 'param', param: 'a', from: 3.5, to: 1, easing: 'smooth', duration_ms: 3000 },
      ]);
    },
  },
  {
    id: 'circumcircle',
    title: 'Triangle and its circle',
    of: 'euclidean',
    blurb: 'The circle through all three corners follows them when you drag.',
    kind: '2D',
    build: (engine) => {
      const a = engine.add_point(-3, -1.5);
      const b = engine.add_point(3, -1.5);
      const c = engine.add_point(0.6, 3);
      const triangle = engine.add_polygon([a, b, c]);
      const circle = engine.add_circle_three(a, b, c);
      steps(engine, [
        { action: 'draw', targets: [triangle], duration_ms: 1600, caption: 'A triangle' },
        { action: 'draw', targets: [circle], duration_ms: 2200, caption: 'The circle through its three corners' },
        { action: 'indicate', targets: [circle], duration_ms: 1100 },
      ]);
    },
  },
  {
    id: 'ellipse',
    title: 'Stretching an ellipse',
    of: 'euclidean',
    blurb: 'An equation in x and y with two sliders, animated.',
    kind: '2D',
    build: (engine) => {
      engine.set_parameter('a', 3, 0.5, 5);
      engine.set_parameter('b', 2, 0.5, 5);
      engine.add_formula('x^2/a^2 + y^2/b^2 = 1');
      steps(engine, [
        { action: 'param', param: 'a', from: 1, to: 4.5, easing: 'smooth', duration_ms: 3500, caption: 'Wider' },
        { action: 'param', param: 'b', from: 3, to: 1, easing: 'smooth', duration_ms: 2500, caption: 'And flatter' },
      ]);
    },
  },
  {
    id: 'twins',
    title: 'The twin paradox',
    of: 'minkowski',
    blurb: 'Minkowski spacetime: the twin who travels and comes back has aged less. Each worldline measures its own proper time.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('minkowski');
      const start = engine.add_point(0, 0);
      const home = engine.add_point(0, 5);
      const turn = engine.add_point(1.8, 2.5);
      const stay = engine.add_segment(start, home);
      const out = engine.add_segment(start, turn);
      const back = engine.add_segment(turn, home);
      const light = [engine.add_null_line(start, 0), engine.add_null_line(start, 1)];
      const ages = [engine.add_measure('length', [stay]), engine.add_measure('length', [out]), engine.add_measure('length', [back])];
      steps(engine, [
        { action: 'draw', targets: light, duration_ms: 1400, caption: 'Light leaves the start at 45°: nothing goes faster' },
        { action: 'draw', targets: [stay], duration_ms: 1800, caption: 'One twin stays at home for 5 years' },
        { action: 'draw', targets: [out, back], duration_ms: 2200, caption: 'The other travels out and back' },
        { action: 'indicate', targets: ages, duration_ms: 1400, caption: 'A bent worldline is shorter: 2 × 1.73 years against 5' },
      ]);
    },
  },
  {
    id: 'nine-planes',
    title: 'One triangle, nine planes',
    of: 'cayley_klein',
    blurb: 'A Cayley–Klein triangle with its sides measured. Drag the K and Time sliders: it keeps its side lengths in every plane that has room for them.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('cayley_klein');
      engine.set_signature(0, 1);
      // Pointing down, so that the measures of its slanting sides, which stand below them, are outside it.
      const a = engine.add_point(-0.5, 0.28);
      const b = engine.add_point(0.44, 0.34);
      const c = engine.add_point(-0.04, -0.46);
      const sides = [engine.add_segment(a, b), engine.add_segment(b, c), engine.add_segment(c, a)];
      const lengths = sides.map((side) => engine.add_measure('length', [side]));
      steps(engine, [
        { action: 'draw', targets: sides, duration_ms: 1800, caption: 'A triangle of the Euclidean plane' },
        { action: 'indicate', targets: lengths, duration_ms: 1300, caption: 'Now move K and Time in the panel below' },
      ]);
    },
  },
  {
    id: 'de-sitter',
    title: 'Light in de Sitter space',
    of: 'cayley_klein',
    blurb: 'De Sitter spacetime in its chart: choose the event to see its light cone; the circle about it is a hyperbola that the absolute cuts off.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('cayley_klein');
      engine.set_signature(-1, -1);
      const event = engine.add_point(0, 0);
      const later = engine.add_point(0.15, 0.45);
      const elsewhere = engine.add_point(0.5, 0.1);
      const timelike = engine.add_segment(event, later);
      const spacelike = engine.add_segment(event, elsewhere);
      const circle = engine.add_circle(event, later);
      const intervals = [engine.add_measure('length', [timelike]), engine.add_measure('length', [spacelike])];
      steps(engine, [
        { action: 'draw', targets: [timelike], duration_ms: 1400, caption: 'A time-like interval: a proper time' },
        { action: 'draw', targets: [spacelike], duration_ms: 1400, caption: 'A space-like one: a proper distance' },
        { action: 'draw', targets: [circle], duration_ms: 2000, caption: 'All events as far in time: a hyperbola' },
        { action: 'indicate', targets: intervals, duration_ms: 1200, caption: 'Choose the event at the centre to see its light cone' },
      ]);
    },
  },
  {
    id: 'unit-circles',
    title: 'Circles of a normed plane',
    of: 'lp',
    blurb: 'Three circles in the taxicab plane are diamonds. Move the p slider from 1 to ∞ and watch them round off, then square up.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('normed');
      const o = engine.add_point(0, 0);
      const rims = [engine.add_point(1, 0), engine.add_point(2, 0), engine.add_point(3, 0)];
      const circles = rims.map((rim) => engine.add_circle(o, rim));
      const radius = engine.add_measure('length', [circles[0]]);
      steps(engine, [
        { action: 'draw', targets: circles, duration_ms: 2200, caption: 'Circles of radius 1, 2 and 3 in taxicab distance' },
        { action: 'indicate', targets: [radius], duration_ms: 1300, caption: 'Its circumference is 8, not 2π: now move p' },
      ]);
    },
  },
  {
    id: 'wind',
    title: 'There and back in a wind',
    of: 'lp',
    blurb: 'The way against the wind takes longer than the way with it, and the places reached in the same time make circles that are carried off. Drag the middle of the marked circle to turn the wind.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('normed');
      engine.set_gauge('lp', .5, 1);
      engine.drag_shape(engine.shape_handles(0, 0, 1).length / 3 - 1, 0, 0, 1, .5, 0);
      const [a, b] = [engine.add_point(-3, 0), engine.add_point(3, 0)];
      const circles = [1, 2, 3].map((time) => engine.add_circle_radius(a, time));
      const [there, back] = [engine.add_measure('distance', [a, b]), engine.add_measure('distance', [b, a])];
      steps(engine, [
        { action: 'draw', targets: circles, duration_ms: 2400, caption: 'Where one gets to in 1, 2 and 3 units of time' },
        { action: 'indicate', targets: [there], duration_ms: 1300, caption: 'With the wind: speed 1.5' },
        { action: 'indicate', targets: [back], duration_ms: 1300, caption: 'Against it: speed 0.5, three times as long' },
      ]);
    },
  },
  {
    id: 'lensing',
    title: 'Light past a black hole',
    of: 'holes',
    blurb: 'A fan of light meets a hole: some rays are swallowed, some go round it, the rest are bent. Drag the hole, or make it heavier with the mass slider.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      const hole = engine.add_hole(engine.add_point(0, 0), .6);
      const fan = engine.add_beam(engine.add_point(-6.5, 1), engine.add_point(-3.5, .8));
      steps(engine, [
        { action: 'draw', targets: [hole], duration_ms: 1400, caption: 'On this ring light goes round for ever' },
        { action: 'draw', targets: [fan], duration_ms: 3600, caption: 'Closer than that it falls in; farther out it is bent and leaves' },
      ]);
    },
  },
  {
    id: 'round-a-hole',
    title: 'A triangle round a black hole',
    of: 'holes',
    blurb: 'Its sides are rays of light and its angles add up to far less than 180°. Drag a corner past the hole and a side goes over to the other way round.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      const hole = engine.add_hole(engine.add_point(0, 0), .5);
      const [a, b, c] = [engine.add_point(-3.4, -2), engine.add_point(3.4, -2), engine.add_point(0, 3.2)];
      const triangle = engine.add_polygon([a, b, c]);
      const angles = [engine.add_angle(b, a, c, true), engine.add_angle(c, b, a, true), engine.add_angle(a, c, b, true)];
      steps(engine, [
        { action: 'draw', targets: [hole], duration_ms: 1200, caption: 'A black hole' },
        { action: 'draw', targets: [triangle], duration_ms: 2600, caption: 'The quickest ways between three points round it' },
        { action: 'indicate', targets: angles, duration_ms: 1500, caption: 'The curvature inside takes most of the 180° away' },
      ]);
    },
  },
  {
    id: 'string-light',
    title: 'Seen twice: a cosmic string',
    of: 'strings',
    blurb: 'The plane is flat, but 60° are missing round the string. Light that goes by on both sides crosses behind it, so whoever stands there sees every star twice. Drag the string through the light.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      engine.enter_surface('strings', 0, false);
      const string = engine.add_hole(engine.add_point(-1, 0), 1 / 6);
      const fan = engine.add_beam(engine.add_point(-6.5, 0), engine.add_point(-3.5, .04));
      steps(engine, [
        { action: 'draw', targets: [string], duration_ms: 1300, caption: 'Round this string 60° are missing' },
        { action: 'draw', targets: [fan], duration_ms: 3600, caption: 'Both halves of the light go straight on, and cross' },
      ]);
    },
  },
  {
    id: 'nearest-regions',
    title: 'The region nearest to each point',
    of: 'euclidean',
    blurb: 'Every colour is what is nearer to its own point than to any other, and the fine lines join the points whose regions touch. Drag a point, or go to another geometry: the regions are of its own distance.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('euclidean');
      const points = [[-3.1, 1.6], [-.9, 2.3], [1.6, 1.9], [3.4, .7], [-3.6, -1], [-1.3, .2], [.7, -.3], [-2, -2.2], [.3, -2.4], [2.6, -1.7]].map(([x, y]) => engine.add_point(x, y));
      const regions = engine.add_nearest(points, false), links = engine.add_nearest(points, true);
      engine.set_style([links], JSON.stringify({ width: 1, opacity: .55, dash: 'dashed' }));
      steps(engine, [
        { action: 'draw', targets: [regions], duration_ms: 2400, caption: 'Each point takes what is nearest to it' },
        { action: 'draw', targets: [links], duration_ms: 1800, caption: 'Points whose regions touch are neighbours' },
      ]);
    },
  },
  {
    id: 'carried-arrow',
    title: 'An arrow comes home turned',
    of: 'spherical',
    blurb: 'It is carried round an eighth of a sphere and never turned on the way, yet it comes back at a right angle to how it left. Pick it to send it round again, and drag a corner: the turn is the area.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('spherical');
      const corners = [[0, 0], [2, 0], [0, 2]].map(([x, y]) => engine.add_point(x, y));
      const octant = engine.add_polygon(corners);
      const arrow = engine.add_measure('turn', [octant]);
      steps(engine, [
        { action: 'draw', targets: [octant], duration_ms: 2000, caption: 'Three right angles: an eighth of the sphere' },
        { action: 'draw', targets: [arrow], duration_ms: 5200, caption: 'The arrow keeps its angle with each side' },
        { action: 'indicate', targets: [octant], duration_ms: 1500, caption: 'Back home it has turned by 90°, as much as the area' },
      ]);
    },
  },
  {
    id: 'string-triangle',
    title: 'A triangle round a cosmic string',
    of: 'strings',
    blurb: 'All its sides are straight and nothing inside is curved, but its angles add up to 180° and what is missing round the string. Drag a corner until the string is outside.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      engine.enter_surface('strings', 0, false);
      const string = engine.add_hole(engine.add_point(0, 0), .125);
      const [a, b, c] = [engine.add_point(-3.4, -2), engine.add_point(3.4, -2), engine.add_point(0, 3.2)];
      const triangle = engine.add_polygon([a, b, c]);
      const angles = [engine.add_angle(b, a, c, true), engine.add_angle(c, b, a, true), engine.add_angle(a, c, b, true)];
      steps(engine, [
        { action: 'draw', targets: [string], duration_ms: 1200, caption: 'Round this string 45° are missing' },
        { action: 'draw', targets: [triangle], duration_ms: 2600, caption: 'Three straight sides round it' },
        { action: 'indicate', targets: angles, duration_ms: 1500, caption: '225° in all: 180° and the 45° of the string' },
      ]);
    },
  },
  {
    id: 'hill',
    title: 'On the potter’s wheel: a hill is a lens',
    of: 'wheel',
    blurb: 'Light that starts side by side comes together again behind the round hill, without being bent anywhere: every ray goes straight on. Drag the dots on the outline and watch, then press 3D.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      engine.enter_surface('wheel', 1, false);
      engine.set_outline('bell');
      const fan = engine.add_beam(engine.add_point(-6, 0), engine.add_point(-3, 0)), meeting = engine.add_point(1.57, 0);
      steps(engine, [
        { action: 'draw', targets: [fan], duration_ms: 4200, caption: 'Over the hill light comes together again' },
        { action: 'indicate', targets: [meeting], duration_ms: 1200, caption: 'Nearly all of it meets in one place' },
      ]);
    },
  },
  {
    id: 'wormhole',
    title: 'Light at a wormhole',
    of: 'wormhole',
    blurb: 'Two planes are joined at the bright ring. Some of the light goes through to the other plane, the rest swings round and comes back. Press 3D and twist it open.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      engine.enter_surface('wormhole', 1.2, false);
      const fan = engine.add_beam(engine.add_point(-6.5, 2.4), engine.add_point(-3.5, 2.2));
      const [a, b, c] = [engine.add_point(-3, -2.6), engine.add_point(3.2, -2.4), engine.add_point(3.4, 2.4)];
      const loop = engine.add_polygon([a, b, c]);
      steps(engine, [
        { action: 'draw', targets: [fan], duration_ms: 3600, caption: 'Inside the ring lies the other plane' },
        { action: 'draw', targets: [loop], duration_ms: 2200, caption: 'A loop round the neck cannot be drawn together' },
      ]);
    },
  },
  {
    id: 'ring',
    title: 'Two triangles on a torus',
    of: 'torus',
    blurb: 'On the outside of a round torus the angles add up to more than 180°, on the inside to less. Press 3D to see why.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('riemannian');
      engine.enter_surface('ring', .6, false);
      const triangle = (x: number, y: number, s: number): [number, number[]] => {
        const [a, b, c] = [engine.add_point(x - s, y - .8 * s), engine.add_point(x + s, y - .8 * s), engine.add_point(x, y + .9 * s)];
        return [engine.add_polygon([a, b, c]), [engine.add_angle(b, a, c, true), engine.add_angle(c, b, a, true), engine.add_angle(a, c, b, true)]];
      };
      const [outer, wide] = triangle(-3, 0, 1.2);
      const [inner, narrow] = triangle(3, 3.1, 1.2);
      steps(engine, [
        { action: 'draw', targets: [outer], duration_ms: 1600, caption: 'On the outside the torus is curved like a ball' },
        { action: 'indicate', targets: wide, duration_ms: 1300, caption: 'The angles add up to 257°' },
        { action: 'draw', targets: [inner], duration_ms: 1600, caption: 'On the inside it is curved like a saddle' },
        { action: 'indicate', targets: narrow, duration_ms: 1300, caption: 'Here they stay under 180°' },
      ]);
    },
  },
  {
    id: 'spider',
    title: 'The spider and the fly',
    of: 'polyhedral',
    blurb: 'A riddle of Dudeney’s: a room is 30 feet long, 12 wide and 12 high. The spider sits on one end wall, a foot below the ceiling, the fly on the other, a foot above the floor. The shortest way is not 42 feet but 40, over five of the six sides. Press 3D to fold the room, and drag the fly.',
    kind: '2D',
    build: (engine) => {
      engine.enter_polyhedron('box', [6, 2.4, 2.4], false);
      const [spider, fly] = [engine.add_point(-5.2, 0), engine.add_point(3.2, 0)];
      const way = engine.add_segment(spider, fly);
      engine.set_label(spider, 'spider');
      engine.set_label(fly, 'fly');
      steps(engine, [
        { action: 'draw', targets: [way], duration_ms: 3200, caption: 'Straight over five walls: 40 feet' },
      ]);
    },
  },
  {
    id: 'corner',
    title: 'Three right angles at a corner',
    of: 'polyhedral',
    blurb: 'All sides are the straightest there are, and yet this triangle has three right angles: the corner of the box inside it has a quarter of the full turn too little. Drag a point until the corner is outside, and it is 180° again.',
    kind: '2D',
    build: (engine) => {
      engine.enter_polyhedron('box', [], false);
      const corners = [engine.add_point(1, .5), engine.add_point(3, .5), engine.add_point(1, 2.5)];
      const next = (i: number) => corners[i % 3];
      const sides = corners.map((_, i) => engine.add_segment(next(i), next(i + 1)));
      const angles = corners.map((_, i) => engine.add_angle(next(i + 1), next(i), next(i + 2), true));
      steps(engine, [
        { action: 'draw', targets: sides, duration_ms: 2600, caption: 'Round a corner of the box, on three of its sides' },
        { action: 'indicate', targets: angles, duration_ms: 1500, caption: '270°: 180° and the 90° that are missing at the corner' },
      ]);
    },
  },
  {
    id: 'dual',
    title: 'Points and lines change places',
    of: 'projective',
    blurb: 'Every point has a rose line, and every line a rose point. Three points on one line give three lines through one point, and five points of a conic five lines that touch another. Drag the points, then press 3D.',
    kind: '2D',
    dual: true,
    build: (engine) => {
      engine.new_document('projective');
      engine.set_model('projective_homogeneous');
      const five = [[-1.6, .3], [1.5, .7], [.4, 1.3], [-.9, -1.1], [1.1, -.9]].map(([x, y]) => engine.add_point(x, y));
      const conic = engine.add_conic_five(five), line = engine.add_line(five[0], five[1]), third = engine.add_point_on(line, 3.2, .92);
      steps(engine, [
        { action: 'draw', targets: [line, third], duration_ms: 1600, caption: 'Three points on a line, three lines through a point' },
        { action: 'draw', targets: [conic], duration_ms: 2400, caption: 'Points of a conic, lines that touch a conic' },
      ]);
    },
  },
  {
    id: 'parallels',
    title: 'Seven lines, every point once',
    of: 'finite',
    blurb: 'A plane of only 49 points. The seven lines are parallel, one color each: no two share a point, and together they have them all. Drag the point marked “way” to turn them, slide p for another plane, or press 3D.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('finite');
      const [middle, way] = [engine.add_point(0, 0), engine.add_point(2, 1)];
      engine.set_label(way, 'way');
      const first = engine.add_line(middle, way);
      const through = [-3, -2, -1, 1, 2, 3].map((y) => engine.add_point(0, y));
      const others = through.map((point) => engine.add_parallel(point, first));
      for (const point of through) engine.set_hidden(point, true);
      const lines = [...others.slice(0, 3), first, ...others.slice(3)];
      ['#f2b25e', '#f07a8c', '#c58bf2', '#7aa2ff', '#5fd0e6', '#6fd39a', '#d8e06a'].forEach((color, i) => engine.set_style([lines[i]], JSON.stringify({ color })));
      steps(engine, [
        { action: 'draw', targets: [first], duration_ms: 2600, caption: 'A line leaves the square and comes back on the other side' },
        { action: 'draw', targets: others, duration_ms: 3200, caption: 'Seven of them have every point once' },
      ]);
    },
  },
  {
    id: 'heights',
    title: 'Three heights among 121 points',
    of: 'finite',
    blurb: 'There are no lengths and no angles in this plane, and yet the three heights of a triangle meet in one point, H. The proof only adds and multiplies, and that can be done mod 11 as well. Drag a corner, or slide p.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('finite');
      engine.set_modulus(11);
      const corners = [[-2, -3], [3, -1], [1, 3]].map(([x, y]) => engine.add_point(x, y));
      corners.forEach((corner, i) => engine.set_label(corner, 'ABC'[i]));
      const sides = corners.map((_, i) => engine.add_line(corners[(i + 1) % 3], corners[(i + 2) % 3]));
      const heights = corners.map((corner, i) => engine.add_perpendicular(corner, sides[i]));
      const meet = engine.add_intersection(heights[0], heights[1], 0);
      engine.set_label(meet, 'H');
      steps(engine, [
        { action: 'draw', targets: sides, duration_ms: 2600, caption: 'The three sides' },
        { action: 'draw', targets: heights, duration_ms: 2600, caption: 'The three heights' },
        { action: 'indicate', targets: [meet], duration_ms: 1300, caption: 'One point on all three' },
      ]);
    },
  },
  {
    id: 'slant',
    title: 'One ellipse for every triangle',
    of: 'affine',
    blurb: 'The ellipse touches the sides at their midpoints, and its centre is the centroid. Drag an arrow of the frame: the triangle becomes any other, and all of this stays true. That is what affine geometry is about.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('affine');
      const [a, b, c] = [[-3, -2], [3, -2], [1, 3]].map(([x, y]) => engine.add_point(x, y));
      [a, b, c].forEach((corner, i) => engine.set_label(corner, 'ABC'[i]));
      const sides = [[a, b], [b, c], [c, a]].map(([from, to]) => engine.add_segment(from, to));
      const middles = [[a, b], [b, c], [c, a]].map(([from, to]) => engine.add_midpoint(from, to));
      const medians = [[a, 1], [b, 2], [c, 0]].map(([corner, side]) => engine.add_segment(corner, middles[side]));
      const centre = engine.add_triangle_centre(a, b, c, 'centroid');
      engine.set_label(centre, 'G');
      const turned = middles.slice(0, 2).map((point) => engine.add_rotation(point, centre, 180));
      for (const point of turned) engine.set_hidden(point, true);
      const ellipse = engine.add_conic_five([...middles, ...turned]);
      engine.set_style(medians, JSON.stringify({ dash: 'dashed', width: 1.5 }));
      engine.set_style([ellipse], JSON.stringify({ color: '#f2b25e' }));
      engine.add_measure('ratio', [a, middles[1], centre]);
      steps(engine, [
        { action: 'draw', targets: sides, duration_ms: 1800, caption: 'Any triangle' },
        { action: 'draw', targets: medians, duration_ms: 1800, caption: 'Its medians meet two thirds of the way down' },
        { action: 'draw', targets: [ellipse], duration_ms: 2200, caption: 'One ellipse touches all three sides at their midpoints' },
      ]);
    },
  },
  {
    id: 'desargues',
    title: 'Desargues fails',
    of: 'moulton',
    blurb: 'Two triangles are seen from O one behind the other. In the plane of Euclid their sides meet on one line, whatever they look like. Here the third point is off it, because lines bend at the axis. Slide Bend down to 1 and it falls into place.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('moulton');
      const eye = engine.add_point(1, -1);
      engine.set_label(eye, 'O');
      const near = [[-2, -2.5], [3.5, 0.5], [-3, 0]].map(([x, y]) => engine.add_point(x, y));
      const sight = near.map((corner) => engine.add_line(eye, corner));
      const far = [[-0.2, -1.6], [5.375, 1.625], [-1.4, -0.32]].map(([x, y], i) => engine.add_point_on(sight[i], x, y));
      near.forEach((corner, i) => engine.set_label(corner, 'ABC'[i]));
      far.forEach((corner, i) => engine.set_label(corner, `${'ABC'[i]}′`));
      const sides = [near, far].map((corners) => [0, 1, 2].map((i) => engine.add_line(corners[i], corners[(i + 1) % 3])));
      const meets = sides[0].map((side, i) => engine.add_intersection(side, sides[1][i], 0));
      meets.forEach((point, i) => engine.set_label(point, 'PQR'[i]));
      const axis = engine.add_line(meets[0], meets[1]);
      engine.set_style(sight, JSON.stringify({ dash: 'dotted', width: 1 }));
      engine.set_style(sides[0], JSON.stringify({ color: '#7aa2ff' }));
      engine.set_style(sides[1], JSON.stringify({ color: '#6fd39a' }));
      engine.set_style([axis, ...meets], JSON.stringify({ color: '#f2b25e' }));
      steps(engine, [
        { action: 'draw', targets: sight, duration_ms: 1800, caption: 'Three lines of sight from O' },
        { action: 'draw', targets: [...sides[0], ...sides[1]], duration_ms: 2600, caption: 'Two triangles with their corners on them' },
        { action: 'draw', targets: [axis], duration_ms: 1600, caption: 'Two pairs of sides meet on this line' },
        { action: 'indicate', targets: [meets[2]], duration_ms: 1300, caption: 'The third pair does not' },
      ]);
    },
  },
  {
    id: 'through_the_wall',
    title: 'Two holes, one octagon',
    of: 'double_torus',
    blurb: 'Opposite sides of the octagon are one: the short way from A to B goes out on the right and comes in on the left. Slide Flat to 1, and all the curvature gathers in the corner.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('double_torus');
      const [a, b, c, d] = [[3.4, 0.4], [-3.3, 0.6], [-1, -1.5], [0.5, -1.5]].map(([x, y]) => engine.add_point(x, y));
      [a, b].forEach((point, i) => engine.set_label(point, 'AB'[i]));
      const way = engine.add_segment(a, b);
      const circle = engine.add_circle(c, d);
      engine.set_style([way], JSON.stringify({ color: '#f2b25e' }));
      engine.add_measure('distance', [a, b]);
      steps(engine, [
        { action: 'draw', targets: [way], duration_ms: 2400, caption: 'Out over one side, in over the opposite one' },
        { action: 'draw', targets: [circle], duration_ms: 2000, caption: 'Near a point it looks like any plane' },
      ]);
    },
  },
  {
    id: 'tropical_lines',
    title: 'A line is a Y',
    of: 'tropical',
    blurb: 'Where a sum is the larger number, a line is three rays from one point. Two points still have one line, two lines meet exactly once, and five points have one conic. Drag any point.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('tropical');
      const five = [[-3, 1], [2, 2.5], [0, -2], [3, -1], [-1, 3]].map(([x, y]) => engine.add_point(x, y));
      const conic = engine.add_conic_five(five);
      const line = engine.add_line(five[0], five[1]);
      const other = engine.add_line(five[2], five[3]);
      const meeting = engine.add_intersection(line, other, 0);
      // Right beside another point there is no room for its name.
      engine.set_style([meeting], JSON.stringify({ name_hidden: true }));
      engine.set_style([conic], JSON.stringify({ color: '#7aa2ff' }));
      engine.set_style([line, other], JSON.stringify({ color: '#f2b25e' }));
      steps(engine, [
        { action: 'draw', targets: [line, other], duration_ms: 2400, caption: 'Two lines and the one point where they meet' },
        { action: 'draw', targets: [conic], duration_ms: 2800, caption: 'The conic through five points' },
      ]);
    },
  },
  {
    id: 'redshift',
    title: 'Light that grows with space',
    of: 'universe',
    blurb: 'Time goes up. The galaxies stay where they are and yet drift apart, for space grows under them. A sends a signal every half unit of time, and B gets them more and more slowly: this is the redshift. Shape the curve of the growth, or pull a signal.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('universe');
      const built = (what: string, of: number[], numbers: number[] = []) => engine.add_built(JSON.stringify([{ type: 'built', data: { what, of, numbers } }]))[0];
      const events = [-5, -3, -1, 0.5, 3, 5].map((x) => engine.add_point(x, 1)), galaxies = events.map((event) => built('galaxy', [event]));
      engine.set_label(events[2], 'A');
      engine.set_label(events[3], 'B');
      for (const i of [0, 1, 4, 5]) engine.set_hidden(events[i], true);
      const light = built('signals', [galaxies[2], galaxies[3]], [0.5, 5]);
      engine.add_measure('redshift', [light]);
      engine.set_style(galaxies, JSON.stringify({ color: '#7aa2ff' }));
      engine.set_style([light], JSON.stringify({ color: '#f2b25e' }));
      steps(engine, [
        { action: 'draw', targets: galaxies, duration_ms: 2200, caption: 'Galaxies at rest, while space grows' },
        { action: 'draw', targets: [light], duration_ms: 3000, caption: 'Five signals: sent evenly, and received more and more slowly' },
      ]);
    },
  },
  {
    id: 'falling',
    title: 'Light that never comes out',
    of: 'horizon',
    blurb: 'Time goes up, and space flows into the black hole in the middle. A falls in and sends a signal every half unit of its time to B, who hovers outside. They arrive more and more slowly, and what A sends from inside the dashed horizon ends in the middle. On the left two light cones show why: inside, both sides lean inwards. Change the mass, or look at the diagram of Penrose.',
    kind: '2D',
    seen: [0.9, 0.5, 1],
    build: (engine) => {
      engine.new_document('horizon');
      const built = (what: string, of: number[], numbers: number[] = []) => engine.add_built(JSON.stringify([{ type: 'built', data: { what, of, numbers } }]))[0];
      const a = engine.add_point(3.6, -2.2), b = engine.add_point(5.5, -2.2), falls = built('faller', [a]), clock = built('hovering', [b]);
      engine.set_label(a, 'A');
      engine.set_label(b, 'B');
      const light = built('signals', [falls, clock], [0.5, 7]);
      engine.add_measure('redshift', [light]);
      const cones = [[-3.4, -1], [-1.1, 2.2]].map(([x, t], i) => { const event = engine.add_point(x, t); engine.set_label(event, 'CD'[i]); return [engine.add_null_line(event, 0), engine.add_null_line(event, 1)]; });
      engine.set_style([falls, clock], JSON.stringify({ color: '#7aa2ff' }));
      engine.set_style([light], JSON.stringify({ color: '#f2b25e' }));
      engine.set_style(cones.flat(), JSON.stringify({ color: '#8ad6b4' }));
      steps(engine, [
        { action: 'draw', targets: [falls, clock], duration_ms: 2200, caption: 'A falls from rest far away, and B hovers' },
        { action: 'draw', targets: [light], duration_ms: 3000, caption: 'A signal every half unit: the last ones never arrive' },
        { action: 'draw', targets: cones.flat(), duration_ms: 2200, caption: 'Outside light can still get away, inside it cannot' },
      ]);
    },
  },
  {
    id: 'belt',
    title: 'What touches goes on touching',
    of: 'laguerre',
    blurb: 'Circles and lines go in a direction here, like wheels and the belt round them. The green circle is the only one that goes along the belt and the line across it. Slide Grow: every radius gets larger by the same number, the wheels, the belt and the points too, and everything that touches goes on touching.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('laguerre');
      const built = (what: string, of: number[], numbers: number[] = []) => engine.add_built(JSON.stringify([{ type: 'built', data: { what, of, numbers } }]))[0];
      const [a, onA, b, onB, low, high] = [[-3.6, 0.3], [-5.2, 0.3], [3.4, -0.5], [4.3, -0.5], [1.5, -2.6], [1.9, 2.4]].map(([x, y]) => engine.add_point(x, y));
      engine.set_label(a, 'A');
      engine.set_label(b, 'B');
      for (const point of [onB, low, high]) engine.set_hidden(point, true);
      const wheels = [engine.add_circle(a, onA), engine.add_circle(b, onB)];
      const belt = [0, 1].map((way) => built('common_tangent', wheels, [way])), across = engine.add_line(low, high);
      const between = built('touching_circle', [belt[0], across, belt[1]]);
      engine.set_style(wheels, JSON.stringify({ color: '#7aa2ff' }));
      engine.set_style(belt, JSON.stringify({ color: '#f2b25e' }));
      engine.set_style([between], JSON.stringify({ color: '#8ad6b4' }));
      steps(engine, [
        { action: 'draw', targets: wheels, duration_ms: 1800, caption: 'Two wheels that turn the same way' },
        { action: 'draw', targets: belt, duration_ms: 2000, caption: 'The belt: one line there and one back' },
        { action: 'draw', targets: [across, between], duration_ms: 2400, caption: 'Three lines with a direction have exactly one circle' },
      ]);
    },
  },
  {
    id: 'parking',
    title: 'You cannot park sideways',
    of: 'car',
    blurb: 'A car goes forwards and turns, but never sideways. So from A to B, right beside it, it has to drive a whole loop. The shaded region is where A can be after a drive of 3: the two bays beside it are out of reach. Give the cars a reverse gear below, pull the front of a car to turn it, or make the turning circle smaller.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('car');
      const built = (what: string, of: number[], numbers: number[] = []) => engine.add_built(JSON.stringify([{ type: 'built', data: { what, of, numbers } }]))[0];
      const cars = [[-1, -0.5, 0], [-1, 0.9, 0], [3, 2, 2.2]].map(([x, y, heading], i) => { const at = engine.add_point(x, y); engine.set_label(at, 'ABC'[i]); return built('car', [at], [heading]); });
      const region = built('in_reach', [cars[0]], [3]), beside = built('drive', [cars[0], cars[1]]), far = built('drive', [cars[0], cars[2]]);
      engine.add_measure('length', [beside]);
      engine.add_measure('length', [far]);
      engine.set_style([region], JSON.stringify({ color: '#8ad6b4' }));
      engine.set_style([beside], JSON.stringify({ color: '#f2b25e' }));
      engine.set_style([far], JSON.stringify({ color: '#7aa2ff' }));
      steps(engine, [
        { action: 'draw', targets: cars, duration_ms: 1600, caption: 'Three cars: B stands right beside A' },
        { action: 'draw', targets: [region], duration_ms: 2200, caption: 'Where A can be after a drive of 3' },
        { action: 'draw', targets: [far], duration_ms: 2200, caption: 'To C it is an arc, straight on, and an arc' },
        { action: 'draw', targets: [beside], duration_ms: 3000, caption: 'To B it is a whole loop' },
      ]);
    },
  },
  {
    id: 'padic_triangle',
    title: 'Every triangle has two equal sides',
    of: 'padic',
    blurb: 'Two numbers are close here when their last digits agree, so a distance is the size of the smallest square that has both points. The two longest sides of a triangle always come out equal. Drag a corner, or choose another prime.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('padic');
      // A point is given by its place in the picture: the last digit chooses the square, the one before it the square in that.
      const corners = [[-1, -1], [1, 1], [3.6, -3.6]].map(([x, y]) => { const [px, py] = engine.ask_plane('place', new Float64Array([x, y, 52])); return engine.add_point(px, py); });
      corners.forEach((corner, i) => engine.set_label(corner, 'ABC'[i]));
      // Beside its point: above it is the distance to B.
      engine.set_style([corners[0]], JSON.stringify({ name_offset: [0, 18] }));
      engine.add_built(JSON.stringify([{ type: 'built', data: { what: 'padic_triangle', of: corners, numbers: [] } }]));
      [[0, 1], [1, 2], [2, 0]].forEach(([from, to]) => engine.add_measure('distance', [corners[from], corners[to]]));
    },
  },
  {
    id: 'steiner',
    title: 'A chain that always closes',
    of: 'inversive',
    blurb: 'Eight circles between two others, each touching the next. Drag the point inside, choose the chain and move its Start: it stays closed. Slide Flow, or press 3D and turn the ball, and it still does.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('inversive');
      const outer = engine.add_circle(engine.add_point(0, 0), engine.add_point(4, 0));
      const inside = engine.add_point(1.1, .7);
      const [chain] = inversive(engine, { type: 'steiner_chain', data: { circle: outer, point: inside, count: 8, turn: 0 } });
      inversive(engine, { type: 'flow', data: { from: engine.add_point(-6, 0), to: engine.add_point(6, 0) } });
      steps(engine, [
        { action: 'draw', targets: [outer], duration_ms: 1200, caption: 'A circle, and a point inside it' },
        { action: 'draw', targets: [chain], duration_ms: 3200, caption: 'A ring of circles that fits exactly, wherever it starts' },
      ]);
    },
  },
  {
    id: 'limit_set',
    title: 'Mirrors that see each other',
    of: 'inversive',
    blurb: 'Four circles are mirrors, and every image is mirrored again. The images get smaller and smaller, and where they pile up is the limit set. While the mirrors touch it hangs together; drag one of them off, and it falls to dust.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('inversive');
      const size = 1.4, high = Math.sqrt(3) * size, middle = high / 3;
      const mirror = (x: number, y: number, r: number): number => {
        const ends = [engine.add_point(x, y - middle), engine.add_point(x + r, y - middle)];
        // Names would stand in the middle of the finest circles.
        engine.set_style(ends, JSON.stringify({ name_hidden: true }));
        return engine.add_circle(ends[0], ends[1]);
      };
      const mirrors = [mirror(-size, 0, size), mirror(size, 0, size), mirror(0, high, size), mirror(0, middle, 2 * size / Math.sqrt(3) - size)];
      const [limit] = inversive(engine, { type: 'limit_set', data: { mirrors, figure: mirrors, depth: 4 } });
      engine.set_style([limit], JSON.stringify({ color: '#f2b25e' }));
      steps(engine, [{ action: 'draw', targets: [limit], duration_ms: 3600, caption: 'Each image is seen in every other mirror' }]);
    },
  },
  {
    id: 'gasket',
    title: 'Circles all the way down',
    of: 'inversive',
    blurb: 'Three circles that touch, and in every gap one more that touches its neighbours, again and again. The circle through the three points where they touch crosses them at right angles. Slide Flow to turn it inside out.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('inversive');
      const [a, b, c] = [engine.add_point(-1.8, -1), engine.add_point(1.8, -1), engine.add_point(0, 2.1)];
      const [packing] = inversive(engine, { type: 'gasket', data: { a, b, c, depth: 6 } });
      const through = engine.add_circle_three(a, b, c);
      inversive(engine, { type: 'flow', data: { from: engine.add_point(-6, -.5), to: engine.add_point(6, -.5) } });
      steps(engine, [
        { action: 'draw', targets: [packing], duration_ms: 3600, caption: 'Every gap between three circles holds one more' },
        { action: 'draw', targets: [through], duration_ms: 1600, caption: 'The circle through the three points crosses the first circles at right angles' },
      ]);
    },
  },
  {
    id: 'circle-limit',
    title: 'A circle of mirrors',
    of: 'hyperbolic',
    blurb: 'One small figure, repeated without end in the hyperbolic plane. Drag any copy, or change p and q.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('hyperbolic');
      const [a, b, c, d] = [engine.add_point(.13, .02), engine.add_point(.48, .04), engine.add_point(.5, .22), engine.add_point(.3, .075)];
      const leaf = engine.add_polygon([a, b, c]);
      const bud = engine.add_circle(d, a);
      engine.set_symmetry(7, 3, false, false);
      steps(engine, [
        { action: 'draw', targets: [leaf], duration_ms: 1800, caption: 'One triangle, and its image in every mirror' },
        { action: 'draw', targets: [bud], duration_ms: 2200, caption: 'Every copy has the same size in this plane' },
      ]);
    },
  },
  {
    id: 'mirror-ball',
    title: 'A ball of 120 copies',
    of: 'spherical',
    blurb: 'The mirrors of the dodecahedron repeat a figure 120 times. Press 3D and turn the ball.',
    kind: '2D',
    build: (engine) => {
      engine.new_document('spherical');
      const [a, b, c] = [engine.add_point(.14, .03), engine.add_point(.52, .09), engine.add_point(.33, .17)];
      const leaf = engine.add_polygon([a, b, c]);
      const ring = engine.add_circle(c, b);
      engine.set_symmetry(5, 3, false, false);
      steps(engine, [
        { action: 'draw', targets: [leaf], duration_ms: 1800, caption: 'Twelve pentagons, three at each corner' },
        { action: 'draw', targets: [ring], duration_ms: 1800, caption: '120 tiles, and a copy in each' },
      ]);
    },
  },
  {
    id: 'three-sphere',
    title: 'Four corners, all of them right',
    of: 'spherical',
    blurb: 'A tetrahedron of spherical space with edges a quarter of the way round. All the angles of its faces are right ones, and so are those between them. Sixteen of these fill the whole space, 2π². Move Turn to see it from the far side.',
    kind: '3D',
    build: (engine) => {
      engine.new_document('spherical');
      engine.set_sphere_space(true, false);
      const add = (type: string, data: object) => engine.add_solid(JSON.stringify({ type, data }));
      const [o, a, b, c] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]].map(([x, y, z]) => engine.add_solid_point(x, y, z));
      const solid = add('pyramid', { base: [o, a, b], apex: c });
      for (const targets of [[a, o, b], [o, a, b], [a, b, o], [a, c, b]]) add('measure', { quantity: 'angle', targets });
      add('measure', { quantity: 'volume', targets: [solid] });
      steps(engine, [
        { action: 'orbit', orbit: { yaw: 0.9 + Math.PI * 2, pitch: 0.45, zoom: 1 }, easing: 'linear', duration_ms: 9000, caption: 'Every edge is a quarter of a line, every angle is 90°' },
      ]);
    },
  },
  {
    id: 'orbit',
    title: 'A point around a sphere',
    of: 'euclidean',
    blurb: 'A 3D point on a formula circles a sphere, then the camera turns around it.',
    kind: '3D',
    build: (engine) => {
      engine.set_parameter('t', 0, 0, 6.2832);
      const o = engine.add_solid_point(0, 0, 0);
      engine.add_solid(JSON.stringify({ type: 'sphere_radius', data: { center: o, radius: 2 } }));
      const p = engine.add_solid(JSON.stringify({ type: 'expr_point', data: { expr: '(3.2*cos(t), 3.2*sin(t), 1.4*sin(2*t))', refs: [] } }));
      engine.add_solid(JSON.stringify({ type: 'segment', data: { a: o, b: p } }));
      steps(engine, [
        { action: 'param', param: 't', from: 0, to: 6.2832, easing: 'linear', duration_ms: 6000, caption: 'A point on a formula' },
        { action: 'orbit', orbit: { yaw: 0.9 + Math.PI * 2, pitch: 0.45, zoom: 1 }, easing: 'linear', duration_ms: 7000 },
      ]);
    },
  },
  {
    id: 'three-folds',
    title: 'Three folds that solve a cubic',
    of: 'origami',
    blurb: 'Two points are folded onto two lines at once. The creases touch both parabolas, and their slopes are the roots of t³ + at² + bt + c. Move the sliders.',
    kind: '2D',
    build: (engine) => {
      paper(engine);
      for (const [name, value] of [['a', 0], ['b', -3], ['c', 1]] as const) engine.set_parameter(name, value, -3, 3);
      const [p, q, ...ends] = ['P = (0, 1)', 'Q = (c - a, b)', '(-4, -1)', '(4, -1)', '(-a - c, -4)', '(-a - c, 4)'].map((text) => engine.add_formula(text));
      const [below, beside] = [engine.add_segment(ends[0], ends[1]), engine.add_segment(ends[2], ends[3])];
      ends.forEach((end) => engine.set_hidden(end, true));
      const curves = [engine.add_parabola(p, below), engine.add_parabola(q, beside)];
      ['#f2b25e', '#6fd39a'].forEach((color, i) => { engine.set_style([curves[i], [below, beside][i], [p, q][i]], JSON.stringify({ color })); });
      const creases = [0, 1, 2].map((i) => fold(engine, i, [p, below], [q, beside]));
      creases.forEach((crease) => engine.add_measure('slope', [crease]));
      steps(engine, [
        { action: 'draw', targets: [curves[0]], duration_ms: 1800, caption: 'P onto its line: the creases touch this parabola' },
        { action: 'draw', targets: [curves[1]], duration_ms: 1800, caption: 'Q onto its own: they touch this one' },
        { action: 'draw', targets: creases, duration_ms: 2400, caption: 'Both at once: three creases, and their slopes are the roots' },
        { action: 'param', param: 'c', from: 1, to: 3, easing: 'smooth', duration_ms: 5000, caption: 'Two of them meet at c = 2 and are gone' },
        { action: 'param', param: 'c', from: 3, to: 1, easing: 'smooth', duration_ms: 3000 },
      ]);
    },
  },
  {
    id: 'angle-in-three',
    title: 'An angle cut in three',
    of: 'origami',
    blurb: 'Impossible with ruler and compass, one fold with paper (Abe, 1980). Drag Q to change the angle.',
    kind: '2D',
    build: (engine) => {
      paper(engine);
      const q = engine.add_point(-1, 3.2);
      engine.set_label(q, 'Q');
      const arm = engine.add_ray(A, q);
      const [half, whole] = [engine.add_point_on(DA, -4, -2.5), engine.add_point_on(DA, -4, -1)];
      const level = engine.add_formula('y = -2.5');
      const crease = fold(engine, 0, [A, level], [whole, arm]);
      const [first, second] = [A, half].map((point) => engine.add_reflection(point, crease));
      const thirds = [first, second].map((point) => engine.add_ray(A, point));
      engine.set_style(thirds, JSON.stringify({ color: '#f2b25e' }));
      ['T', 'S'].forEach((name, i) => engine.set_label([first, second][i], name));
      engine.add_text('∠BAQ = {∠BAQ:2}', .6, -.4);
      engine.add_text('∠BAT = {∠BAT:2}', .6, -1.1);
      steps(engine, [
        { action: 'draw', targets: [arm], duration_ms: 1400, caption: 'An angle at the corner A' },
        { action: 'draw', targets: [level], duration_ms: 1400, caption: 'Two points up the side, one twice as high as the other' },
        { action: 'draw', targets: [crease], duration_ms: 2000, caption: 'One fold: A onto the line, and the upper point onto the arm' },
        { action: 'draw', targets: thirds, duration_ms: 2000, caption: 'Where A and the lower point land, the angle is cut in three' },
      ]);
    },
  },
  {
    id: 'haga',
    title: 'Thirds from one fold',
    of: 'origami',
    blurb: 'Fold a corner onto the middle of the opposite side, and another side is cut in the ratio 2 : 1 (Haga). Drag M along the side for other fractions.',
    kind: '2D',
    build: (engine) => {
      paper(engine);
      const m = engine.add_point_on(CD, 0, 4);
      engine.set_label(m, 'M');
      const crease = fold(engine, 0, [B, m]);
      const image = engine.add_reflection(A, crease);
      engine.set_label(image, "A'");
      const side = engine.add_segment(m, image);
      const x = engine.add_intersection(side, DA, 0);
      engine.set_label(x, 'X');
      const cut = engine.add_segment(D, x);
      engine.set_style([cut, x], JSON.stringify({ color: '#f2b25e' }));
      engine.add_text('DM = {DM/CD:4} of the side', -1.2, -2.2);
      engine.add_text('DX = {DX/CD:4} of the side', -1.2, -2.9);
      steps(engine, [
        { action: 'fold', targets: [crease], from: 0, to: 1, back: true, duration_ms: 4200, caption: 'The corner B onto M, the middle of the side' },
        { action: 'draw', targets: [side, image], duration_ms: 1600, caption: 'The lower side of the paper lands here' },
        { action: 'draw', targets: [cut, x], duration_ms: 1600, caption: 'It crosses the left side at two thirds' },
      ]);
    },
  },
  {
    id: 'flat-round-a-point',
    title: 'Folded flat round a point',
    of: 'origami',
    blurb: 'Four creases meet: every other angle adds up to 180° (Kawasaki), and mountains and valleys differ by two (Maekawa). Drag a point, then move Fold.',
    kind: '2D',
    build: (engine) => {
      paper(engine);
      const o = engine.add_point(-.4, -.5);
      engine.set_label(o, 'O');
      const rays = ([[2.6, 1.2, 2], [-.8, 2.7, 2], [-3, -1.4, 1]] as const).map(([x, y, way]) => {
        const ray = engine.add_ray(o, engine.add_point(x, y));
        engine.fold_part(ray, x, y, way, true);
        return ray;
      });
      engine.add_measure('corner', [o]);
      const [fourth] = engine.flatten_corner(o);
      steps(engine, [
        { action: 'draw', targets: rays, duration_ms: 1800, caption: 'Three creases from a point can go anywhere' },
        { action: 'draw', targets: [fourth], duration_ms: 1600, caption: 'For the paper to lie flat there is one place for the fourth' },
        { action: 'fold', from: 0, to: 1, easing: 'smooth', duration_ms: 3500, caption: 'All four at once' },
        { action: 'fold', from: 1, to: 0, easing: 'smooth', duration_ms: 2500 },
      ]);
    },
  },
  {
    id: 'miura',
    title: 'Miura-ori',
    of: 'origami',
    blurb: 'The fold of maps and solar panels: one cell of eight creases, repeated over the paper, opens and closes in one movement. Move Fold, or drag the points of the cell in 2D.',
    kind: '3D',
    build: (engine) => {
      paper(engine);
      const at = [[-4, -4], [-3, -3.5], [-2, -4], [-4, -3], [-3, -2.5], [-2, -3], [-4, -2], [-3, -1.5], [-2, -2]].map(([x, y], i) => ({ x, y, id: i ? engine.add_point(x, y) : A }));
      // From, to, and whether it is a mountain (1) or a valley (2).
      for (const [i, j, way] of [[0, 1, 1], [1, 2, 1], [3, 4, 2], [4, 5, 2], [0, 3, 2], [3, 6, 1], [1, 4, 1], [4, 7, 2]]) engine.fold_part(engine.add_segment(at[i].id, at[j].id), (at[i].x + at[j].x) / 2, (at[i].y + at[j].y) / 2, way, true);
      engine.set_style(at.slice(1).map(({ id }) => id), JSON.stringify({ name_hidden: true }));
      engine.add_repeat(A, at[2].id, at[6].id);
      steps(engine, [
        { action: 'fold', from: 0, to: .8, easing: 'smooth', duration_ms: 5000, caption: 'Every crease moves at once' },
        { action: 'orbit', orbit: { yaw: 0.9 + Math.PI * 2, pitch: 0.45, zoom: 1 }, easing: 'linear', duration_ms: 6000 },
        { action: 'fold', from: .8, to: 0, easing: 'smooth', duration_ms: 4000, caption: 'And opens again by two corners' },
      ]);
    },
  },
  {
    id: 'crane',
    title: 'Crane',
    of: 'origami',
    blurb: 'The whole pattern of a crane, 99 creases, folded by one slider. Its neck and tail turn up when the body has closed, and then it spreads its wings.',
    kind: '3D',
    seen: [.2, .5, 1],
    build: (engine) => {
      engine.import_fold(crane, 'crane.fold');
      for (const { id, kind } of engine.snapshot().objects) if (kind.type === 'point') engine.set_hidden(id, true);
      steps(engine, [
        { action: 'fold', from: 0, to: 1, easing: 'smooth', duration_ms: 9000, caption: 'The body closes, the neck and the tail turn up, and the wings come down' },
        { action: 'orbit', orbit: { yaw: 0.2 + Math.PI * 2, pitch: 0.4, zoom: 1.2 }, easing: 'smooth', duration_ms: 7000 },
        { action: 'fold', from: 1, to: 0, easing: 'smooth', duration_ms: 6000 },
      ]);
    },
  },
  {
    id: 'lonely-crane',
    title: 'Lonely crane',
    of: 'origami',
    blurb: 'A crane that sits and hugs its knees. Its eight limbs come out of a star, which is a square folded in half four times and cut once, and every crease stops at an angle of its own.',
    kind: '3D',
    seen: [.35, .45, 1.15],
    build: (engine) => {
      engine.enter_paper('square', undefined, true);
      engine.set_paper({ kind: 'square', size: 8, colours: 'white' });
      const middle = engine.add_point(0, 0);
      const half = (...conditions: object[]): number => engine.add_fold(conditions as Parameters<PnmEngine['add_fold']>[0], 0, [], [], 2, 0)[0];
      const known = new Map<string, number>([['0,0', middle]]);
      const at = (x: number, y: number): number => { const key = `${Math.round(x * 1e9)},${Math.round(y * 1e9)}`; if (!known.has(key)) known.set(key, engine.add_point(x, y)); return known.get(key)!; };
      const round = (x: number, y: number, eighths: number): [number, number] => { const c = Math.cos(eighths * Math.PI / 4), s = Math.sin(eighths * Math.PI / 4); return [x * c - y * s, x * s + y * c]; };
      const valley = round(1.5321, 0, .5);
      // Each fold, and the cut, goes on from the paper as it lies folded.
      engine.set_folded(1);
      const level = half({ type: 'onto', point: A, target: D });
      half({ type: 'onto', point: D, target: C });
      const slant = half({ type: 'through', point: middle }, { type: 'through', point: C });
      half({ type: 'align', line: slant, target: level });
      // A cut takes the smaller part away, and here that is the star.
      engine.turn_cut(engine.add_cut([0, 0, 0, 0], at(3.9, 0), at(...valley)));
      engine.set_folded(0);
      // The star lies open again: what it was folded along is not folded any more.
      for (const { id, kind } of engine.snapshot().objects) if (kind.type === 'fold' || kind.type === 'fold_layer') { engine.fold_part(id, 0, 0, 0, true); engine.set_hidden(id, true); }
      LIMBS.forEach(([pleat, creases], limb) => {
        for (const [x, y, tox, toy, angle] of [...creases, ...(pleat ? [[0, 0, ...valley, pleat] as const] : [])]) {
          const alone = limb % 4 === 0 && !y && !toy;
          for (const side of alone ? [1] : [1, -1]) {
            // Its head is to the left, where it is seen best at first.
            const [from, to] = [round(x, side * y, side * limb + 5), round(tox, side * toy, side * limb + 5)];
            const crease = engine.add_segment(at(...from), at(...to));
            engine.fold_part(crease, 0, 0, angle < 0 ? 1 : 2, true);
            engine.fold_to(crease, Math.abs(angle));
          }
        }
      });
      for (const { id, kind } of engine.snapshot().objects) if (kind.type === 'point') engine.set_hidden(id, true);
      steps(engine, [
        { action: 'fold', from: 0, to: 1, easing: 'smooth', duration_ms: 9000, caption: 'A star of eight points closes like an umbrella, and every limb goes its own way' },
        { action: 'orbit', orbit: { yaw: 0.35 + Math.PI * 2, pitch: 0.4, zoom: 1.15 }, easing: 'smooth', duration_ms: 7000 },
        { action: 'fold', from: 1, to: 0, easing: 'smooth', duration_ms: 6000 },
      ]);
    },
  },
];

const entries = FOLDERS.map(({ id, name, parts }) => ({ id, name, of: parts.flatMap((part) => part.rows) }));
const entryNamed = (id: string) => entries.flatMap((folder) => folder.of).find((row) => row.id === id);
/** The folder of a geometry in the menu of examples. The nine planes have one together, which comes first. */
export const exampleFolder = (id: string | undefined): string => entries.find((folder) => folder.of.some((row) => row.id === id))?.id ?? 'nine';
/** The examples in the same folders as the geometries, each with the name and icon of its own. */
export const EXAMPLE_FOLDERS = [{ id: 'nine', name: 'Cayley–Klein' }, ...entries].map(({ id, name }) => ({
  id, name, rows: EXAMPLES.filter((example) => exampleFolder(example.of) === id).map((example) => ({ example, geometry: entryNamed(example.of) ?? geometryOf(example.of) })),
}));
