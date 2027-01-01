/**
 * The geometries the app knows about, in one table, so the geometry picker is data-driven.
 * Curvature is described, never hard-coded in the UI: a family either has a fixed curvature, one the
 * person can change (the Euclidean, hyperbolic, spherical and elliptic planes, which bend into one
 * another), or none at all (projective geometry is not a curvature). The picker reads `K` from the
 * document (`geometry.curvature`) and falls back to the family's own value.
 */
import type { DomainKind, PaperKind, PolyhedronKind } from './types';

export type GeometryId = 'euclidean' | 'hyperbolic' | 'spherical' | 'elliptic' | 'minkowski' | 'cayley_klein' | 'normed' | 'hilbert' | 'riemannian' | 'inversive' | 'projective' | 'torus' | 'mobius' | 'klein_bottle' | 'polyhedral' | 'finite' | 'origami' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car';

export type CurvatureRule =
  | { kind: 'fixed'; k: number }
  | { kind: 'scalable'; k: number }
  | { kind: 'none' };

export interface GeometryInfo {
  id: GeometryId;
  name: string;
  /** How its points are drawn. */
  model: string;
  curvature: CurvatureRule;
  /** Whether the engine can build constructions in it yet. */
  available: boolean;
  /** Inner SVG of a 24×24 stroke icon. */
  icon: string;
}

