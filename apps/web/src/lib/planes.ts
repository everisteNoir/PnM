/**
 * The geometries that have a module of their own in the engine (`pnm_core::planes`), as the app shows them: what their sliders
 * set, and what is said about it. Their settings are kept in `geometry.plane`, as in a file: `{ moulton: { bend: 2 } }`.
 */
import type { GeometryId } from './geometries';
import { measureNumber } from './measure';
import type { BuiltKind, Vec2 } from './types';

export type OwnId = Extract<GeometryId, 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car'>;
export type OwnSettings = Record<string, number>;

export interface OwnSlider {
  key: string;
  name: string;
  /** For those who cannot see it: what it sets. */
  label: string;
  min: number;
  max: number;
  step: number;
  /** Where the lit part of the slider begins, if not at its left end. */
  from?: number;
  /** The only values there are, when there is nothing between them. */
  only?: number[];
  /** Values with a name; the slider catches there. */
  marks: { at: number; text: string; name: string }[];
}

export interface OwnPlane {
  sliders: OwnSlider[];
  /** What is so with these settings, in one line. */
  says: (settings: OwnSettings) => string;
}

export const OWN: Record<OwnId, OwnPlane> = {
  // It is set by its two arrows on the canvas.
  affine: {
    sliders: [],
    says: () => 'Drag an arrow: lengths and angles change, but what is parallel, a middle or a ratio on a line stays',
  },
  double_torus: {
    sliders: [{
      key: 'flat', name: 'Flat', label: 'Flat: how much of the curvature sits in the corner', min: 0, max: 1, step: .01,
      marks: [{ at: 0, text: '0', name: 'curved' }, { at: 1, text: '1', name: 'flat' }],
    }],
    says: ({ flat }) => (flat === 0 ? 'Curved evenly: a piece of the hyperbolic plane' : flat === 1 ? 'Flat, but round the one corner there are $6\\pi$' : 'A part of the curvature sits in the corner'),
  },
  tropical: {
    sliders: [{
      key: 'thin', name: 'Thin', label: 'Thin: how far an ordinary line seen through logarithms has shrunk to the tropical one', min: 0, max: 1, step: .01,
      marks: [{ at: 0, text: '0', name: 'base e' }, { at: 1, text: '1', name: 'tropical' }],
    }],
    says: ({ thin }) => (thin === 1 ? '$x + y$ is the larger one, and $x \\cdot y$ is the sum' : 'Where the ordinary lines lie on paper with logarithmic axes'),
  },
  padic: {
    sliders: [{
      key: 'p', name: 'p', label: 'p: the prime in whose digits the numbers are written', min: 2, max: 7, step: 1, only: [2, 3, 5, 7],
      marks: [2, 3, 5, 7].map((p) => ({ at: p, text: String(p), name: '' })),
    }],
    says: ({ p }) => `The distance is $1/${p}^k$ when the last $k$ digits agree`,
  },
  // It is set by its curve.
  universe: {
    sliders: [],
    says: () => '$ds^2 = -dt^2 + a(t)^2\\,dx^2$ · the curve is $a$',
  },
  horizon: {
    sliders: [{
      key: 'mass', name: 'Mass', label: 'Mass of the hole: its horizon is twice as far from the middle', min: 0, max: 2, step: .1,
      marks: [{ at: 0, text: '0', name: 'no hole' }, { at: 1, text: '1', name: 'usual' }, { at: 2, text: '2', name: 'most' }],
    }],
    says: ({ mass }) => (mass === 0 ? 'No mass and no hole: the plane of Minkowski' : `The horizon is at $r = 2M = ${Number((2 * mass).toFixed(2))}$`),
  },
  laguerre: {
    sliders: [{
      key: 'grow', name: 'Grow', label: 'Grow: what is added to every radius', min: -3, max: 3, step: .01, from: 0,
      marks: [{ at: -3, text: '−3', name: '' }, { at: 0, text: '0', name: 'as drawn' }, { at: 3, text: '3', name: '' }],
    }],
    says: ({ grow }) => (grow === 0 ? 'A point is a circle of radius $0$' : `Every radius $r$ is now $r ${grow > 0 ? '+' : '-'} ${Number(Math.abs(grow).toFixed(2))}$, and what touches goes on touching`),
  },
  // Whether it can reverse is a switch of its own.
  car: {
    sliders: [{
      key: 'circle', name: 'Turning circle', label: 'Turning circle: the radius of the sharpest turn', min: 0, max: 3, step: .1,
      marks: [{ at: 0, text: '0', name: 'Euclid' }, { at: 1, text: '1', name: 'usual' }, { at: 3, text: '3', name: 'wide' }],
    }],
    says: ({ circle, reverse }) => (circle === 0 ? 'It turns where it stands: every way is straight' : reverse ? 'The ways of Reeds and Shepp: with at most two changes of gear' : 'The ways of Dubins: at most three stretches'),
  },
  moulton: {
    sliders: [{
      key: 'bend', name: 'Bend', label: 'Bend: how much a falling line changes its slope at the axis', min: 1, max: 3, step: .01,
      marks: [{ at: 1, text: '1', name: 'straight' }, { at: 2, text: '2', name: 'usual' }, { at: 3, text: '3', name: 'most' }],
    }],
    says: ({ bend }) => (bend === 1 ? 'Every line is straight: the affine plane' : `Falling lines are ${Number(bend.toFixed(2))} times as steep on the right of the axis`),
  },
};

