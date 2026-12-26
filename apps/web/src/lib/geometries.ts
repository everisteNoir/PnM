/**
 * The geometries the app knows about, in one table, so the geometry picker is data-driven.
 * Curvature is described, never hard-coded in the UI: a family either has a fixed curvature, one the
 * person can change (the Euclidean, hyperbolic, spherical and elliptic planes, which bend into one
 * another), or none at all (projective geometry is not a curvature). The picker reads `K` from the
 * document (`geometry.curvature`) and falls back to the family's own value.
 */
export type GeometryId = 'euclidean' | 'hyperbolic' | 'spherical' | 'elliptic' | 'minkowski' | 'cayley_klein' | 'normed' | 'hilbert' | 'riemannian' | 'inversive' | 'projective' | 'torus' | 'mobius' | 'klein_bottle';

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
  { id: 'riemannian', name: 'Riemann', model: 'Black holes, glued surfaces', curvature: { kind: 'none' }, available: true, icon: '<circle cx="12" cy="12" r="3" fill="currentColor" stroke="none" /><circle cx="12" cy="12" r="5.4" /><path d="M2 5.5c5 0 7-2 10-2s6 2 10 2M2 18.500c5 0 7 2 10 2s6-2 10-2" />' },
  { id: 'inversive', name: 'Inversive', model: 'Circles, lines and Möbius maps', curvature: { kind: 'none' }, available: true, icon: '<circle cx="12" cy="12" r="9" /><circle cx="7.7" cy="12" r="4.7" /><circle cx="16.7" cy="12" r="4.3" /><circle cx="12.6" cy="5.600" r="2.6" /><circle cx="12.6" cy="18.400" r="2.6" />' },
  { id: 'projective', name: 'Projective', model: 'Incidence geometry', curvature: { kind: 'none' }, available: true, icon: '<path d="M3 20 12 4l9 16M7.5 12h9M3 20h18" />' },
];

export const geometryOf = (id: string | undefined): GeometryInfo => GEOMETRIES.find((g) => g.id === id) ?? GEOMETRIES[0];

/** Whether the geometry is that plane at some curvature. */
export const bends = (id: string): boolean => id === 'euclidean' || id === 'hyperbolic' || id === 'spherical' || id === 'elliptic';
/** Whether it is that plane, or the flat one with another metric or with its sides glued. */
/** The nine Cayley–Klein planes, however they are kept: the K and Time sliders lead from each to every other. */
export const ofNine = (id: string): boolean => bends(id) || id === 'minkowski' || id === 'cayley_klein';
export const isPlane = (id: string): boolean => bends(id) || id === 'minkowski' || id === 'cayley_klein' || id === 'normed' || id === 'riemannian' || id === 'inversive' || id === 'torus' || id === 'mobius' || id === 'klein_bottle';
/** Whether its lines are the straight lines of the picture and only its metric is its own: a Cayley–Klein chart, a normed plane or a Hilbert geometry. */
export const isChart = (id: string): boolean => id === 'cayley_klein' || id === 'normed' || id === 'hilbert';