export const GEOMETRIES: GeometryInfo[] = [
  { id: 'euclidean', name: 'Euclidean', model: 'Flat plane', curvature: { kind: 'scalable', k: 0 }, available: true, icon: '<path d="M4 8h16M4 16h16M8 4v16M16 4v16" />' },
  { id: 'hyperbolic', name: 'Hyperbolic', model: 'Plane, disk or half-plane', curvature: { kind: 'scalable', k: -1 }, available: true, icon: '<circle cx="12" cy="12" r="8.5" /><path d="M5.5 8.5c3 2.5 3 4.5 0 7M18.5 8.5c-3 2.5-3 4.5 0 7M3.5 12h17" />' },
  { id: 'spherical', name: 'Spherical', model: 'The sphere', curvature: { kind: 'scalable', k: 1 }, available: true, icon: '<circle cx="12" cy="12" r="8.5" /><ellipse cx="12" cy="12" rx="8.5" ry="3.2" /><path d="M12 3.5v17" />' },
  { id: 'elliptic', name: 'Elliptic', model: 'Sphere, opposite points one', curvature: { kind: 'scalable', k: 1 }, available: true, icon: '<path d="M3.5 15.5a8.5 8.5 0 0 1 17 0" /><ellipse cx="12" cy="15.5" rx="8.5" ry="3.2" /><circle cx="3.5" cy="15.5" r="1.4" /><circle cx="20.5" cy="15.5" r="1.4" />' },
  { id: 'minkowski', name: 'Minkowski', model: 'Spacetime, 1 + 1', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<path d="M4 4l16 16M20 4 4 20M12 3v18M3 12h18" />' },
  { id: 'cayley_klein', name: 'Cayley–Klein', model: 'Projective chart, straight lines', curvature: { kind: 'scalable', k: 0 }, available: true, icon: '<rect x="4" y="4" width="16" height="16" rx="2" /><path d="M9.3 4v16M14.7 4v16M4 9.3h16M4 14.7h16" />' },
  { id: 'normed', name: 'Normed plane', model: 'Flat plane, another unit circle', curvature: { kind: 'none' }, available: true, icon: '<path d="M12 3.5 20.5 12 12 20.5 3.5 12Z" />' },
  { id: 'hilbert', name: 'Hilbert', model: 'Inside a convex domain', curvature: { kind: 'none' }, available: true, icon: '<path d="M12 3.5 20.5 19.5h-17Z" /><path d="M7 15.5 14.8 8.7" />' },
  { id: 'torus', name: 'Torus', model: 'Flat, opposite sides glued', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<ellipse cx="12" cy="12" rx="9" ry="6" /><path d="M8 11.5c2 2 6 2 8 0M9.3 12.4c1.5-1.4 3.9-1.4 5.4 0" />' },
  { id: 'mobius', name: 'Möbius strip', model: 'Flat, one side only', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<path d="M3 9c4-4 8 6 12 6s6-2 6-3-2-3-6-3-8 10-12 6c-1.3-1.3-1.3-4.7 0-6Z" />' },
  { id: 'klein_bottle', name: 'Klein bottle', model: 'Flat, no inside', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<rect x="4" y="6" width="16" height="12" /><path d="M10.5 4.5 13 6l-2.5 1.5M10.5 16.5 13 18l-2.5 1.5M2.5 13 4 10.5 5.5 13M18.5 11 20 13.5 21.5 11" />' },
  { id: 'polyhedral', name: 'Polyhedra', model: 'A solid cut open and laid flat', curvature: { kind: 'none' }, available: true, icon: '<path d="M12 3.5 19.5 7.8v8.4L12 20.5l-7.5-4.3V7.8Z" /><path d="M4.5 7.8 12 12l7.5-4.2M12 12v8.5" />' },
  { id: 'riemannian', name: 'Riemann', model: 'Black holes, solids, glued surfaces', curvature: { kind: 'none' }, available: true, icon: '<circle cx="12" cy="12" r="3" fill="currentColor" stroke="none" /><circle cx="12" cy="12" r="5.4" /><path d="M2 5.5c5 0 7-2 10-2s6 2 10 2M2 18.500c5 0 7 2 10 2s6-2 10-2" />' },
  { id: 'inversive', name: 'Inversive', model: 'Circles, lines and Möbius maps', curvature: { kind: 'none' }, available: true, icon: '<circle cx="12" cy="12" r="9" /><circle cx="7.7" cy="12" r="4.7" /><circle cx="16.7" cy="12" r="4.3" /><circle cx="12.6" cy="5.600" r="2.6" /><circle cx="12.6" cy="18.400" r="2.6" />' },
  { id: 'projective', name: 'Projective', model: 'Incidence geometry', curvature: { kind: 'none' }, available: true, icon: '<path d="M3 20 12 4l9 16M7.5 12h9M3 20h18" />' },
  { id: 'finite', name: 'Finite', model: 'Whole numbers mod a prime', curvature: { kind: 'none' }, available: true, icon: `<rect x="3.5" y="3.5" width="17" height="17" rx="2" opacity=".5" />${[7.5, 12, 16.5].flatMap((x) => [7.5, 12, 16.5].map((y) => `<circle cx="${x}" cy="${y}" r="1.2" fill="currentColor" stroke="none" />`)).join('')}` },
  { id: 'affine', name: 'Affine', model: 'No ruler, no angles', curvature: { kind: 'none' }, available: true, icon: '<path d="M7 5h14l-4 14H3Z" /><ellipse cx="12" cy="12" rx="6" ry="4" transform="rotate(-32 12 12)" />' },
  { id: 'moulton', name: 'Moulton', model: 'Lines that bend at an axis', curvature: { kind: 'none' }, available: true, icon: '<path d="M12 3v18" stroke-dasharray="2 2.200" /><path d="M3 8l9 3 7 9M3 16l18-9" />' },
  { id: 'double_torus', name: 'Two-holed torus', model: 'An octagon with its sides glued', curvature: { kind: 'none' }, available: true, icon: '<path d="M8.400 3.500h7.200l5 5v7l-5 5H8.400l-5-5v-7Z" /><path d="M7 12c1.200 1.200 2.800 1.200 4 0M13 12c1.200 1.200 2.800 1.200 4 0" />' },
  { id: 'tropical', name: 'Tropical', model: 'A sum is a maximum', curvature: { kind: 'none' }, available: true, icon: '<path d="M3 13h8M11 13v8M11 13l8.500-8.500" /><path d="M3 8.500h3.500M6.500 8.500v12.500M6.500 8.500 11 4" opacity=".5" />' },
  { id: 'padic', name: 'p-adic', model: 'Close means the same last digits', curvature: { kind: 'none' }, available: true, icon: '<circle cx="12" cy="12" r="8.800" /><circle cx="12" cy="7.300" r="3" /><circle cx="7.900" cy="14.500" r="3" /><circle cx="16.100" cy="14.500" r="3" />' },
  { id: 'universe', name: 'Expanding universe', model: 'Space grows with time', curvature: { kind: 'none' }, available: true, icon: '<path d="M9.500 20.500c0-6-1-11-6-17M14.500 20.500c0-6 1-11 6-17M12 20.500v-17" /><ellipse cx="12" cy="20.500" rx="2.500" ry=".8" /><path d="M3.500 3.500c0 1.600 17 1.600 17 0" />' },
  { id: 'horizon', name: 'Event horizon', model: 'Space flows into a black hole', curvature: { kind: 'none' }, available: true, icon: '<path d="M9 3.500v17" stroke-dasharray="2 2" /><path d="M14 16l3-6.500 3 6.500M9 16l1-6.500 4 5M3.500 15l2-6 2 2" />' },
  { id: 'laguerre', name: 'Laguerre', model: 'Circles and lines with a direction', curvature: { kind: 'none' }, available: true, icon: '<circle cx="8.500" cy="13" r="5" /><circle cx="17.500" cy="9" r="3" /><path d="M8.500 8 6.800 6.600M8.500 8 6.900 9.400" /><path d="M3 19.500 21 15" opacity=".6" />' },
  { id: 'car', name: 'Car', model: 'No way goes sideways', curvature: { kind: 'none' }, available: true, icon: '<rect x="6" y="9" width="12" height="6" rx="2" transform="rotate(-20 12 12)" /><path d="M4 20.500c4 0 4-4 8-4.500" stroke-dasharray="2 2" />' },
  { id: 'origami', name: 'Origami', model: 'A sheet of paper', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<path d="M4 4h16v9.500L13.500 20H4Z" /><path d="M20 13.500h-6.500V20" /><path d="M4 12.500 12.500 4" stroke-dasharray="2 2.200" />' },
];

export const geometryOf = (id: string | undefined): GeometryInfo => GEOMETRIES.find((g) => g.id === id) ?? GEOMETRIES[0];

/** Whether the geometry is that plane at some curvature. */
export const bends = (id: string): boolean => id === 'euclidean' || id === 'hyperbolic' || id === 'spherical' || id === 'elliptic';
/** Whether it is that plane, or the flat one with another metric or with its sides glued. */
/** The nine Cayley–Klein planes, however they are kept: the K and Time sliders lead from each to every other. */
export const ofNine = (id: string): boolean => bends(id) || id === 'minkowski' || id === 'cayley_klein';
export const isPlane = (id: string): boolean => bends(id) || id === 'minkowski' || id === 'cayley_klein' || id === 'normed' || id === 'riemannian' || id === 'inversive' || id === 'torus' || id === 'mobius' || id === 'klein_bottle' || id === 'polyhedral' || id === 'finite' || id === 'origami' || id === 'affine' || id === 'moulton' || id === 'double_torus' || id === 'tropical' || id === 'padic' || id === 'universe' || id === 'horizon' || id === 'laguerre' || id === 'car';
/** Whether its lines are the straight lines of the picture and only its metric is its own: a Cayley–Klein chart, a normed plane or a Hilbert geometry. */
export const isChart = (id: string): boolean => id === 'cayley_klein' || id === 'normed' || id === 'hilbert';

/** The flat planes the slider offers at K = 0, and the Cayley–Klein plane that the 3×3 table reaches. */
export type PlaneId = 'euclidean' | 'minkowski' | 'cayley_klein' | 'normed' | 'riemannian' | 'inversive' | 'torus' | 'mobius' | 'klein_bottle' | 'polyhedral' | 'finite' | 'origami' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car';
/** The norm of a normed plane, as the document keeps it: ℓp with `q = 1/p`, the regular hexagon, or a drawn polygon. */
export interface GaugeInfo { kind: 'lp' | 'hexagon' | 'polygon'; q?: number; corners?: { x: number; y: number }[]; wind?: { x: number; y: number } }
/** The name of a norm, its formulas marked for KaTeX: `$\ell_1$ · Taxicab`, `$\ell_3$`, `Hexagonal norm`, `$\ell_2$ · wind`. */
export function gaugeName(gauge: GaugeInfo | undefined): string {
  if (gauge?.wind) return `${gaugeName({ ...gauge, wind: undefined }).split(' · ')[0]} · wind`;
  if (!gauge || gauge.kind === 'lp') {
    const q = gauge?.q ?? 0;
    if (q === 1) return '$\\ell_1$ · Taxicab';
    if (q === 0) return '$\\ell_\\infty$ · Chebyshev';
    if (q === .5) return '$\\ell_2$ · Euclidean';
    return `$\\ell_{${Number((1 / q).toPrecision(3))}}$`;
  }
  return gauge.kind === 'hexagon' ? 'Hexagonal norm' : 'Shaped norm';
}
/** The domains of a Hilbert geometry. In the disk it is the hyperbolic plane (its Klein disk), so that one is offered only to a
 * drawing that is in it already. */
export const DOMAINS: { kind: DomainKind; name: string }[] = [
  { kind: 'triangle', name: 'Triangle' },
  { kind: 'square', name: 'Square' },
  { kind: 'hexagon', name: 'Hexagon' },
  { kind: 'disk', name: 'Disk' },
];

/**
 * The nine Cayley–Klein planes: `k1` is the curvature K of distances (the columns), `k2` the kind of angle
 * (the rows: a turn, a Galilean shear, a Lorentz boost). `plane` is the geometry of the app that a cell
 * already was before the table, if any; the others are the `cayley_klein` geometry.
 */
export interface CkCell {
  k1: -1 | 0 | 1;
  k2: -1 | 0 | 1;
  name: string;
  /** A short label under the name. */
  tag: string;
  plane: 'hyperbolic' | 'euclidean' | 'spherical' | 'minkowski' | null;
  /** Said on arriving: what is different here. */
  says: string;
}
export const CK_ROWS: { k2: -1 | 0 | 1; name: string }[] = [
  { k2: 1, name: 'Rotation' },
  { k2: 0, name: 'Galilean' },
  { k2: -1, name: 'Boost' },
];
export const CK_CELLS: CkCell[] = [
  { k1: -1, k2: 1, name: 'Hyperbolic', tag: 'K < 0', plane: 'hyperbolic', says: 'lines are geodesics of negative curvature' },
  { k1: 0, k2: 1, name: 'Euclidean', tag: 'flat', plane: 'euclidean', says: 'the plane of school geometry' },
  { k1: 1, k2: 1, name: 'Sphere · elliptic', tag: 'K > 0', plane: 'spherical', says: 'every line closes up' },
  { k1: -1, k2: 0, name: 'Co-Minkowski', tag: 'expanding Newton–Hooke', plane: null, says: 'time is absolute and runs out at two lines of simultaneous events, the absolute' },
  { k1: 0, k2: 0, name: 'Galilean', tag: 'Newtonian', plane: null, says: 'time is absolute: two events can be simultaneous, and are then measured by their distance in space' },
  { k1: 1, k2: 0, name: 'Co-Euclidean', tag: 'oscillating Newton–Hooke', plane: null, says: 'time is absolute and closes up on itself' },
  { k1: -1, k2: -1, name: 'de Sitter', tag: 'relativistic, K < 0', plane: null, says: 'a time-like line is endless, a space-like line closes up' },
  { k1: 0, k2: -1, name: 'Minkowski', tag: 'relativistic', plane: 'minkowski', says: 'a circle is a hyperbola' },
  { k1: 1, k2: -1, name: 'Anti-de Sitter', tag: 'relativistic, K > 0', plane: null, says: 'time can loop: a time-like line closes up' },
];
/** The cell a signature is in, by the signs of its two numbers. */
export const cellOf = (k1: number, k2: number): CkCell => CK_CELLS.find((c) => c.k1 === Math.sign(k1) && c.k2 === Math.sign(k2)) ?? CK_CELLS[1];
/** The spaces of the Riemann entry. Some are surfaces of the Riemannian plane, some flat rectangles with sides glued, and the
 * torus is both: flat, or round as it stands in space. */
export type SpaceId = 'holes' | 'wormhole' | 'saddle' | 'wheel' | 'strings' | 'polyhedral' | 'torus' | 'mobius' | 'klein_bottle';
/** The geometries that are listed beside the table of the nine. */
export type EntryId = SpaceId | 'lp' | 'hexagonal' | 'hilbert' | 'projective' | 'inversive' | 'finite' | 'origami' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car';
export interface Entry { id: EntryId; name: string; says: string; icon: string }
/** They stand in folders, each for the larger geometry that they are cases of: the measure changes from place to place
 * (Riemann) or from one direction to another too (Finsler), it is one of space and time (Lorentz), only some directions are open (Sub-Riemannian), there is none, or the coordinates are numbers of another kind. In the
 * last folder it is the plane of Euclid, but something else draws the lines. In each part the ones nearest to Euclid come first. */
export const FOLDERS: { id: string; name: string; says: string; parts: { name: string; rows: Entry[] }[] }[] = [
  { id: 'riemann', name: 'Riemann', says: 'a ruler for each place', parts: [
    { name: 'Sides glued', rows: [
      { id: 'torus', name: 'Torus', says: 'Leave on one side, enter on the other', icon: geometryOf('torus').icon },
      { id: 'mobius', name: 'Möbius strip', says: 'Come back as your mirror image', icon: geometryOf('mobius').icon },
      { id: 'klein_bottle', name: 'Klein bottle', says: 'No inside and no outside', icon: geometryOf('klein_bottle').icon },
      { id: 'double_torus', name: 'Two-holed torus', says: 'An octagon with opposite sides glued', icon: geometryOf('double_torus').icon },
    ] },
    { name: 'With tips', rows: [
      { id: 'strings', name: 'Cosmic strings', says: 'Flat, with a wedge cut out', icon: '<path d="M18.500 6.500a8.500 8.500 0 1 0 0 11" /><path d="M18.500 6.500 12 12l6.500 5.500" stroke-dasharray="2 2.200" /><circle cx="12" cy="12" r="1.700" fill="currentColor" stroke="none" />' },
      { id: 'polyhedral', name: 'Polyhedra', says: 'A solid cut open and laid flat', icon: geometryOf('polyhedral').icon },
    ] },
    { name: 'Curved', rows: [
      { id: 'holes', name: 'Black holes', says: 'Masses that bend light', icon: geometryOf('riemannian').icon },
      { id: 'wormhole', name: 'Wormhole', says: 'Two planes joined at a neck', icon: '<ellipse cx="12" cy="4.500" rx="8.500" ry="2" /><path d="M3.500 4.500c5 3 5 12 0 15M20.500 4.500c-5 3-5 12 0 15" /><path d="M3.500 19.500c0 2.700 17 2.700 17 0" />' },
      { id: 'saddle', name: 'Saddle', says: 'Bent up one way and down the other', icon: '<path d="M3 7c3 7 5.500 9 9 9s6-2 9-9M3 7c4 2 5.500-2 9-2s5 4 9 2M12 5v11" />' },
      { id: 'wheel', name: 'Pottery', says: 'Turn your own surface on a wheel', icon: '<path d="M8 3.500h8M9 3.500c.3 3.500-4 5-4 10 0 4 2 7 4 7h6c2 0 4-3 4-7 0-5-4.300-6.500-4-10" /><path d="M5 13c3 1.800 11 1.800 14 0" />' },
    ] },
  ] },
  { id: 'finsler', name: 'Finsler', says: 'a ruler for each direction', parts: [
    { name: 'Alike everywhere', rows: [
      { id: 'lp', name: '$\\ell_p$', says: 'Taxicab, Euclid and all between', icon: '<path d="M12 3.500 20.500 12 12 20.500 3.500 12Z" /><circle cx="12" cy="12" r="8.500" opacity=".5" />' },
      { id: 'hexagonal', name: 'Shaped norm', says: 'Shape the unit circle by hand', icon: '<path d="M7.700 4.500h8.600L20.600 12l-4.300 7.500H7.700L3.400 12Z" /><circle cx="12" cy="12" r="1.500" fill="currentColor" stroke="none" />' },
    ] },
    { name: 'Different at each place', rows: [
      { id: 'hilbert', name: 'Hilbert', says: 'Endless inside a polygon', icon: geometryOf('hilbert').icon },
    ] },
  ] },
  { id: 'lorentz', name: 'Lorentz', says: 'space and time, for each place', parts: [
    { name: 'Spacetimes', rows: [
      { id: 'universe', name: 'Expanding universe', says: 'Galaxies at rest drift apart', icon: geometryOf('universe').icon },
      { id: 'horizon', name: 'Event horizon', says: 'Light cones tip over as you fall in', icon: geometryOf('horizon').icon },
    ] },
  ] },
  { id: 'subriemann', name: 'Sub-Riemannian', says: 'only some ways to go', parts: [
    { name: 'With a direction', rows: [
      { id: 'car', name: 'Car', says: 'You cannot park sideways', icon: geometryOf('car').icon },
    ] },
  ] },
  { id: 'unmeasured', name: 'Without lengths', says: 'what meets what', parts: [
    { name: 'Lines', rows: [
      { id: 'affine', name: 'Affine', says: 'No ruler, but still parallels', icon: geometryOf('affine').icon },
      { id: 'projective', name: 'Projective', says: 'Points and lines, no lengths', icon: geometryOf('projective').icon },
      { id: 'moulton', name: 'Moulton', says: 'Lines that bend at an axis', icon: geometryOf('moulton').icon },
    ] },
    { name: 'Circles', rows: [
      { id: 'inversive', name: 'Inversive', says: 'Circles, lines and Möbius maps', icon: geometryOf('inversive').icon },
      { id: 'laguerre', name: 'Laguerre', says: 'Circles and lines with a direction', icon: geometryOf('laguerre').icon },
    ] },
  ] },
  { id: 'numbers', name: 'Other numbers', says: 'for coordinates', parts: [
    { name: 'Numbers', rows: [
      { id: 'finite', name: 'Finite', says: 'Whole numbers mod a prime', icon: geometryOf('finite').icon },
      { id: 'tropical', name: 'Tropical', says: 'Adding is taking the larger', icon: geometryOf('tropical').icon },
      { id: 'padic', name: 'p-adic', says: 'Near means: the same last digits', icon: geometryOf('padic').icon },
    ] },
  ] },
  { id: 'constructions', name: 'Constructions', says: 'with other tools', parts: [
    { name: 'Constructions', rows: [
      { id: 'origami', name: 'Origami', says: 'What folding a sheet can construct', icon: geometryOf('origami').icon },
    ] },
  ] },
];
/** Which of them a document is in, if any. */
export const spaceOf = (family: string, surface?: PlaceKind | null): SpaceId | null =>
  family === 'riemannian' ? (surface === 'ring' ? 'torus' : surface ?? 'holes') : family === 'torus' || family === 'mobius' || family === 'klein_bottle' || family === 'polyhedral' ? family : null;

/** The entry of the list that a document is in; none for the nine planes of the table. */
export function entryOf(geometry: { family: string; surface?: { kind: SurfaceKind }; strings?: boolean; gauge?: GaugeInfo } | undefined): Entry | null {
  const family = geometry?.family ?? 'euclidean';
  const id = spaceOf(family, placeOf(geometry)) ?? (family === 'normed' ? ((geometry?.gauge?.kind ?? 'lp') === 'lp' ? 'lp' : 'hexagonal') : family);
  return FOLDERS.flatMap((folder) => folder.parts.flatMap((part) => part.rows)).find((row) => row.id === id) ?? null;
}

/** How a geometry is shown, so that the app asks here instead of naming geometries. */
export interface Traits {
  /** Whether the engine draws straight things as polylines in the flat view: a curved space, or a disk standing for one. */
  curved: (model: string) => boolean;
  /** The grid of the flat view: the square one, the one that bends with the curvature and turns with the model, rays of
   * light, the one that a module of its own tells, or none. */
  grid: 'square' | 'bent' | 'light' | 'own' | null;
  /** Whether there is a 3D view. */
  space?: false;
  /** Whether the surface is a rectangle with sides glued, shown with its copies round it. */
  glued?: true;
  /** Whether the plane is the net of a solid, which the 3D view folds up. */
  net?: true;
  /** Whether the plane has only the points of a lattice, whole numbers mod a prime. */
  finite?: true;
  /** Whether a plane with a module of its own ends at sides, which the engine tells (`sides`). */
  ends?: true;
  /** Whether the plane is a sheet of paper that is folded. */
  paper?: true;
  /** Whether the 3D view lays the figure on the surface itself (the torus and the strip). */
  sheet?: true;
  /** Whether the flat view has x and y axes. */
  axes: boolean;
  /** Whether the 3D view puts the figure on a sphere instead of being a room of solids. */
  globe: boolean;
  /** What the unit circle of the flat view means for a placed point, in the models where it is a limit. */
  edge: (model: string) => 'ideal' | 'horizon' | 'rim' | null;
  /** How far a duplicate is shifted in the document's own units; `null` is a fixed number of pixels. */
  step: number | null;
  /** Said on choosing the geometry. */
  welcome: string;
  /** Said on bringing the whole figure into view, for a curved model. */
  framed: (model: string) => string;
  /** Said on opening the 3D view of a globe. */
  inSpace: string;
}

export const TRAITS: Record<GeometryId, Traits> = {
  euclidean: {
    curved: () => false, grid: 'square', axes: true, globe: false, edge: () => null, step: null,
    welcome: 'Euclidean geometry (K = 0)', framed: () => '', inSpace: '',
  },
  hyperbolic: {
    curved: () => true, grid: 'bent', axes: false, globe: false, edge: () => 'ideal', step: 0.08,
    welcome: 'Hyperbolic geometry (K < 0) — lines are geodesics, the circle is infinitely far away',
    framed: (model) => (model === 'upper_half_plane' ? 'The half plane above its boundary' : 'The whole disk'),
    inSpace: '',
  },
  spherical: {
    curved: () => true, grid: 'bent', axes: false, globe: true, edge: () => null, step: 0.12,
    welcome: 'Spherical geometry (K > 0) — lines are great circles, the dashed circle is the equator',
    framed: (model) => (model === 'gnomonic' ? 'The middle of the northern hemisphere' : 'The northern hemisphere'),
    inSpace: 'The globe · drag to orbit · scroll to zoom · pick a tool to build on it, or drag a point',
  },
  elliptic: {
    curved: () => true, grid: 'bent', axes: false, globe: true, edge: (model) => (model === 'elliptic_disk' ? 'rim' : null), step: 0.12,
    welcome: 'Elliptic geometry (K > 0) — the sphere with opposite points counted as one: two points lie on one line, and what leaves over the rim comes back on the other side',
    framed: (model) => (model === 'gnomonic' ? 'The middle of the elliptic plane, seen from the centre of the sphere' : 'The whole elliptic plane'),
    inSpace: 'The hemisphere · its rim is glued to itself, opposite points are one · drag to orbit · pick a tool to build on it, or drag a point',
  },
  cayley_klein: {
    curved: () => true, grid: 'square', axes: true, globe: false, sheet: true, edge: () => null, step: null,
    welcome: 'A Cayley–Klein plane — its chart draws every line straight, its conformal model every angle true; the two sliders choose how distances curve and what an angle is',
    framed: () => '',
    inSpace: 'The quadric of the plane · each point of the chart is a pair of opposite points here, so every line is a closed curve, the time-like lines of anti-de Sitter too · drag to orbit · pick a tool to build on it, or drag a point',
  },
  minkowski: {
    curved: () => false, grid: 'square', axes: true, globe: false, sheet: true, edge: () => null, step: null,
    welcome: 'Minkowski spacetime — space runs across, time upwards: a circle is a hyperbola, an angle a rapidity, and light travels at 45°',
    framed: () => '',
    inSpace: 'Spacetime is flat, so its quadric is two flat sheets · each event is a pair of opposite points here · drag to orbit · pick a tool to build on it, or drag a point',
  },
  normed: {
    curved: () => true, grid: 'square', axes: true, globe: false, space: false, edge: () => null, step: null,
    welcome: 'A normed plane — the lines are straight, but a circle is a copy of the unit circle chosen below: a diamond for taxicab distance, a square for Chebyshev; there are no angles, and perpendicular means nearest',
    framed: () => '',
    inSpace: '',
  },
  hilbert: {
    curved: () => true, grid: 'light', axes: false, globe: false, space: false, edge: () => null, step: 0.05,
    welcome: 'Hilbert geometry — only the inside of the domain is there, and its edge is infinitely far: a distance is a cross-ratio along the chord',
    framed: () => 'The whole domain',
    inSpace: '',
  },
  riemannian: {
    curved: () => true, grid: 'light', axes: false, globe: false, space: false, edge: () => null, step: null,
    welcome: 'Among black holes — a line is a ray of light and a distance the time light takes: near a hole every ray bends, and on the bright ring it goes round for ever',
    framed: () => '',
    inSpace: '',
  },
  inversive: {
    curved: () => true, grid: 'light', axes: false, globe: true, edge: () => null, step: null,
    welcome: 'Inversive geometry — a line is a circle through the point at infinity, and what counts is angles and what touches what: slide Flow to carry the plane along a Möbius map',
    framed: () => '',
    inSpace: 'The Riemann sphere · infinity is its top, and light from there throws the flat picture · drag the ball to turn it and the picture changes with it · drag beside it to look around',
  },
  torus: {
    curved: () => true, grid: 'square', axes: false, globe: false, glued: true, sheet: true, edge: () => null, step: 0.4,
    welcome: 'The flat torus — the rectangle is the whole surface: what leaves one side comes back on the opposite one, and everything takes the shortest way round',
    framed: () => 'The rectangle that is the whole torus, with its copies round it',
    inSpace: 'The torus · this picture stretches the flat surface, so lengths are not kept · drag to orbit · pick a tool to build on it, or drag a point',
  },
  mobius: {
    curved: () => true, grid: 'square', axes: false, globe: false, glued: true, sheet: true, edge: () => null, step: 0.4,
    welcome: 'The Möbius strip — the left and right sides are one, turned over: going once across swaps top and bottom, and the other two sides are its single edge',
    framed: () => 'The rectangle that is the whole strip, with its copies to the sides',
    inSpace: 'The Möbius strip · this picture stretches the flat surface, so lengths are not kept · drag to orbit · pick a tool to build on it, or drag a point',
  },
  klein_bottle: {
    curved: () => true, grid: 'square', axes: false, globe: false, space: false, glued: true, edge: () => null, step: 0.4,
    welcome: 'The Klein bottle — top and bottom are glued straight, left and right turned over: there is no inside, and going once across swaps top and bottom',
    framed: () => 'The rectangle that is the whole bottle, with its copies round it',
    inSpace: '',
  },
  polyhedral: {
    curved: () => true, grid: null, axes: false, globe: false, net: true, sheet: true, edge: () => null, step: 0.4,
    welcome: 'The surface of a solid, cut open and laid flat — a line goes straight on over every edge: where the net ends it goes on from the edge that is glued there, and a segment takes the shortest way of all',
    framed: () => 'The whole net',
    inSpace: 'The solid · Fold lays it flat and folds it up, and changes no length on it · drag to orbit · pick a tool to build on it, or drag a point',
  },
  finite: {
    curved: () => true, grid: null, axes: false, globe: false, finite: true, sheet: true, edge: () => null, step: 1,
    welcome: 'A finite plane — whole numbers mod a prime, so these dots are all the points there are: a line that leaves the square comes back on the other side, and two lines that are not parallel meet exactly once',
    framed: () => 'The square with every point of the plane',
    inSpace: 'The same points on a torus: opposite sides of the square are one · this picture stretches it · drag to orbit · pick a tool to build on it, or drag a point',
  },
  double_torus: {
    curved: () => true, grid: 'own', axes: false, globe: false, sheet: true, ends: true, edge: () => null, step: 1,
    welcome: 'The two-holed torus — what leaves the octagon over one side comes back over the opposite one, and all eight corners are one point',
    framed: () => 'The whole surface', inSpace: 'The surface with two holes · this picture stretches it, so lengths are not kept · drag to orbit · pick a tool to build on it, or drag a point',
  },
  tropical: {
    curved: () => true, grid: 'square', axes: true, globe: false, sheet: true, edge: () => null, step: null,
    welcome: 'The tropical plane — the larger of two numbers takes the place of their sum: a line is three rays from one point, and two lines always meet once',
    framed: () => 'The whole figure', inSpace: 'The roof over the plane · its height is the largest term of the curve, and the curve is where two faces meet · drag to orbit · pick a tool to build on it, or drag a point',
  },
  padic: {
    curved: () => true, grid: 'own', axes: false, globe: false, sheet: true, ends: true, edge: () => null, step: null,
    welcome: 'The p-adic plane — two points are close when many of the last digits of their coordinates agree: the distance is read off from the smallest square that has both',
    framed: () => 'The whole plane', inSpace: 'The tree of digits · two points are as far apart as the branches go down to where they part · drag to orbit · pick a tool to build on it, or drag a point',
  },
  universe: {
    curved: () => true, grid: 'own', axes: true, globe: false, sheet: true, ends: true, edge: () => null, step: null,
    welcome: 'An expanding universe — time goes up, and galaxies stay where they are while space grows under them: so they drift apart, though none of them moves',
    framed: () => 'From the beginning to the last time that is shaped by hand', inSpace: 'The universe rolled up · time goes up, and round it is as large as space is then · drag to orbit · pick a tool to build on it, or drag a point',
  },
  horizon: {
    curved: () => true, grid: 'own', axes: false, globe: false, sheet: true, ends: true, edge: () => null, step: null,
    welcome: 'A black hole stands in the middle, and time goes up — space flows into it, and takes light and everything else along: past the dashed line nothing comes out again',
    framed: () => 'The hole and what is round it', inSpace: 'The hole with its horizon round it · light cones stand on every side and lean inwards · drag to orbit · pick a tool to build, or drag a point',
  },
  affine: {
    curved: () => false, grid: 'own', axes: true, globe: false, space: false, edge: () => null, step: null,
    welcome: 'Affine geometry — no lengths and no angles, but parallels, middles and ratios on a line: drag an arrow, and everything that means something stays',
    framed: () => '', inSpace: '',
  },
  moulton: {
    curved: () => true, grid: 'square', axes: true, globe: false, space: false, edge: () => null, step: null,
    welcome: 'The Moulton plane — a line that falls to the right changes its slope at the y-axis; two points still have one line, and yet Desargues’ theorem fails',
    framed: () => 'The whole figure', inSpace: '',
  },
  laguerre: {
    curved: () => true, grid: 'square', axes: true, globe: false, sheet: true, edge: () => null, step: null,
    welcome: 'The Laguerre plane — circles and lines go in a direction, and a point is a circle of radius 0: let all radii grow together, and what touches goes on touching',
    framed: () => 'The whole figure', inSpace: 'Every circle is a point over its middle, as high as its radius · a line is a plane at 45°, and what touches it lies in it · drag to orbit · pick a tool to build, or drag a point',
  },
  car: {
    curved: () => true, grid: 'square', axes: true, globe: false, sheet: true, edge: () => null, step: null,
    welcome: 'The plane of a car — every place has a direction too, and a car turns no more sharply than on its turning circle: so the shortest way to the place beside it is a long one',
    framed: () => 'The whole figure', inSpace: 'The direction is the height · a turn climbs or falls, and straight on is level · the top is the floor again · drag to orbit, or drag a car',
  },
  origami: {
    curved: () => false, grid: null, axes: false, globe: false, paper: true, sheet: true, edge: () => null, step: null,
    welcome: 'A sheet of paper — draw a crease across it, or bring a point or a side to where it is to land: every fold is a construction',
    framed: () => 'The whole sheet',
    inSpace: 'The sheet in space · it is folded as on the page · drag beside it to orbit',
  },
  projective: {
    curved: (model) => model === 'projective_disk', grid: null, axes: false, globe: true, edge: (model) => (model === 'projective_disk' ? 'horizon' : null), step: 0.25,
    welcome: 'Projective geometry — only incidence: lines join points, parallel lines meet on the rim, which is the line at infinity, and its opposite points are one · Chart and 3D show the same plane in other ways',
    framed: () => 'The whole projective plane',
    inSpace: 'The sphere model · the whole sphere is the plane, a point is a pair of opposite points, a line a great circle, the equator is the line at infinity · drag to orbit',
  },
};

/** The curved surfaces of the Riemannian plane, besides the plane of the black holes. */
export type SurfaceKind = 'wormhole' | 'saddle' | 'ring' | 'wheel';
/** What a Riemannian document is, where it is not the plane of the black holes: a surface, or the plane of the cosmic strings. */
export type PlaceKind = SurfaceKind | 'strings';
export const placeOf = (geometry: { surface?: { kind: SurfaceKind }; strings?: boolean } | undefined): PlaceKind | null =>
  geometry?.surface?.kind ?? (geometry?.strings ? 'strings' : null);
export interface CurvedSurface {
  id: SurfaceKind;
  name: string;
  /** What its slider changes, the letter for it, the sizes there are and the one it opens with. */
  of: string;
  sign: string;
  min: number;
  max: number;
  start: number;
  marks: [number, string][];
  /** Said of a size. */
  says: (size: number) => string;
  welcome: string;
  framed: string;
  inSpace: string;
}
export const CURVED_SURFACES: CurvedSurface[] = [
  {
    id: 'wormhole', name: 'Wormhole', of: 'Radius of the neck', sign: 'a', min: 0, max: 3, start: 1.5, marks: [[0, 'flat'], [1.5, 'neck'], [3, 'wide']],
    says: (a) => (a === 0 ? 'No neck: the flat plane' : `The shortest way round the neck is ${(4 * Math.PI * a).toFixed(1)} long`),
    welcome: 'A wormhole — two planes joined at a neck, the bright ring: what lies inside it is the whole other plane, and a line through it comes out there',
    framed: '', inSpace: 'The wormhole · drag to orbit · Twist makes it a spiral staircase and keeps every length · build on it',
  },
  {
    id: 'saddle', name: 'Saddle', of: 'Depth of the saddle', sign: 's', min: 0, max: .5, start: .25, marks: [[0, 'flat'], [.25, 'saddle'], [.5, 'deep']],
    says: (s) => (s === 0 ? 'No bend: the flat plane' : `Curvature ${(-4 * s * s).toFixed(2)} in the middle, and less and less farther out`),
    welcome: 'On a saddle — curved the most in the middle and flatter farther out: lines that start side by side drift apart, and a triangle has less than 180°',
    framed: '', inSpace: 'The saddle · drag to orbit · it dissolves where it would pass through itself · build on it, or drag a point',
  },
  {
    id: 'ring', name: 'Torus', of: 'Thickness of the tube', sign: '\\rho', min: .2, max: .8, start: .55, marks: [[.2, 'thin'], [.5, 'half'], [.8, 'fat']],
    says: (part) => `The tube is ${part.toFixed(2)} as wide as the circle it runs along`,
    welcome: 'The round torus — curved like a ball outside and like a saddle inside: the rectangle is the whole surface, and what leaves one side comes back on the opposite one',
    framed: 'The rectangle that is the whole torus', inSpace: 'The round torus · here every length is true, unlike on the flat one · drag to orbit · build on it, or drag a point',
  },
  {
    id: 'wheel', name: 'Potter’s wheel', of: 'How far the outline is turned up from the flat plane', sign: '\\theta', min: 0, max: 1, start: 1, marks: [[0, 'flat'], [.5, 'half'], [1, 'turned']],
    says: (part) => (part === 0 ? 'Rolled out: the flat plane' : part === 1 ? 'The surface as its outline says' : `The outline leans ${Math.round(100 * part)}% of its way`),
    welcome: 'On the potter’s wheel — drag the outline below, and the surface it makes as it turns is the plane you draw on: over a bulge lines come together, at a neck they drift apart',
    framed: '', inSpace: 'The potter’s wheel · drag a dot on its rim to shape it · drag to orbit · build on it, or drag a point',
  },
];
/** The outlines to begin with. */
export const OUTLINES: { id: string; name: string }[] = [
  { id: 'cone', name: 'Cone' }, { id: 'bowl', name: 'Bowl' }, { id: 'bell', name: 'Bell' }, { id: 'vase', name: 'Vase' }, { id: 'horn', name: 'Horn' },
];
/** The solids whose surface can be the plane, and what is said of each. */
export const SOLIDS: { kind: PolyhedronKind; name: string; says: string }[] = [
  { kind: 'box', name: 'Box', says: 'A box: at each of its eight corners a quarter of the full turn is missing' },
  { kind: 'prism', name: 'Prism', says: 'A prism of two triangles and three squares: at each of its six corners a third of the full turn is missing' },
  { kind: 'pyramid', name: 'Pyramid', says: 'A pyramid of a square and four triangles: a third of the full turn is missing at its apex, and 150° at each corner of its base' },
  { kind: 'tetrahedron', name: 'Tetrahedron', says: 'The regular tetrahedron: at each corner half of the full turn is missing, and a line never crosses itself' },
  { kind: 'octahedron', name: 'Octahedron', says: 'The regular octahedron: at each of its six corners a third of the full turn is missing' },
  { kind: 'dodecahedron', name: 'Dodecahedron', says: 'The regular dodecahedron: at each of its twenty corners a tenth of the full turn is missing, and a line can leave a corner and come back to it past no other' },
  { kind: 'icosahedron', name: 'Icosahedron', says: 'The regular icosahedron: at each of its twelve corners a sixth of the full turn is missing' },
  { kind: 'cuboctahedron', name: 'Cuboctahedron', says: 'A cube with its corners cut off as far as the middles of its edges: at each of the twelve corners a sixth of the full turn is missing' },
  { kind: 'truncated_octahedron', name: 'Truncated octahedron', says: 'An octahedron without its tips, with which space can be filled: at each of its 24 corners a twelfth of the full turn is missing' },
];
/** The primes a finite plane can have. */
export const PRIMES = [3, 5, 7, 11, 13, 17, 19, 23];
/** What there is in the plane of the numbers mod `p`. */
export const finiteSays = (p: number): string =>
  `$${p * p}$ points, $${p}$ on every line and $${p % 4 === 1 ? p - 1 : p + 1}$ on a circle${p % 4 === 1 ? ' · two directions here are perpendicular to themselves' : ''}`;
/** The least and the greatest edge of a box. */
export const BOX_EDGES: [number, number] = [0.5, 6];
export const surfaceNamed = (id: SurfaceKind): CurvedSurface => CURVED_SURFACES.find((s) => s.id === id)!;
/** Nearly the flat plane is the flat plane. */
export const snapSize = (surface: CurvedSurface, size: number): number => (surface.min === 0 && size <= surface.max * .015 ? 0 : size);

const { space: _none, ...RIEMANNIAN } = TRAITS.riemannian;
const PLACE_TRAITS = {
  strings: {
    ...TRAITS.riemannian,
    welcome: 'Among cosmic strings — the plane is flat everywhere, but round each string a part of the full turn is missing: light that goes by on both sides meets behind it, and what stands there is seen twice',
  },
  ...Object.fromEntries(CURVED_SURFACES.map((s) => [s.id, {
    ...RIEMANNIAN, sheet: true, ...(s.id === 'ring' ? { glued: true } : {}), welcome: s.welcome, framed: () => s.framed, inSpace: s.inSpace,
  }])),
} as unknown as Record<PlaceKind, Traits>;
/** What is particular to a geometry, or to one of the places of the Riemannian one. */
export const traitsOf = (id: string | undefined, place?: PlaceKind | null): Traits => (place ? PLACE_TRAITS[place] : TRAITS[geometryOf(id).id]);

/**
 * Which tools mean something in which geometry. Every rail is the one of the Euclidean plane, less what has no
 * meaning there (`WITHOUT`, with the reason) and more what only it has (`ONLY_IN`), so that what is shared always
 * stands where it stood. A tool is taken off `WITHOUT` only once the engine has its construction and tests for it;
 * the 2D/3D split is a view matter, handled by the dock.
 */
/** The room of solids belongs to the flat space, and to the hyperbolic one, which the dock looks after itself. */
const ROOM = [
  'plane', 'perp_plane', 'parallel_plane', 'tangent_line', 'cube', 'tetrahedron', 'octahedron', 'dodecahedron', 'icosahedron', 'cuboctahedron', 'truncated_octahedron', 'prism', 'pyramid', 'hull', 'cylinder', 'solid_cone', 'frustum', 'revolution',
  'cone', 'tilted_plane', 'dandelin', 'measure_volume',
];
/** A formula is written in the coordinates of the flat plane, and so is a family of lines swept by one. */
const FORMULAS = ['function', 'graph_area', 'region_corners', 'envelope'];
/** Arrows add up only where one can be carried to the tip of another in one way. */
const ARROWS = ['vector_sum', 'vector_chain', 'vector_multiple', 'vector_projection', 'measure_dot'];
/** An inverse point, a pole and its polar are read off the conics of the flat plane; elsewhere the circle has its own. */
const POLARITY = ['inversion', 'conic_pole', 'conic_polar', 'quadrangle'];
/** The solver keeps these only where it has the distance and the angle of the plane in closed form. */
const HELD = [
  'constrain_fixed', 'constrain_horizontal', 'constrain_vertical', 'constrain_distance', 'constrain_parallel', 'constrain_perpendicular', 'constrain_equal',
  'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola', 'constrain_on_conic',
];
/** Horizontal, vertical and parallel are words of the flat plane. */
const AXIAL = ['constrain_horizontal', 'constrain_vertical', 'constrain_parallel', 'constrain_on_conic', 'measure_slope', 'regular_polygon'];
const CENTRES = ['centroid', 'circumcentre', 'incentre', 'orthocentre'];
const CONICS = ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'tangent_at', 'locus'];
const MOTIONS = ['reflect', 'reflect_point', 'rotate', 'translate', 'dilate'];
const ANGLES = ['angle_bisector', 'angle_size', 'angle_lines', 'regular_polygon', 'regular_polygon_center'];
const EVERYWHERE = [...ROOM, ...FORMULAS, ...ARROWS];
/** Where nothing carries an angle or a shape from one place to another. */
const UNEVEN = [
  ...EVERYWHERE, ...POLARITY, ...HELD, ...CENTRES, ...CONICS, ...MOTIONS, ...ANGLES,
  'vector', 'parallel', 'perpendicular_bisector', 'tangent', 'circle_three', 'semicircle', 'arc', 'sector', 'measure_slope',
];
const less = (from: string[], ...kept: string[]): string[] => from.filter((id) => !kept.includes(id));
const GLUED = [
  // No conic closes up round a surface, and a slope changes its sign where one is turned over.
  ...EVERYWHERE, ...POLARITY, ...CENTRES, ...less(CONICS, 'tangent_at', 'locus'), 'measure_slope', 'regular_polygon', 'regular_polygon_center',
  'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola', 'constrain_on_conic',
];
/** Where less is left than is taken away: all the tools there are. */
const HAS = {
  // What every slanted view of a figure keeps: lines, parallels, middles, conics as such, and sums of arrows.
  affine: new Set([
    'select', 'point', 'point_on', 'intersection', 'midpoint', 'center', 'centroid', 'line', 'segment', 'ray', 'median', 'parallel', 'vector', 'vector_sum', 'vector_chain', 'vector_multiple',
    'polygon', 'quadrangle', 'conic_five', 'conic_polar', 'conic_pole', 'tangent_at', 'locus', 'reflect_point', 'translate', 'dilate', 'text',
  ]),
  // Lengths and angles as on any surface, but no conics, and nothing that carries a figure about.
  double_torus: new Set([
    'select', 'point', 'point_on', 'intersection', 'midpoint', 'center', 'foot', 'line', 'segment', 'ray', 'median', 'perpendicular', 'perpendicular_bisector', 'angle_bisector', 'circle', 'circle_radius', 'compass',
    'polygon', 'angle', 'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'text',
  ]),
  // Two points and a line, two lines and a point, five points and a conic: always one, and nothing is measured.
  tropical: new Set(['select', 'point', 'point_on', 'intersection', 'line', 'segment', 'polygon', 'conic_five', 'text']),
  // No order, so nothing has two ends; a distance is one over a power of p.
  padic: new Set(['select', 'point', 'point_on', 'intersection', 'midpoint', 'foot', 'line', 'parallel', 'perpendicular', 'circle', 'measure_distance', 'measure_radius', 'text']),
  // One direction of space and time: what falls freely, light, and what two clocks see of each other.
  universe: new Set(['select', 'point', 'point_on', 'intersection', 'midpoint', 'line', 'segment', 'ray', 'measure_distance', 'measure_length', 'text']),
  // Places with a direction, and the ways between them.
  car: new Set(['select', 'point', 'point_on', 'measure_length', 'text']),
  horizon: new Set(['select', 'point', 'point_on', 'intersection', 'midpoint', 'line', 'segment', 'ray', 'measure_distance', 'measure_length', 'text']),
  // Which points are on which lines, which lines are parallel, and what lies between two points.
  moulton: new Set(['select', 'point', 'point_on', 'intersection', 'line', 'segment', 'ray', 'parallel', 'polygon', 'text']),
  // What touches what; a piece of a line touches nothing, and no length stays when all radii grow.
  laguerre: new Set(['select', 'point', 'point_on', 'intersection', 'center', 'line', 'parallel', 'circle', 'text']),
} satisfies Partial<Record<GeometryId, ReadonlySet<string>>>;
const WITHOUT: Record<Exclude<GeometryId, keyof typeof HAS>, ReadonlySet<string>> = {
  euclidean: new Set(),
  // Many lines miss a given one, and no figure has a larger copy of itself.
  hyperbolic: new Set([...EVERYWHERE, ...POLARITY, ...AXIAL, 'parallel', 'dilate']),
  // No two lines miss each other, there are two feet of every perpendicular, and no larger copies.
  spherical: new Set([...EVERYWHERE, ...POLARITY, ...AXIAL, 'parallel', 'dilate', 'foot']),
  // A line closes on itself and has no sides, so there is no ray, half circle or way to carry a figure.
  elliptic: new Set([...EVERYWHERE, ...POLARITY, ...AXIAL, 'parallel', 'dilate', 'ray', 'vector', 'semicircle', 'translate']),
  // A boost takes the place of the turn. A length may be a time, so none is given or added round a figure.
  minkowski: new Set([
    ...EVERYWHERE, ...POLARITY, ...HELD, ...CENTRES, 'segment_length', 'tangent', 'angle_size', 'circle_radius', 'semicircle', 'arc', 'sector', 'parabola', 'locus',
    'regular_polygon', 'regular_polygon_center', 'measure_perimeter', 'measure_slope', 'rotate',
  ]),
  // What all nine planes have. In some a length is a time or nothing at all, so none is given or added round a figure.
  cayley_klein: new Set([
    ...EVERYWHERE, ...POLARITY, ...HELD, ...CENTRES, 'segment_length', 'vector', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'angle_size', 'circle_three',
    'circle_radius', 'compass', 'semicircle', 'parabola', 'tangent_at', 'locus', 'regular_polygon', 'regular_polygon_center', 'measure_perimeter', 'measure_slope', 'reflect_point', 'dilate',
  ]),
  // A norm gives lengths and no angle; every translation, half turn and scaling keeps it.
  normed: new Set([
    ...EVERYWHERE, ...POLARITY, ...HELD, ...CENTRES, ...CONICS, ...ANGLES, 'angle', 'reflect', 'rotate', 'vector', 'tangent', 'circle_three', 'semicircle', 'arc', 'sector',
  ]),
  // Distance only: no angle and no area, and the domain has no motions in general.
  hilbert: new Set([...UNEVEN, 'perpendicular', 'foot', 'angle', 'measure_area']),
  // Angles and lengths, but every place is curved in its own way.
  riemannian: new Set(UNEVEN),
  // Circles and angles only: a map of this plane changes every length and every centre.
  inversive: new Set([
    ...less(UNEVEN, 'circle_three', 'angle_lines'), 'midpoint', 'center', 'foot', 'segment_length', 'median', 'perpendicular', 'circle_radius', 'compass',
    'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  ]),
  // Lengths and angles, but the corners keep a figure from being carried about.
  polyhedral: new Set([...UNEVEN, 'polygon', 'measure_perimeter']),
  // No point is between two others, so nothing has two ends, a size or an angle; what can be worked out mod a prime is left.
  finite: new Set([
    ...less(UNEVEN, 'parallel', 'conic_five', 'quadrangle'), 'center', 'segment', 'segment_length', 'ray', 'median', 'circle_radius', 'compass', 'polygon', 'angle',
    'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  ]),
  // Every line here is a crease, and the seven folds make them all; nothing is held in place, and there are no coordinates to write a
  // formula in. What a fold does or shows by itself is left to it: bisectors, feet, middles of figures, figures carried about.
  origami: new Set([
    ...ROOM, ...less(FORMULAS, 'envelope'), ...ARROWS, ...POLARITY, ...HELD, ...CENTRES, ...MOTIONS, 'line', 'vector', 'perpendicular', 'parallel', 'perpendicular_bisector', 'angle_bisector', 'tangent',
    'center', 'foot', 'segment_length', 'median', 'circle_three', 'compass', 'semicircle', 'arc', 'sector', 'conic_five', 'tangent_at', 'regular_polygon', 'regular_polygon_center',
    'measure_length', 'measure_perimeter', 'measure_radius',
  ]),
  torus: new Set(GLUED),
  mobius: new Set(GLUED),
  klein_bottle: new Set(GLUED),
  // Which points are on which lines, and nothing else: no order, length, angle or circle.
  projective: new Set([
    ...less(UNEVEN, 'conic_pole', 'conic_polar', 'quadrangle', 'conic_five'), 'midpoint', 'center', 'foot', 'segment', 'segment_length', 'ray', 'median',
    'perpendicular', 'circle', 'circle_radius', 'compass', 'polygon', 'angle', 'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'text',
  ]),
};
/** Where there are regions of nearest places. */
const NEAREST: GeometryId[] = ['euclidean', 'hyperbolic', 'spherical', 'normed', 'hilbert'];
/** Tools that only some geometries have; in their families they stand after those of the Euclidean plane, unless it has them too. */
const ONLY_IN: Record<string, GeometryId[]> = {
  antipode: ['spherical'], pole: ['spherical', 'elliptic'], polar: ['spherical', 'elliptic'], centre_on: ['spherical'],
  limiting_parallel: ['hyperbolic', 'cayley_klein'], common_perpendicular: ['hyperbolic'], horocycle: ['hyperbolic'], hypercycle: ['hyperbolic'], measure_parallel_angle: ['hyperbolic'],
  measure_turn: ['hyperbolic', 'spherical', 'riemannian'],
  nearest_regions: NEAREST, neighbours: NEAREST,
  light_cone: ['minkowski', 'universe', 'horizon'], boost: ['minkowski'], galaxy: ['universe'], particle_horizon: ['universe'], event_horizon: ['universe'], signals: ['universe', 'horizon'], faller: ['horizon'], hovering: ['horizon'],
  car: ['car'], drive: ['car'], in_reach: ['car'],
  hole: ['riemannian'], string: ['riemannian'], beam: ['riemannian'],
  infinity: ['inversive'], orthogonal: ['inversive'], apollonius: ['inversive'], steiner: ['inversive'], gasket: ['inversive'], limit_set: ['inversive'], cross_ratio: ['inversive'], invert: ['inversive'],
  mobius_map: ['inversive'], flow: ['inversive'],
  infinity_point: ['projective'], conic_tangents: ['projective'], harmonic: ['projective'], projective_map: ['projective'], perspectivity: ['projective'], involution: ['projective'], measure_cross_ratio: ['projective'],
  measure_quadrance: ['finite'],
  turn_round: ['laguerre'], touching_circle: ['laguerre'], common_tangents: ['laguerre'],
  tropical_conic: ['tropical'], tropical_cubic: ['tropical'], padic_triangle: ['padic'],
  measure_ratio: ['affine'], measure_compare: ['affine'], affine_map: ['affine'], steiner_ellipse: ['affine'],
  fold: ['origami'], fold_2: ['origami'], fold_3: ['origami'], fold_4: ['origami'], fold_5: ['origami'], fold_6: ['origami'], fold_7: ['origami'], lands: ['origami'], mark: ['origami'], vertex_check: ['origami'], repeat: ['origami'], cut: ['origami'],
};
/** Whether a tool is one the Euclidean plane does not have. */
export const isExtra = (tool: string): boolean => tool in ONLY_IN && !ONLY_IN[tool].includes('euclidean');
export const toolAvailable = (geometry: string | undefined, tool: string, place?: PlaceKind | null): boolean => {
  if (tool === 'hole' && place || tool === 'string' && place !== 'strings') return false;
  const { id } = geometryOf(geometry);
  return ONLY_IN[tool]?.includes(id) ?? (id in HAS ? HAS[id as keyof typeof HAS].has(tool) : !WITHOUT[id as keyof typeof WITHOUT].has(tool));
};

/** Within this many screen pixels of the boundary circle a point snaps onto it and becomes a point at infinity. */
export const IDEAL_SNAP_PX = 9;
/** Farther than this outside the boundary circle a click is not on the hyperbolic plane at all. */
export const OUTSIDE_DISK_PX = 24;

/**
 * Where a click or drag at `(x, y)` puts a point in the Poincaré disk: where it is, or exactly on the
 * boundary circle (an ideal point, at infinity) when it is within `IDEAL_SNAP_PX` of it; `null` when it is
 * too far outside the disk to mean anything. The snap is in pixels, so zooming in lets points get closer
 * to the edge without becoming ideal.
 */
export function placeInDisk(x: number, y: number, pixelsPerUnit: number): { x: number; y: number; ideal: boolean } | null {
  const r = Math.hypot(x, y);
  if (r > 1 + OUTSIDE_DISK_PX / pixelsPerUnit) return null;
  const snap = Math.min(IDEAL_SNAP_PX / pixelsPerUnit, 0.5);
  if (r >= 1 - snap) return { x: x / r, y: y / r, ideal: true };
  return { x, y, ideal: false };
}

/**
 * Where a click or drag at `(x, y)` of the model shown puts a point of the hyperbolic plane: `placeInDisk` for
 * the disks, and the same rules about the axis, which is the boundary of the half plane.
 */
export function placeInPlane(model: string, x: number, y: number, pixelsPerUnit: number): { x: number; y: number; ideal: boolean } | null {
  if (model !== 'upper_half_plane') return placeInDisk(x, y, pixelsPerUnit);
  if (y < -OUTSIDE_DISK_PX / pixelsPerUnit) return null;
  if (y <= IDEAL_SNAP_PX / pixelsPerUnit) return { x, y: 0, ideal: true };
  return { x, y, ideal: false };
}

/** Models that draw positions elsewhere than where the document keeps them. */
export const movesPoints = (model: string): boolean => model === 'klein_disk' || model === 'upper_half_plane' || model === 'gnomonic';

/**
 * The view that shows a model: the pan in world units from the middle of the screen, and the zoom as a share of
 * the smaller side of the canvas per world unit.
 */
export function modelFrame(model: string): { x: number; y: number; share: number } {
  if (model === 'upper_half_plane') return { x: 0, y: 1.6, share: .22 };
  // The rectangle of a glued surface is 12 wide, and it is all there is to see.
  if (model === 'flat_torus' || model === 'mobius_strip' || model === 'flat_klein_bottle') return { x: 0, y: 0, share: .08 };
  if (model === 'sphere' || model === 'gnomonic') return { x: 0, y: 0, share: .2 };
  if (model === 'hilbert_domain') return { x: 0, y: 0, share: .4 };
  return { x: 0, y: 0, share: .42 };
}

/** A way of drawing one geometry. The document is the same in each; only the picture differs. */
export interface ModelInfo {
  /** The name the engine knows it by. */
  id: string;
  name: string;
  /** What it keeps and what it bends, in a few words. */
  note: string;
}

export const MODELS: Partial<Record<GeometryId, ModelInfo[]>> = {
  hyperbolic: [
    { id: 'poincare_disk', name: 'Poincaré', note: 'true angles' },
    { id: 'klein_disk', name: 'Klein', note: 'straight lines' },
    { id: 'upper_half_plane', name: 'Half-plane', note: 'true angles' },
  ],
  spherical: [
    { id: 'sphere', name: 'Stereographic', note: 'true angles' },
    { id: 'gnomonic', name: 'Gnomonic', note: 'straight lines' },
  ],
  elliptic: [
    { id: 'elliptic_disk', name: 'Disk', note: 'true angles' },
    { id: 'gnomonic', name: 'Gnomonic', note: 'straight lines' },
  ],
  cayley_klein: [
    { id: 'cayley_klein_chart', name: 'Chart', note: 'straight lines' },
    { id: 'cayley_klein_conformal', name: 'Conformal', note: 'true angles' },
  ],
};

export const modelOf = (id: string): ModelInfo => Object.values(MODELS).flat().find((m) => m.id === id) ?? { id, name: id, note: '' };
/** The model after `id` among those of the geometry, going round. */
export function nextModel(geometry: string, id: string): ModelInfo {
  const models = MODELS[geometryOf(geometry).id] ?? [];
  return models[(models.findIndex((m) => m.id === id) + 1) % models.length] ?? modelOf(id);
}

/** What the 3D view of a hyperbolic document shows: the space itself (`ball`, also the engine's name for the plane as
 *  it is kept, used outside the 3D view), or the plane on a surface. */
export type SurfaceId = 'ball' | 'hemisphere' | 'hyperboloid' | 'pseudosphere';

/** The models of the plane the 3D view offers, then hyperbolic space, which the menu sets apart. */
export const SURFACES: { id: SurfaceId; name: string; note: string }[] = [
  { id: 'hemisphere', name: 'Hemisphere', note: 'lines are upright half circles' },
  { id: 'hyperboloid', name: 'Hyperboloid', note: 'the plane in space-time' },
  { id: 'pseudosphere', name: 'Pseudosphere', note: 'part of the plane, curved as it is' },
  { id: 'ball', name: '3D space', note: 'hyperbolic space in the Poincaré ball' },
];

/** What the 3D view of a spherical document shows: the globe, or the space whose planes are such globes. */
export type SphereId = 'globe' | 'space';
export const SPHERES: { id: SphereId; name: string; note: string }[] = [
  { id: 'globe', name: 'Globe', note: 'the plane as it is, a ball seen from outside' },
  { id: 'space', name: '3D space', note: 'the 3-sphere: every straight line closes up' },
];

export const surfaceOf = (id: SurfaceId) => SURFACES.find((s) => s.id === id) ?? SURFACES[0];

/** −1, 0, +1, −0.25 … with a true minus sign. */
export function formatK(k: number): string {
  const text = Number.isInteger(k) ? String(Math.abs(k)) : String(Math.abs(Number(k.toPrecision(4))));
  return k < 0 ? `−${text}` : k > 0 ? `+${text}` : '0';
}

/** `K = −1`, or `null` for a geometry without curvature. */
export function curvatureLabel(info: GeometryInfo, documentK?: number): string | null {
  if (info.curvature.kind === 'none') return null;
  return `K = ${formatK(documentK ?? info.curvature.k)}`;
}

/** The masses of the slider: what a new hole gets, and the heaviest offered. */
export const NEW_MASS = .6, SLIDER_MASS = 2;
/** Nearly no mass is none. */
export const snapMass = (m: number) => (m <= .03 ? 0 : m);
/** The same for cosmic strings: the part of a full turn that is missing round one, and the most of it round all together. */
export const NEW_PART = .125, SLIDER_PART = .5, MOST_PARTS = .95;
export const snapPart = (part: number) => (part <= .008 ? 0 : part);
/** The part of a turn in degrees. */
export const degreesOf = (part: number): string => `${Math.round(part * 360)}°`;
/** Nearly flat is flat. */
export const snapK = (k: number) => (Math.abs(k) <= .04 ? 0 : k);
/** Nearly Newtonian is Newtonian, and nearly at the end of the slider is there. */
export const snapT = (t: number) => (Math.abs(t) <= .04 ? 0 : t >= .97 ? 1 : t);
