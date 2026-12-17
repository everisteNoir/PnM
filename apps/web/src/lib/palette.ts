/**
 * Default colours by what an object is, after things in the night sky. A colour chosen by the user always wins,
 * and a selected or hovered object still takes the accent. Free points and the lines drawn through them stay
 * white, like most stars.
 */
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
} as const;

type Tone = keyof typeof TONES;

/** Object kinds of the plane and of space. Kinds that are not listed (free points, lines, segments, rays, vectors) stay white. */
const KINDS: Record<Tone, string[]> = {
  fixed: [],
  glider: ['point_on', 'offset'],
  derived: ['midpoint', 'center', 'antipode', 'pole', 'intersection', 'point_at_infinity', 'conic_pole', 'harmonic_conjugate', 'projective_image', 'inversion', 'triangle_centre', 'perspectivity', 'involution', 'reflect', 'rotate', 'boost', 'translate', 'dilate', 'line_plane', 'line_sphere', 'angle', 'line_angle'],
  built: ['perpendicular', 'parallel', 'limiting_parallel', 'common_perpendicular', 'horocycle', 'hypercycle', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'tangent_at', 'polar', 'conic_polar', 'null_line', 'perp_line', 'parallel_line', 'plane_plane', 'plane', 'perp_plane', 'parallel_plane', 'bisector_plane', 'tangent_plane'],
  circle: ['circle', 'circle_radius', 'circle_through_three', 'circle_compass', 'arc', 'sector', 'semicircle', 'sphere', 'sphere_radius', 'plane_sphere'],
  conic: ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'conic_matrix'],
  polygon: ['polygon', 'cube', 'pyramid', 'prism'],
  curve: ['function', 'implicit'],
  trace: ['locus', 'envelope'],
};

const BY_KIND = new Map<string, string>(Object.entries(KINDS).flatMap(([tone, kinds]) => kinds.map((kind) => [kind, TONES[tone as Tone]] as const)));

export const toneOfKind = (kind: string): string | undefined => BY_KIND.get(kind);

/** The points pinned by a `fixed` constraint. */
export function fixedPoints(constraints: readonly { type: string; data: Record<string, number> }[] | undefined): Set<number> {
  return new Set((constraints ?? []).filter((c) => c.type === 'fixed').map((c) => c.data.point));
}

/** The default colour of an object, or `undefined` for white. */
export function toneOf(object: { id: number; kind: { type: string } }, fixed: ReadonlySet<number>): string | undefined {
  return fixed.has(object.id) ? TONES.fixed : toneOfKind(object.kind.type);
}

const THEME = new Set<string>(Object.values(TONES));
/** True for a default colour: exports on white paper draw these in black, like white. */
export const isTone = (color: string): boolean => THEME.has(color.toLowerCase());
