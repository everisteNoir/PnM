/**
 * The geometries the app knows about, in one table, so the geometry picker is data-driven.
 * Curvature is described, never hard-coded in the UI: a family either has a fixed curvature,
 * a curvature the person can scale (future: any real K of the right sign), or none at all
 * (projective geometry is not a curvature). When real-valued curvature arrives, only the
 * `curvature` entry of a family and the engine change; the picker already reads `K` from the
 * document (`geometry.curvature`) and falls back to the family's own value.
 */
export type GeometryId = 'euclidean' | 'hyperbolic' | 'spherical' | 'projective';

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
  { id: 'euclidean', name: 'Euclidean', model: 'Flat plane', curvature: { kind: 'fixed', k: 0 }, available: true, icon: '<path d="M4 8h16M4 16h16M8 4v16M16 4v16" />' },
  { id: 'hyperbolic', name: 'Hyperbolic', model: 'Poincaré disk', curvature: { kind: 'fixed', k: -1 }, available: true, icon: '<circle cx="12" cy="12" r="8.5" /><path d="M5.5 8.5c3 2.5 3 4.5 0 7M18.5 8.5c-3 2.5-3 4.5 0 7M3.5 12h17" />' },
  { id: 'spherical', name: 'Spherical', model: 'Stereographic sphere', curvature: { kind: 'fixed', k: 1 }, available: true, icon: '<circle cx="12" cy="12" r="8.5" /><ellipse cx="12" cy="12" rx="8.5" ry="3.2" /><path d="M12 3.5v17" />' },
  { id: 'projective', name: 'Projective', model: 'Incidence geometry', curvature: { kind: 'none' }, available: true, icon: '<path d="M3 20 12 4l9 16M7.5 12h9M3 20h18" />' },
];

export const geometryOf = (id: string | undefined): GeometryInfo => GEOMETRIES.find((g) => g.id === id) ?? GEOMETRIES[0];

/**
 * Which tools mean something in which geometry. `null` is "all of them" (the Euclidean plane has every
 * tool; the 2D/3D split is a view matter, handled by the dock). A tool is listed for a geometry only once
 * the engine has its construction and tests for it, so a geometry's dock grows exactly as the engine does.
 */
const HYPERBOLIC_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'limiting_parallel', 'horocycle', 'hypercycle', 'measure_parallel_angle', 'common_perpendicular', 'center', 'angle_size', 'foot', 'median', 'locus', 'ellipse', 'hyperbola', 'parabola',
  'constrain_fixed', 'constrain_distance', 'constrain_perpendicular', 'constrain_equal', 'constrain_on_ellipse', 'constrain_on_hyperbola', 'constrain_on_parabola',
  'perpendicular_bisector', 'angle_bisector', 'reflect', 'reflect_point', 'rotate', 'translate', 'regular_polygon_center',
  'vector', 'compass', 'arc', 'sector', 'semicircle', 'tangent', 'tangent_at',
  'circle', 'circle_radius', 'circle_three', 'polygon', 'angle', 'angle_lines',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
];
const SPHERICAL_TOOLS = [
  'select', 'point', 'line', 'segment', 'ray', 'midpoint', 'intersection', 'perpendicular', 'center', 'angle_size', 'median', 'locus', 'antipode', 'pole', 'polar',
  'perpendicular_bisector', 'angle_bisector', 'reflect', 'reflect_point', 'rotate', 'translate', 'regular_polygon_center',
  'vector', 'compass', 'arc', 'sector', 'semicircle', 'tangent', 'tangent_at',
  'circle', 'circle_radius', 'circle_three', 'polygon', 'angle', 'angle_lines',
  'measure_distance', 'measure_length', 'measure_perimeter', 'measure_area', 'measure_radius',
  'centre_on',
];
/** Incidence only: points, lines (the join), intersections (the meet), conics through five points with pole and polar, and what the cross-ratio gives. No metric, circle or order. */
const PROJECTIVE_TOOLS = [
  'select', 'point', 'line', 'intersection', 'infinity_point', 'harmonic', 'quadrangle', 'projective_map', 'measure_cross_ratio',
  'conic_five', 'conic_polar', 'conic_pole',
];
export const TOOLS_BY_GEOMETRY: Record<GeometryId, ReadonlySet<string> | null> = {
  euclidean: null,
  hyperbolic: new Set(HYPERBOLIC_TOOLS),
  spherical: new Set(SPHERICAL_TOOLS),
  projective: new Set(PROJECTIVE_TOOLS),
};
/** Tools that exist in one geometry only; the others do not offer them. */
const ONLY_IN: Record<string, GeometryId> = { text: 'euclidean', limiting_parallel: 'hyperbolic', horocycle: 'hyperbolic', hypercycle: 'hyperbolic', measure_parallel_angle: 'hyperbolic', common_perpendicular: 'hyperbolic', antipode: 'spherical', pole: 'spherical', polar: 'spherical', centre_on: 'spherical', infinity_point: 'projective', perspectivity: 'projective', involution: 'projective', harmonic: 'projective', projective_map: 'projective', measure_cross_ratio: 'projective' };
export const toolAvailable = (geometry: string | undefined, tool: string): boolean => {
  if (ONLY_IN[tool] && ONLY_IN[tool] !== geometryOf(geometry).id) return false;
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