/** What the menu lists besides the plane: the rest of the plane's forms are reached from the plane itself. */
export const MENU: GeometryInfo[] = GEOMETRIES.filter((g) => g.id === 'riemannian' || g.id === 'inversive' || (!isPlane(g.id) && g.id !== 'hilbert'));
/** What it lists under More, after the normed planes. */
export const MORE: GeometryInfo[] = GEOMETRIES.filter((g) => g.id === 'hilbert');
/** The flat planes the slider offers at K = 0, and the Cayley–Klein plane that the 3×3 table reaches. */
export type PlaneId = 'euclidean' | 'minkowski' | 'cayley_klein' | 'normed' | 'riemannian' | 'inversive' | 'torus' | 'mobius' | 'klein_bottle';
/** The norm of a normed plane, as the document keeps it: ℓp with `q = 1/p`, the regular hexagon, or a drawn polygon. */
export interface GaugeInfo { kind: 'lp' | 'hexagon' | 'polygon'; q?: number; corners?: { x: number; y: number }[] }
/** Planes with a norm that does not come from a quadratic form, so not Cayley–Klein planes. */
export const NORMED: { name: string; tag: string; kind: GaugeInfo['kind']; q?: number }[] = [
  { name: '$\\ell_p$', tag: '$p$ from $1$ to $\\infty$', kind: 'lp', q: 1 },
  { name: 'Hexagonal', tag: 'a Radon plane', kind: 'hexagon' },
  { name: 'Drawn', tag: 'the selected polygon', kind: 'polygon' },
];
/** The name of a norm, its formulas marked for KaTeX: `$\ell_1$ · Taxicab`, `$\ell_3$`, `Hexagonal norm`. */
export function gaugeName(gauge: GaugeInfo | undefined): string {
  if (!gauge || gauge.kind === 'lp') {
    const q = gauge?.q ?? 0;
    if (q === 1) return '$\\ell_1$ · Taxicab';
    if (q === 0) return '$\\ell_\\infty$ · Chebyshev';
    if (q === .5) return '$\\ell_2$ · Euclidean';
    return `$\\ell_{${Number((1 / q).toPrecision(3))}}$`;
  }
  return gauge.kind === 'hexagon' ? 'Hexagonal norm' : 'Drawn norm';
}
/** The domains of a Hilbert geometry. In the disk it is the hyperbolic plane (its Klein disk), so that one is offered only to a
 * drawing that is in it already. */
export const DOMAINS: { kind: 'triangle' | 'square' | 'hexagon' | 'disk' | 'polygon'; name: string }[] = [
  { kind: 'triangle', name: 'Triangle' },
  { kind: 'square', name: 'Square' },
  { kind: 'hexagon', name: 'Hexagon' },
  { kind: 'disk', name: 'Disk' },
  { kind: 'polygon', name: 'Selected polygon' },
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
export type SpaceId = 'holes' | 'wormhole' | 'saddle' | 'torus' | 'mobius' | 'klein_bottle';
export const SPACES: { id: SpaceId; name: string }[] = [
  { id: 'holes', name: 'Black holes' },
  { id: 'wormhole', name: 'Wormhole' },
  // Its lines and triangles are much like the hyperbolic ones, so it is offered only to a drawing that is on it already.
  { id: 'saddle', name: 'Saddle' },
  { id: 'torus', name: 'Torus' },
  { id: 'mobius', name: 'Möbius strip' },
  { id: 'klein_bottle', name: 'Klein bottle' },
];
/** Which of them a document is in, if any. */
export const spaceOf = (family: string, surface?: SurfaceKind | null): SpaceId | null =>
  family === 'riemannian' ? (surface === 'ring' ? 'torus' : surface ?? 'holes') : family === 'torus' || family === 'mobius' || family === 'klein_bottle' ? family : null;

/** How a geometry is shown, so that the app asks here instead of naming geometries. */
export interface Traits {
  /** Whether the engine draws straight things as polylines in the flat view: a curved space, or a disk standing for one. */
  curved: (model: string) => boolean;
  /** The grid of the flat view: the square one, the sphere's latitudes and longitudes, the one that bends with
   * the chosen curvature, rays of light, or none. A bent plane drawn as it was built has the last whatever this says. */
  grid: 'square' | 'latitude' | 'light' | null;
  /** Whether there is a 3D view. */
  space?: false;
  /** Whether the surface is a rectangle with sides glued, shown with its copies round it. */
  glued?: true;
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
    curved: () => true, grid: null, axes: false, globe: false, edge: () => 'ideal', step: 0.08,
    welcome: 'Hyperbolic geometry (K < 0) — lines are geodesics, the circle is infinitely far away',
    framed: (model) => (model === 'upper_half_plane' ? 'The half plane above its boundary' : 'The whole disk'),
    inSpace: '',
  },
  spherical: {
    curved: () => true, grid: 'latitude', axes: false, globe: true, edge: () => null, step: 0.12,
    welcome: 'Spherical geometry (K > 0) — lines are great circles, the dashed circle is the equator',
    framed: (model) => (model === 'gnomonic' ? 'The middle of the northern hemisphere' : 'The northern hemisphere'),
    inSpace: 'The globe · drag to orbit · scroll to zoom · pick a tool to build on it, or drag a point',
  },
  elliptic: {
    curved: () => true, grid: null, axes: false, globe: true, edge: (model) => (model === 'elliptic_disk' ? 'rim' : null), step: 0.12,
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
  projective: {
    curved: (model) => model === 'projective_disk', grid: null, axes: false, globe: true, edge: (model) => (model === 'projective_disk' ? 'horizon' : null), step: 0.25,
    welcome: 'Projective geometry — only incidence: lines join points, parallel lines meet at a point on the rim, which is the line at infinity (opposite rim points are one point) · Chart and 3D show the same plane in an affine chart and on the sphere',
    framed: () => 'The whole projective plane',
    inSpace: 'The sphere model · the whole sphere is the plane, a point is a pair of opposite points, a line a great circle, the equator is the line at infinity · drag to orbit',
  },
};

/** The curved surfaces of the Riemannian plane, besides the plane of the black holes. */
export type SurfaceKind = 'wormhole' | 'saddle' | 'ring';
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
];
export const surfaceNamed = (id: SurfaceKind): CurvedSurface => CURVED_SURFACES.find((s) => s.id === id)!;
/** Nearly the flat plane is the flat plane. */
export const snapSize = (surface: CurvedSurface, size: number): number => (surface.min === 0 && size <= surface.max * .015 ? 0 : size);

