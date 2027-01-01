import { likeKind, type GeometryObject } from './types';

/** How the Objects list is organised. */
export type GroupMode = 'type' | 'order' | 'dependency' | 'layer' | 'visibility';

export const GROUP_MODES: { id: GroupMode; label: string; hint: string }[] = [
  { id: 'type', label: 'Type', hint: 'Group by kind of object' },
  { id: 'order', label: 'Order', hint: 'In the order they were made' },
  { id: 'dependency', label: 'Tree', hint: 'Built-from tree: free objects first' },
  { id: 'layer', label: 'Layer', hint: 'Group by drawing layer' },
  { id: 'visibility', label: 'Shown', hint: 'Shown and hidden objects' },
];

export interface Row { object: GeometryObject; depth: number; }
export interface Group { key: string; title: string; rows: Row[]; }

const CATEGORIES: { title: string; kinds: string[] }[] = [
  { title: 'Paper', kinds: ['paper_corner', 'paper_edge', 'paper_middle', 'paper_rim'] },
  { title: 'Folds', kinds: ['fold', 'fold_layer', 'repeat', 'cut'] },
  { title: 'Points', kinds: ['point'] },
  { title: 'Constructed points', kinds: ['point_at', 'midpoint', 'center', 'antipode', 'pole', 'offset', 'intersection', 'point_on', 'point_at_infinity', 'conic_pole', 'harmonic_conjugate', 'projective_image', 'built', 'inversion', 'triangle_centre', 'perspectivity', 'involution', 'reflect', 'rotate', 'boost', 'translate', 'dilate', 'infinity', 'mobius_image'] },
  { title: 'Lines', kinds: ['line', 'segment', 'ray', 'perpendicular', 'parallel', 'limiting_parallel', 'common_perpendicular', 'horocycle', 'hypercycle', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'tangent_at', 'polar', 'conic_polar', 'null_line'] },
  { title: 'Black holes, strings & light', kinds: ['hole', 'beam'] },
  { title: 'Circles & arcs', kinds: ['circle', 'circle_radius', 'circle_through_three', 'circle_compass', 'arc', 'sector', 'semicircle', 'orthogonal', 'apollonius', 'steiner_chain', 'gasket', 'limit_set'] },
  { title: 'Flow & images', kinds: ['flow', 'curve_inversion', 'mobius_curve'] },
  { title: 'Conics', kinds: ['ellipse', 'hyperbola', 'parabola', 'conic_five', 'conic_tangents', 'conic_matrix'] },
  { title: 'Polygons', kinds: ['polygon', 'nearest'] },
  { title: 'Functions & curves', kinds: ['function', 'implicit', 'graph_area'] },
  { title: 'Angles', kinds: ['angle', 'line_angle'] },
  { title: 'Measurements', kinds: ['measure'] },
  { title: 'Texts', kinds: ['text'] },
  { title: 'Loci', kinds: ['locus', 'envelope'] },
];

/** True for the objects that belong in the function list. */
export function isFunctionObject(object: GeometryObject): boolean {
  return object.kind.type === 'function' || object.kind.type === 'implicit';
}

/**
 * Splits `objects` into the groups shown for `mode`. `parents` maps an object to the objects it is
 * built from (only used by the tree); groups without rows are left out.
 */
export function groupObjects(objects: readonly GeometryObject[], mode: GroupMode, parents: ReadonlyMap<number, number[]> = new Map()): Group[] {
  const rowsOf = (list: readonly GeometryObject[]): Row[] => list.map((object) => ({ object, depth: 0 }));
  const groups: Group[] = [];
  const add = (key: string, title: string, rows: Row[]) => { if (rows.length) groups.push({ key, title, rows }); };

  switch (mode) {
    case 'order':
      add('all', '', rowsOf(objects));
      break;
    case 'type': {
      const known = new Set<GeometryObject>();
      for (const category of CATEGORIES) {
        const list = objects.filter((o) => category.kinds.includes(likeKind(o)));
        list.forEach((o) => known.add(o));
        add(category.title, category.title, rowsOf(list));
      }
      add('Other', 'Other', rowsOf(objects.filter((o) => !known.has(o))));
      break;
    }
    case 'layer': {
      const layers = [...new Set(objects.map((o) => o.layer ?? 0))].sort((a, b) => a - b);
      for (const layer of layers) add(`layer-${layer}`, layer === 0 ? 'Layer 0 (back)' : `Layer ${layer}`, rowsOf(objects.filter((o) => (o.layer ?? 0) === layer)));
      break;
    }
    case 'visibility':
      add('shown', 'Shown', rowsOf(objects.filter((o) => !o.hidden)));
      add('hidden', 'Hidden', rowsOf(objects.filter((o) => o.hidden)));
      break;
    case 'dependency': {
      // An object is placed under its newest parent, so each one appears exactly once.
      const byId = new Map(objects.map((o) => [o.id, o]));
      const children = new Map<number, GeometryObject[]>();
      const roots: GeometryObject[] = [];
      for (const object of objects) {
        const ups = (parents.get(object.id) ?? []).filter((id) => byId.has(id));
        if (!ups.length) { roots.push(object); continue; }
        const home = Math.max(...ups);
        children.set(home, [...(children.get(home) ?? []), object]);
      }
      const rows: Row[] = [];
      const walk = (object: GeometryObject, depth: number) => {
        rows.push({ object, depth });
        for (const child of children.get(object.id) ?? []) walk(child, depth + 1);
      };
      for (const root of roots) walk(root, 0);
      add('tree', '', rows);
      break;
    }
  }
  return groups;
}

/** Parent lists from the flat `[object, parent, ...]` pairs the engine reports. */
export function parentMap(pairs: ArrayLike<number>): Map<number, number[]> {
  const map = new Map<number, number[]>();
  for (let i = 0; i + 1 < pairs.length; i += 2) map.set(pairs[i], [...(map.get(pairs[i]) ?? []), pairs[i + 1]]);
  return map;
}
