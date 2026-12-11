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
  { id: 'spherical', name: 'Spherical', model: 'Unit sphere', curvature: { kind: 'fixed', k: 1 }, available: false, icon: '<circle cx="12" cy="12" r="8.5" /><ellipse cx="12" cy="12" rx="8.5" ry="3.2" /><path d="M12 3.5v17" />' },
  { id: 'projective', name: 'Projective', model: 'Incidence geometry', curvature: { kind: 'none' }, available: false, icon: '<path d="M3 20 12 4l9 16M7.5 12h9M3 20h18" />' },
];

export const geometryOf = (id: string | undefined): GeometryInfo => GEOMETRIES.find((g) => g.id === id) ?? GEOMETRIES[0];

/**
 * Which tools mean something in which geometry. `null` is "all of them" (the Euclidean plane has every
 * tool; the 2D/3D split is a view matter, handled by the dock). A tool is listed for a geometry only once
 * the engine has its construction and tests for it, so a geometry's dock grows exactly as the engine does.
 */
const HYPERBOLIC_TOOLS = ['select', 'point', 'line', 'segment', 'midpoint', 'intersection', 'perpendicular'];
export const TOOLS_BY_GEOMETRY: Record<GeometryId, ReadonlySet<string> | null> = {
  euclidean: null,
  hyperbolic: new Set(HYPERBOLIC_TOOLS),
  spherical: new Set(),
  projective: new Set(),
};
export const toolAvailable = (geometry: string | undefined, tool: string): boolean => {
  const tools = TOOLS_BY_GEOMETRY[geometryOf(geometry).id];
  return tools === null || tools.has(tool);
};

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