const { space: _none, ...RIEMANNIAN } = TRAITS.riemannian;
const SURFACE_TRAITS = Object.fromEntries(CURVED_SURFACES.map((s) => [s.id, {
  ...RIEMANNIAN, sheet: true, ...(s.id === 'ring' ? { glued: true } : {}), welcome: s.welcome, framed: () => s.framed, inSpace: s.inSpace,
}])) as unknown as Record<SurfaceKind, Traits>;
/** What is particular to a geometry, or to a curved surface of the Riemannian one. */
export const traitsOf = (id: string | undefined, surface?: SurfaceKind | null): Traits => (surface ? SURFACE_TRAITS[surface] : TRAITS[geometryOf(id).id]);

/**
 * Which tools mean something in which geometry. `null` is "all of them" (the Euclidean plane has every
 * tool; the 2D/3D split is a view matter, handled by the dock). A tool is listed for a geometry only once
 * the engine has its construction and tests for it, so a geometry's dock grows exactly as the engine does.
 */
const HYPERBOLIC_TOOLS = [
  'centroid', 'circumcentre', 'incentre', 'orthocentre', 'text',
  'select', 'point', 'line', 'segment', 'segment_length', 'ray', 'midpoint', 'intersection', 'perpendicular', 'limiting_parallel', 'horocycle', 'hypercycle', 'measure_parallel_angle', 'common_perpendicular', 'center', 'angle_size', 'foot', 'median', 'locus', 'ellipse', 'hyperbola', 'parabola', 'conic_five',
  'constrain_fixed', 'constrain_distance', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola',
  'perpendicular_bisector', 'angle_bisector', 'reflect', 'reflect_point', 'rotate', 'translate', 'regular_polygon_center',
  'vector', 'compass', 'arc', 'sector', 'semicircle', 'tangent', 'tangent_at',
  'circle', 'circle_radius', 'circle_three', 'polygon', 'angle', 'angle_lines',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
];
const SPHERICAL_TOOLS = [
  'ellipse', 'hyperbola', 'parabola', 'conic_five',
  'centroid', 'circumcentre', 'incentre', 'orthocentre', 'text',
  'select', 'point', 'line', 'segment', 'segment_length', 'ray', 'midpoint', 'intersection', 'perpendicular', 'center', 'angle_size', 'median', 'locus', 'antipode', 'pole', 'polar',
  'perpendicular_bisector', 'angle_bisector', 'reflect', 'reflect_point', 'rotate', 'translate', 'regular_polygon_center',
  'vector', 'compass', 'arc', 'sector', 'semicircle', 'tangent', 'tangent_at',
  'circle', 'circle_radius', 'circle_three', 'polygon', 'angle', 'angle_lines',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  'centre_on',
  'constrain_fixed', 'constrain_distance', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola',
];
/** No ray or translation: a line closes on itself and has no sides. */
const ELLIPTIC_TOOLS = [
  'ellipse', 'hyperbola', 'parabola', 'conic_five',
  'centroid', 'circumcentre', 'incentre', 'orthocentre', 'text',
  'select', 'point', 'line', 'segment', 'segment_length', 'midpoint', 'intersection', 'perpendicular', 'center', 'angle_size', 'median', 'locus', 'pole', 'polar',
  'perpendicular_bisector', 'angle_bisector', 'reflect', 'reflect_point', 'rotate', 'regular_polygon_center', 'compass',
  'arc', 'sector', 'tangent', 'tangent_at',
  'circle', 'circle_radius', 'circle_three', 'polygon', 'angle', 'angle_lines',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  'constrain_fixed', 'constrain_distance', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola',
];
/** The affine tools of the plane, and what the metric of spacetime gives. */
const MINKOWSKI_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'parallel', 'center', 'foot', 'median', 'vector', 'light_cone',
  'perpendicular_bisector', 'angle_bisector', 'angle', 'angle_lines', 'tangent_at',
  'circle', 'compass', 'circle_three', 'ellipse', 'hyperbola', 'conic_five', 'polygon', 'reflect', 'reflect_point', 'boost', 'translate', 'dilate',
  'measure_distance', 'measure_length', 'measure_area', 'measure_radius', 'text',
];
/** What every one of the nine Cayley–Klein planes has: the straight lines of the chart and what the metric gives. */
const CAYLEY_KLEIN_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'center',
  'parallel', 'limiting_parallel', 'circle', 'arc', 'sector', 'polygon', 'angle', 'angle_lines', 'reflect', 'rotate', 'translate', 'ellipse', 'hyperbola', 'conic_five',
  'measure_distance', 'measure_length', 'measure_area', 'measure_radius', 'text',
];
/** Straight lines and what a norm gives: no angle, a perpendicular that is the nearest way, and every translation. */
const NORMED_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'parallel', 'center',
  'perpendicular_bisector', 'circle', 'compass', 'polygon', 'translate', 'dilate',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'measure_slope', 'text',
];
/** The chords of the domain and what its cross-ratio metric gives. */
const HILBERT_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'center', 'circle', 'compass', 'polygon',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_radius', 'text',
];
/** Rays of light and what the time they take gives. */
const RIEMANN_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'center', 'hole', 'beam', 'circle', 'compass', 'polygon', 'angle',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius', 'text',
];
/** Circles and lines as one kind, and the maps that keep them. */
const INVERSIVE_TOOLS = [
  'select', 'point', 'infinity', 'intersection', 'line', 'segment', 'ray', 'circle', 'circle_three', 'orthogonal', 'apollonius', 'steiner', 'gasket', 'polygon',
  'angle', 'angle_lines', 'cross_ratio', 'text', 'invert', 'mobius_map', 'flow',
];
/** The flat tools that make sense when going far enough brings you back: no slope, and no inside of a line to order. */
const GLUED_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'parallel', 'center', 'foot', 'median', 'vector',
  'perpendicular_bisector', 'angle_bisector', 'angle', 'angle_lines', 'reflect', 'reflect_point', 'rotate', 'translate', 'dilate',
  'circle', 'circle_radius', 'compass', 'circle_three', 'arc', 'sector', 'semicircle', 'tangent', 'tangent_at', 'locus', 'polygon',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  'constrain_fixed', 'constrain_horizontal', 'constrain_vertical', 'constrain_distance', 'constrain_parallel', 'constrain_perpendicular', 'constrain_equal',
];
/** Incidence only: points, lines (the join), intersections (the meet), conics through five points with pole and polar, and what the cross-ratio gives. No metric, circle or order. */
const PROJECTIVE_TOOLS = [
  'select', 'point', 'line', 'intersection', 'infinity_point', 'harmonic', 'quadrangle', 'projective_map', 'measure_cross_ratio',
  'conic_five', 'conic_tangents', 'conic_polar', 'conic_pole',
];
export const TOOLS_BY_GEOMETRY: Record<GeometryId, ReadonlySet<string> | null> = {
  euclidean: null,
  hyperbolic: new Set(HYPERBOLIC_TOOLS),
  spherical: new Set(SPHERICAL_TOOLS),
  elliptic: new Set(ELLIPTIC_TOOLS),
  minkowski: new Set(MINKOWSKI_TOOLS),
  cayley_klein: new Set(CAYLEY_KLEIN_TOOLS),
  normed: new Set(NORMED_TOOLS),
  hilbert: new Set(HILBERT_TOOLS),
  riemannian: new Set(RIEMANN_TOOLS),
  inversive: new Set(INVERSIVE_TOOLS),
  torus: new Set(GLUED_TOOLS),
  mobius: new Set(GLUED_TOOLS),
  klein_bottle: new Set(GLUED_TOOLS),
  projective: new Set(PROJECTIVE_TOOLS),
};
/** Tools that exist in some geometries only; the others do not offer them. */
const ONLY_IN: Record<string, GeometryId[]> = { ...Object.fromEntries(['infinity', 'orthogonal', 'apollonius', 'steiner', 'gasket', 'cross_ratio', 'invert', 'mobius_map', 'flow'].map((tool) => [tool, ['inversive'] as GeometryId[]])), hole: ['riemannian'], beam: ['riemannian'], text: ['euclidean', 'minkowski', 'cayley_klein', 'normed', 'hilbert', 'riemannian', 'inversive', 'hyperbolic', 'spherical', 'elliptic'], boost: ['minkowski'], light_cone: ['minkowski'], limiting_parallel: ['hyperbolic', 'cayley_klein'], horocycle: ['hyperbolic'], hypercycle: ['hyperbolic'], measure_parallel_angle: ['hyperbolic'], common_perpendicular: ['hyperbolic'], antipode: ['spherical'], pole: ['spherical', 'elliptic'], polar: ['spherical', 'elliptic'], centre_on: ['spherical'], infinity_point: ['projective'], perspectivity: ['projective'], involution: ['projective'], harmonic: ['projective'], projective_map: ['projective'], measure_cross_ratio: ['projective'] };
export const toolAvailable = (geometry: string | undefined, tool: string, surface?: SurfaceKind | null): boolean => {
  if (surface && tool === 'hole') return false;
  if (ONLY_IN[tool] && !ONLY_IN[tool].includes(geometryOf(geometry).id)) return false;
  const tools = TOOLS_BY_GEOMETRY[geometryOf(geometry).id];
  return tools === null || tools.has(tool);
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
/** Nearly flat is flat. */
export const snapK = (k: number) => (Math.abs(k) <= .04 ? 0 : k);
/** Nearly Newtonian is Newtonian, and nearly at the end of the slider is there. */
export const snapT = (t: number) => (Math.abs(t) <= .04 ? 0 : t >= .97 ? 1 : t);