/** The tools with a picture of what is being drawn, by the number that the engine knows them by. */
export const OWN_TOOLS = ['segment', 'line', 'ray', 'circle'];
/** Those that are of space and time. */
export const isSpacetime = (id: string): boolean => id === 'universe' || id === 'horizon';
export const isOwn = (id: string): id is OwnId => id in OWN;
/** The settings of a document in such a geometry. */
export const ownSettings = (geometry: { family: string; plane?: Record<string, Record<string, number | Vec2 | Vec2[]>> } | undefined): OwnSettings | null =>
  (geometry && isOwn(geometry.family) ? (geometry.plane?.[geometry.family] as OwnSettings | undefined) ?? null : null);

/** What only these geometries build, in words. `says` is given what it is made of. */
export const BUILT: Record<BuiltKind, { name: string; /** The sign in front of it in the list. */ sign: string; says: (of: string[], numbers: number[]) => string }> = {
  tropical_curve: { name: 'Curve', sign: '⋎', says: (_, numbers) => (numbers.length === 6 ? 'A conic by its six numbers' : 'A cubic by its ten numbers') },
  padic_triangle: { name: 'Triangle', sign: '△', says: (corners) => `Triangle ${corners.join(' ')}` },
  galaxy: { name: 'Galaxy', sign: '✦', says: ([event]) => `At rest, through ${event}` },
  particle_horizon: { name: 'Particle horizon', sign: '⌄', says: ([event]) => `The farthest whose light has come to ${event}` },
  event_horizon: { name: 'Cosmic event horizon', sign: '⌃', says: ([event]) => `The farthest whose light will still come to ${event}` },
  signals: { name: 'Signals', sign: '⇝', says: ([from, to], [every, count]) => `${count} from ${from.replace('P', '#')} to ${to.replace('P', '#')}, one in ${measureNumber(every)}` },
  faller: { name: 'Falling body', sign: '↯', says: ([event]) => `From rest far away, through ${event}` },
  hovering: { name: 'Hovering clock', sign: '⌷', says: ([event]) => `Stays at the distance of ${event}` },
  turned_line: { name: 'Line', sign: '／', says: ([start, end]) => `Through ${end} and ${start}, turned round` },
  turned_circle: { name: 'Circle', sign: '◯', says: ([center, through]) => `About ${center} through ${through}, turned round` },
  touching_circle: { name: 'Touching circle', sign: '◯', says: (lines) => `Touches ${lines.join(', ').replaceAll('P', '#')}` },
  common_tangent: { name: 'Common tangent', sign: '／', says: ([a, b], [back]) => `Touches ${(back ? [b, a] : [a, b]).join(' and ').replaceAll('P', '#')}` },
  car: { name: 'Car', sign: '▸', says: ([at], [heading]) => `On ${at}, looking to ${Math.round((heading * 180) / Math.PI + 360) % 360}°` },
  drive: { name: 'Shortest way', sign: '↝', says: ([from, to]) => `From car ${from.replace('P', '#')} to car ${to.replace('P', '#')}` },
  in_reach: { name: 'In reach', sign: '◖', says: ([car], [length]) => `Of car ${car.replace('P', '#')} with a drive of at most ${measureNumber(length)}` },
  affine_image: { name: 'Image', sign: '◦', says: ([point, a, b, c, d, e, f]) => `Image of ${point} under ${a} ${b} ${c} → ${d} ${e} ${f}` },
};
