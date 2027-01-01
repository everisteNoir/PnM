/**
 * Default colours by what an object is, after things in the night sky. A colour chosen by the user always wins,
 * and a selected or hovered object still takes the accent. Free points and the lines drawn through them stay
 * white, like most stars.
 */
import { legible } from './ground';
import { isManim } from './theme';
import { likeKind } from './types';

export const TONES = {
  fixed: '#ff8a65', // a red giant: a pinned point
  glider: '#8fd694', // aurora: a point that slides on a curve, or turns at a given distance
  derived: '#ffd479', // the Sun: a constructed point, and angles
  built: '#a9b8ff', // Neptune: lines and planes a construction makes
  circle: '#e9c99b', // Saturn: circles, arcs and spheres
  conic: '#c9a6ff', // a violet nebula: conics
  polygon: '#d9a577', // Jupiter: polygons and solids
  curve: '#ff9ecb', // hydrogen pink: functions and equation curves
  trace: '#8fe3e0', // Uranus: loci and envelopes
  light: '#ffc98a', // starlight: black holes, by the light that circles them, and fans of light
  area: '#7db8ff', // Earth: what lies under a graph, above the axis
} as const;

type Tone = keyof typeof TONES;
/** The colours neighbouring regions take in turn. */
const REGION_TONES: Tone[] = ['area', 'polygon', 'derived', 'fixed', 'conic', 'trace'];
export const regionTone = (k: number): string => (isManim() ? MANIM_TONES : TONES)[REGION_TONES[k % REGION_TONES.length]];

/** The same roles in the Manim theme, in the colours of the Anphia channel's Manim videos: brick-red circles, jade
 *  lines and polygons, amber points and cream lettering. */
export const MANIM_TONES: Record<Tone | 'line' | 'point' | 'vector', string> = {
  fixed: '#e0603f', // vermilion: a pinned point
  glider: '#f0a64a', // light amber
  derived: '#f2c35e', // gold
  built: '#6fc6a4', // pale jade
  circle: '#d24b2e', // brick red, a touch brighter on the darker stage
  conic: '#c48ac4', // orchid
  polygon: '#2fb88a', // jade
  curve: '#d8b04a', // mustard
  trace: '#a9a3e0', // lavender
  light: '#f2b25e', // lamplight
  area: '#4fa3bd', // the blue of the videos
  line: '#2fb88a', // jade
  point: '#e8932c', // amber
  vector: '#a9a3e0', // lavender, like the arrows of the videos
};
/** The Manim theme's ink (names, axes, marks) and its highlight, as "r,g,b". */
export const MANIM_INK = legible('233,220,195');
export const MANIM_GOLD = legible('227,145,47');
const MANIM_LINES = ['line', 'segment', 'ray', 'line3d', 'segment3d'];

/** Object kinds of the plane and of space. Kinds that are not listed (free points, lines, segments, rays, vectors) stay white. */
const KINDS: Record<Tone, string[]> = {
  fixed: [],
  glider: ['point_on', 'offset'],
  derived: ['point_at', 'midpoint', 'center', 'antipode', 'pole', 'intersection', 'point_at_infinity', 'conic_pole', 'harmonic_conjugate', 'projective_image', 'built', 'inversion', 'triangle_centre', 'perspectivity', 'involution', 'reflect', 'rotate', 'boost', 'translate', 'dilate', 'infinity', 'mobius_image', 'curve_inversion', 'mobius_curve', 'line_plane', 'line_sphere', 'line_circle', 'plane_touch', 'angle', 'line_angle'],
  built: ['perpendicular', 'parallel', 'limiting_parallel', 'common_perpendicular', 'horocycle', 'hypercycle', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'tangent_at', 'polar', 'conic_polar', 'null_line', 'fold', 'fold_layer', 'repeat', 'orthogonal', 'apollonius', 'perp_line', 'parallel_line', 'plane_plane', 'plane', 'perp_plane', 'parallel_plane', 'bisector_plane', 'tangent_plane', 'tilted_plane'],
  circle: ['circle', 'circle_radius', 'circle_through_three', 'circle_compass', 'arc', 'sector', 'semicircle', 'steiner_chain', 'gasket', 'limit_set', 'sphere', 'sphere_radius', 'plane_sphere', 'dandelin', 'cone_touch'],
  conic: ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'conic_tangents', 'conic_matrix', 'plane_cone'],
  polygon: ['polygon', 'cube', 'pyramid', 'prism', 'hull', 'regular', 'cone', 'frustum', 'revolution'],
  curve: ['function', 'implicit'],
  trace: ['locus', 'envelope', 'flow'],
  light: ['hole', 'beam'],
  area: ['graph_area'],
};

const BY_KIND = new Map<string, string>(Object.entries(KINDS).flatMap(([tone, kinds]) => kinds.map((kind) => [kind, TONES[tone as Tone]] as const)));
const MANIM_BY_KIND = new Map<string, string>([
  ...Object.entries(KINDS).flatMap(([tone, kinds]) => kinds.map((kind) => [kind, MANIM_TONES[tone as Tone]] as const)),
  ...MANIM_LINES.map((kind) => [kind, MANIM_TONES.line] as const),
  ['point', MANIM_TONES.point],
  ['vector', MANIM_TONES.vector],
]);

export const toneOfKind = (kind: string): string | undefined => (isManim() ? MANIM_BY_KIND : BY_KIND).get(kind);

/** The colour of what lies below the axis under a graph; the other colour of the region where that is its own. */
export function belowColor(own?: string): string {
  const color = isManim() ? '#e0603f' : '#ff8a72';
  return own?.toLowerCase() === color ? toneOfKind('graph_area')! : color;
}

/** The points pinned by a `fixed` constraint. */
export function fixedPoints(constraints: readonly { type: string; data: Record<string, number> }[] | undefined): Set<number> {
  return new Set((constraints ?? []).filter((c) => c.type === 'fixed').map((c) => c.data.point));
}

/** The default colour of an object, or `undefined` for white. In a `finite` plane a line is the points on it, and white is left
 *  to those that were placed. */
export function toneOf(object: { id: number; kind: { type: string; data?: unknown } }, fixed: ReadonlySet<number>, finite = false): string | undefined {
  const tones = isManim() ? MANIM_TONES : TONES;
  return fixed.has(object.id) ? tones.fixed : toneOfKind(likeKind(object)) ?? (finite && object.kind.type !== 'point' ? tones.trace : undefined);
}

/** The arrows that show which way the paper goes. */
const ARROWS = ['#ff8a80', '#fc6255'];
export const arrowColor = (): string => ARROWS[isManim() ? 1 : 0];
/** The same on white paper, as the engine has it. */
export const arrowOnWhite = (color: string): string | undefined => (ARROWS.includes(color) ? '#d0453a' : undefined);
/** The colour of a part of a line that is folded, 1 a mountain and 2 a valley: warm for what rises, cool for what sinks. */
export const wayColor = (way: number): string => (way === 1 ? (isManim() ? '#fc6255' : '#ff9a72') : isManim() ? '#58c4dd' : '#7cc4ff');

/** The colours of curvature: cool where the plane is like a saddle, warm where it is like a ball. */
export const curvatureInk = (k: number): [number, number, number] =>
  k < 0 ? (isManim() ? [88, 196, 221] : [104, 124, 255]) : isManim() ? [252, 98, 85] : [255, 148, 82];

const THEME = new Set<string>([...Object.values(TONES), ...Object.values(MANIM_TONES)]);
/** True for a default colour: exports on white paper draw these in black, like white. */
export const isTone = (color: string): boolean => THEME.has(color.toLowerCase());
