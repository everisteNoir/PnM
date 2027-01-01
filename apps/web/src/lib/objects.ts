import { degreesOf } from './geometries';
import { WAY_NAMES } from './paper';
import { BUILT } from './planes';
import { isInequality, isPointObject, type FoldCondition, type GeometryObject, type PaperFacts, type PointPositions } from './types';

// What an object is called and how it is described, wherever the interface lists or names one.

/** The formula of a graph without the name it was typed with, as in `f(x) = x^2`: its present name is its label. */
export const graphFormula = (expression: string): string => expression.replace(/^\s*(?:y|\p{L}[\p{L}\p{N}_]*\s*\(\s*x\s*\))\s*=\s*/u, '');

/** Whether what stands as a hole in the document is a cosmic string here. */
let strings = false;
export function setStrings(on: boolean): void { strings = on; }

/** What the engine says of the creases and the points of a sheet of paper, and the objects they are among. */
let paper: { facts: PaperFacts; objects: readonly GeometryObject[] } | null = null;
export function setPaperFacts(facts: PaperFacts | null, objects: readonly GeometryObject[]): void { paper = facts && { facts, objects }; }

/** What an object is called on paper: its own name, or a side of the sheet or a segment by its ends. */
export function paperName(id: number, objects: readonly GeometryObject[]): string {
  const object = objects.find((o) => o.id === id);
  if (!object) return `#${id}`;
  if (object.label) return object.label;
  const { kind } = object, labelOf = (is: (o: GeometryObject) => boolean) => objects.find(is)?.label;
  let ends: (string | undefined)[] = [];
  if (kind.type === 'segment') ends = [kind.data.start, kind.data.end].map((end) => labelOf((o) => o.id === end));
  else if (kind.type === 'paper_edge') {
    const corners = objects.filter((o) => o.kind.type === 'paper_corner').length;
    ends = [kind.data.index, (kind.data.index + 1) % corners].map((at) => labelOf((o) => o.kind.type === 'paper_corner' && o.kind.data.index === at));
  }
  return ends.length === 2 && ends.every(Boolean) ? ends.join('') : objectTitle(object);
}
/** What a crease has to do, in the names of what it does it to. */
export function foldWords(condition: FoldCondition, objects: readonly GeometryObject[]): string {
  const name = (id: number) => paperName(id, objects);
  if (condition.type === 'through') return `through ${name(condition.point)}`;
  if (condition.type === 'itself') return `${name(condition.line)} onto itself`;
  return `${name(condition.type === 'onto' ? condition.point : condition.line)} → ${name(condition.target)}`;
}
/** Where a point on a side of the sheet is: the side, and how much of it is before the point. */
export function sidePlace(id: number): { side: string; part: string } | null {
  const place = paper?.facts.places[id];
  return place ? { side: paperName(place.side, paper!.objects), part: place.fraction ? place.fraction.join('/') : place.ratio.toFixed(3) } : null;
}

export function objectTitle(object: GeometryObject): string {
  if (object.label) return object.label;
  switch (object.kind.type) {
    case 'point': return `Point P${object.id}`;
    case 'midpoint': return `Midpoint P${object.id}`;
    case 'point_at': return `Point P${object.id}`;
    case 'center': return `Centre P${object.id}`;
    case 'antipode': return `Antipode P${object.id}`;
    case 'pole': return `Pole P${object.id}`;
    case 'polar': return `Polar ${object.id}`;
    case 'conic_polar': return `Polar ${object.id}`;
    case 'conic_pole': return `Pole P${object.id}`;
    case 'perspectivity': case 'involution': return `Image P${object.id}`;
    case 'inversion': return `Inverse point P${object.id}`;
    case 'triangle_centre': return `${object.kind.data.centre[0].toUpperCase()}${object.kind.data.centre.slice(1)} P${object.id}`;
    case 'point_at_infinity': return `Point at infinity P${object.id}`;
    case 'harmonic_conjugate': return `Harmonic conjugate P${object.id}`;
    case 'projective_image': return `Image P${object.id}`;
    case 'built': return `${BUILT[object.kind.data.what].name} ${isPointObject(object) ? 'P' : ''}${object.id}`;
    case 'offset': return `Point P${object.id}`;
    case 'intersection': return `Intersection P${object.id}`;
    case 'line': return `Line ${object.id}`;
    case 'segment': return `Segment ${object.id}`;
    case 'ray': return `Ray ${object.id}`;
    case 'perpendicular': return `Perpendicular ${object.id}`;
    case 'parallel': return `Parallel ${object.id}`;
    case 'limiting_parallel': return `Limiting parallel ${object.id}`;
    case 'horocycle': return `Horocycle ${object.id}`;
    case 'hypercycle': return `Hypercycle ${object.id}`;
    case 'common_perpendicular': return `Common perpendicular ${object.id}`;
    case 'perpendicular_bisector': return `Perpendicular bisector ${object.id}`;
    case 'angle_bisector': return `Angle bisector ${object.id}`;
    case 'circle_through_three': return `Circle ${object.id}`;
    case 'polygon': return `Polygon ${object.id}`;
    case 'circle_radius': return `Circle ${object.id}`;
    case 'tangent': return `Tangent ${object.id}`;
    case 'point_on': return `Point P${object.id} on #${object.kind.data.curve}`;
    case 'arc': return `Arc ${object.id}`;
    case 'sector': return `Sector ${object.id}`;
    case 'semicircle': return `Semicircle ${object.id}`;
    case 'function': return `y = ${graphFormula(object.kind.data.expression)}`;
    case 'graph_area': return `Region ${object.id}`;
    case 'implicit': return object.kind.data.expression;
    case 'ellipse': return `Ellipse ${object.id}`;
    case 'hyperbola': return `Hyperbola ${object.id}`;
    case 'parabola': return `Parabola ${object.id}`;
    case 'tangent_at': return `Tangent ${object.id}`;
    case 'angle': case 'line_angle': return `Angle ${object.id}`;
    case 'measure': return `${object.kind.data.quantity === 'corner' ? 'Vertex check' : object.kind.data.quantity === 'turn' ? 'Carried arrow' : 'Measurement'} ${object.id}`;
    case 'text': return `Text ${object.id}`;
    case 'parametric': return `Curve ${object.id}`;
    case 'locus': return `Locus ${object.id}`;
    case 'envelope': return `Envelope ${object.id}`;
    case 'conic_five': case 'conic_tangents': case 'conic_matrix': return `Conic ${object.id}`;
    case 'circle_compass': return `Circle ${object.id}`;
    case 'reflect': return `Reflection P${object.id}`;
    case 'rotate': return `Rotated point P${object.id}`;
    case 'boost': return `Boosted point P${object.id}`;
    case 'null_line': return `Light line ${object.id}`;
    case 'paper_edge': return `Side ${object.kind.data.index + 1} of the paper`;
    case 'paper_corner': return `Corner ${object.kind.data.index + 1} of the paper`;
    case 'paper_middle': return 'Middle of the paper';
    case 'paper_rim': return 'Rim of the paper';
    // By the axiom that makes it, and what is brought together or gone through.
    case 'fold': {
      const axiom = paper?.facts.axioms[object.id];
      return paper ? `${axiom ? `O${axiom} · ` : ''}${object.kind.data.conditions.map((c) => foldWords(c, paper!.objects)).join(', ')}` : `Fold ${object.id}`;
    }
    case 'fold_layer': return `Crease ${object.id}`;
    case 'repeat': return `Repeated cell ${object.id}`;
    case 'cut': return `Cut ${object.id}`;
    case 'hole': return `${strings ? 'Cosmic string' : 'Black hole'} ${object.id}`;
    case 'beam': return `Light fan ${object.id}`;
    case 'infinity': return 'The point at infinity';
    case 'orthogonal': return `Orthogonal circle ${object.id}`;
    case 'apollonius': return `Touching circle ${object.id}`;
    case 'curve_inversion': return `Inverse curve ${object.id}`;
    case 'mobius_image': return `Image P${object.id}`;
    case 'mobius_curve': return `Image ${object.id}`;
    case 'steiner_chain': return `Chain of circles ${object.id}`;
    case 'gasket': return `Packing ${object.id}`;
    case 'limit_set': return `Limit set ${object.id}`;
    case 'nearest': return `${object.kind.data.links ? 'Neighbours' : 'Nearest regions'} ${object.id}`;
    case 'flow': return `Flow ${object.id}`;
    case 'translate': return `Translated point P${object.id}`;
    case 'dilate': return `Dilated point P${object.id}`;
    default: return `Circle ${object.id}`;
  }
}

export function objectSymbol(object: GeometryObject): string {
  switch (object.kind.type) {
    case 'point': return '•';
    case 'midpoint': case 'point_at': return '◦';
    case 'center': return '◦';
    case 'antipode': return '⊗';
    case 'pole': return '⊙';
    case 'polar': return '／';
    case 'conic_polar': return '／';
    case 'conic_pole': return '⊙';
    case 'inversion': case 'triangle_centre': case 'perspectivity': case 'involution': return '◦';
    case 'point_at_infinity': case 'infinity': return '∞';
    case 'mobius_image': return '◦';
    case 'orthogonal': return '⊥';
    case 'flow': return '↝';
    case 'harmonic_conjugate': return '◦';
    case 'projective_image': return '◦';
    case 'built': return BUILT[object.kind.data.what].sign;
    case 'offset': return '◦';
    case 'intersection': return '×';
    case 'line': return '／';
    case 'segment': case 'paper_edge': return '⎯';
    case 'paper_corner': return '⌞';
    case 'paper_middle': return '◦';
    case 'fold': case 'fold_layer': return '┄';
    case 'repeat': return '⊞';
    case 'cut': return '✂';
    case 'ray': return '↗';
    case 'perpendicular': return '⊥';
    case 'parallel': return '∥';
    case 'limiting_parallel': return '∥';
    case 'horocycle': case 'hypercycle': return '○';
    case 'common_perpendicular': return '⊥';
    case 'perpendicular_bisector': return '⊥';
    case 'angle_bisector': return '∠';
    case 'polygon': return '▱';
    case 'graph_area': return '∫';
    case 'reflect': case 'rotate': case 'boost': case 'translate': case 'dilate': return '◦';
    default: return '◯';
  }
}

/** `shown` holds where the points are drawn, in a model of the plane that moves them. */
export function objectDetails(object: GeometryObject, shown: PointPositions | null): string {
  switch (object.kind.type) {
    case 'point': {
      // In another model of the plane a point is where that model shows it.
      const at = shown ? shown.get(object.id) : object.kind.data.position;
      return at ? `x ${at.x.toFixed(3)} · y ${at.y.toFixed(3)}` : 'On the far hemisphere';
    }
    case 'point_at': return `(${object.kind.data.x}, ${object.kind.data.y})`;
    case 'midpoint': return `Midpoint of P${object.kind.data.a} and P${object.kind.data.b}`;
    case 'center': return `Centre of #${object.kind.data.of}`;
    case 'antipode': return `Opposite P${object.kind.data.of}`;
    case 'pole': return `Pole of #${object.kind.data.of}`;
    case 'polar': return `Polar of P${object.kind.data.of}`;
    case 'conic_polar': return `Polar of P${object.kind.data.point} for #${object.kind.data.conic}`;
    case 'conic_pole': return `Pole of #${object.kind.data.line} for #${object.kind.data.conic}`;
    case 'inversion': return `P${object.kind.data.point} inverted in #${object.kind.data.circle}`;
    case 'perspectivity': return `P${object.kind.data.point} from P${object.kind.data.center} onto #${object.kind.data.line}`;
    case 'involution': return `P${object.kind.data.point}, centre P${object.kind.data.center}, axis #${object.kind.data.axis}`;
    case 'triangle_centre': return `Of the triangle P${object.kind.data.a}, P${object.kind.data.b}, P${object.kind.data.c}`;
    case 'point_at_infinity': return `Direction of #${object.kind.data.of}`;
    case 'harmonic_conjugate': return `Conjugate of P${object.kind.data.c} for P${object.kind.data.a}, P${object.kind.data.b}`;
    case 'built': return BUILT[object.kind.data.what].says(object.kind.data.of.map((id) => `P${id}`), object.kind.data.numbers ?? []);
    case 'projective_image': return `Image of P${object.kind.data.point} under P${object.kind.data.from.join(' P')} → P${object.kind.data.to.join(' P')}`;
    case 'offset': return `${object.kind.data.length} from P${object.kind.data.from} at ${+object.kind.data.degrees.toFixed(2)}°`;
    case 'intersection': return `Intersection of #${object.kind.data.first} and #${object.kind.data.second}`;
    case 'line': return `Through P${object.kind.data.start} and P${object.kind.data.end}`;
    case 'segment': return `From P${object.kind.data.start} to P${object.kind.data.end}`;
    case 'ray': return `From P${object.kind.data.start} through P${object.kind.data.through}`;
    case 'perpendicular': return `Through P${object.kind.data.through}, perpendicular to #${object.kind.data.reference}`;
    case 'parallel': return `Through P${object.kind.data.through}, parallel to #${object.kind.data.reference}`;
    case 'limiting_parallel': return `Through P${object.kind.data.through}, limiting parallel to #${object.kind.data.reference}`;
    case 'horocycle': return `About P${object.kind.data.center}, through P${object.kind.data.through}`;
    case 'hypercycle': return `Of #${object.kind.data.line}, through P${object.kind.data.through}`;
    case 'common_perpendicular': return `Perpendicular to #${object.kind.data.first} and #${object.kind.data.second}`;
    case 'perpendicular_bisector': return `Bisects P${object.kind.data.a}–P${object.kind.data.b}`;
    case 'angle_bisector': return `Angle P${object.kind.data.a} P${object.kind.data.vertex} P${object.kind.data.b}`;
    case 'circle_through_three': return `Through P${object.kind.data.a}, P${object.kind.data.b}, P${object.kind.data.c}`;
    case 'circle_radius': return `Centre P${object.kind.data.center} · radius ${object.kind.data.radius}`;
    case 'point_on': return `On #${object.kind.data.curve}`;
    case 'arc': case 'sector': return `Centre P${object.kind.data.center} from P${object.kind.data.start} to P${object.kind.data.end}`;
    case 'semicircle': return `Diameter P${object.kind.data.a}–P${object.kind.data.b}`;
    case 'function': return `${/^\p{L}[\p{L}\p{N}_]*$/u.test(object.label ?? '') ? object.label : 'f'}(x) = ${graphFormula(object.kind.data.expression)}`;
    case 'graph_area': {
      const { function: graph, other, from, to } = object.kind.data;
      return `${other === undefined ? `Under #${graph}` : `Between #${graph} and #${other}`} from ${from} to ${to}`;
    }
    case 'implicit': return `${isInequality(object) ? 'Region' : 'Curve'} ${object.kind.data.expression}`;
    case 'ellipse': case 'hyperbola': return `Foci P${object.kind.data.f1}, P${object.kind.data.f2} · through P${object.kind.data.through}`;
    case 'parabola': return `Focus P${object.kind.data.focus} · directrix #${object.kind.data.directrix}`;
    case 'tangent_at': return `At P${object.kind.data.point}`;
    case 'line_angle': return `#${object.kind.data.first}, #${object.kind.data.second}`;
    case 'angle': return `P${object.kind.data.a}, P${object.kind.data.vertex}, P${object.kind.data.b}`;
    case 'text': return object.kind.data.content.replaceAll('\n', ' ').slice(0, 48);
    case 'parametric': return `(${object.kind.data.x}, ${object.kind.data.y}) for ${object.kind.data.parameter} from ${object.kind.data.from.toFixed(2)} to ${object.kind.data.to.toFixed(2)}`;
    case 'measure': return `${object.kind.data.quantity === 'corner' ? 'angles and creases of' : object.kind.data.quantity === 'turn' ? 'arrow carried round' : `${object.kind.data.quantity} of`} ${object.kind.data.targets.map((id) => `#${id}`).join(' ')}`;
    case 'locus': return `P${object.kind.data.tracer} as P${object.kind.data.mover} moves`;
    case 'envelope': return `#${object.kind.data.path} as P${object.kind.data.mover} moves`;
    case 'conic_five': return `Through ${object.kind.data.points.map((id) => `P${id}`).join(' ')}`;
    case 'conic_tangents': return `Touching ${object.kind.data.lines.map((id) => `#${id}`).join(' ')}`;
    case 'conic_matrix': return 'Given by its equation';
    case 'circle_compass': return `Centre P${object.kind.data.center} · radius |P${object.kind.data.a}P${object.kind.data.b}|`;
    case 'tangent': return `From P${object.kind.data.point} to circle #${object.kind.data.circle}`;
    case 'polygon': return `Vertices ${object.kind.data.vertices.map((id) => `P${id}`).join(' ')}`;
    case 'reflect': return `P${object.kind.data.point} mirrored in #${object.kind.data.mirror}`;
    case 'rotate': return `P${object.kind.data.point} turned ${object.kind.data.degrees}° about P${object.kind.data.center}`;
    case 'boost': return `P${object.kind.data.point} boosted by ${object.kind.data.rapidity} about P${object.kind.data.center}`;
    case 'paper_corner': case 'paper_edge': case 'paper_middle': case 'paper_rim': return 'Part of the sheet';
    case 'fold_layer': return `${paper ? paperName(object.kind.data.fold, paper.objects) : `Fold #${object.kind.data.fold}`} in another layer`;
    case 'repeat': return `The creases between ${object.kind.data.corners.map((id) => `P${id}`).join(' ')}, over and over`;
    case 'cut': return `Through P${object.kind.data.from} and P${object.kind.data.to}${object.kind.data.on?.length ? ` · ${object.kind.data.on.length === 1 ? '1 fold' : `${object.kind.data.on.length} folds`} deep` : ''}`;
    case 'fold': return [`Fold ${object.id}`, ...new Set(object.folds?.map(({ way }) => WAY_NAMES[way === 'mountain' ? 1 : 2].toLowerCase()))].join(' · ');
    case 'null_line': return `Light through P${object.kind.data.through}, ${object.kind.data.index ? 'to the left' : 'to the right'}`;
    case 'hole': return `At P${object.kind.data.center} · ${strings ? `${degreesOf(object.kind.data.mass)} missing` : `mass ${+object.kind.data.mass.toFixed(3)}`}`;
    case 'beam': return `Light from P${object.kind.data.source} towards P${object.kind.data.toward}`;
    case 'infinity': return 'On every line, and one with every direction';
    case 'orthogonal': return `At right angles to ${object.kind.data.to.map((id) => `#${id}`).join(' ')}`;
    case 'apollonius': return `Touching ${object.kind.data.to.map((id) => `#${id}`).join(' ')}`;
    case 'curve_inversion': return `#${object.kind.data.curve} inverted in #${object.kind.data.circle}`;
    case 'mobius_image': return `Image of P${object.kind.data.point} under P${object.kind.data.from.join(' P')} → P${object.kind.data.to.join(' P')}`;
    case 'mobius_curve': return `Image of #${object.kind.data.curve} under P${object.kind.data.from.join(' P')} → P${object.kind.data.to.join(' P')}`;
    case 'steiner_chain': return `${object.kind.data.count} circles between #${object.kind.data.circle} and one round P${object.kind.data.point}`;
    case 'nearest': return `${object.kind.data.points.length} points · ${object.kind.data.links ? 'Delaunay' : 'Voronoi'}`;
    case 'limit_set': {
      const { mirrors, maps = [], figure = [], depth } = object.kind.data, list = (ids: number[]) => ids.map((id) => `#${id}`).join(', ');
      const group = [...(mirrors.length ? [`Mirrors ${list(mirrors)}`] : []), ...maps.map((m) => `P${m.slice(0, 3).join(' P')} → P${m.slice(3).join(' P')}`)];
      return `${group.join(' · ')}${figure.some((id) => !mirrors.includes(id)) ? ` · repeat ${list(figure)}` : ''} · ${depth} ${depth === 1 ? 'step' : 'steps'}`;
    }
    case 'gasket': return `Touching at P${object.kind.data.a}, P${object.kind.data.b}, P${object.kind.data.c} · ${object.kind.data.depth} deep`;
    case 'flow': return `From P${object.kind.data.from} to P${object.kind.data.to}`;
    case 'translate': return `P${object.kind.data.point} moved by P${object.kind.data.from}→P${object.kind.data.to}`;
    case 'dilate': return `P${object.kind.data.point} scaled ×${object.kind.data.by ?? object.kind.data.factor} from P${object.kind.data.center}`;
    default: return `Centre P${object.kind.data.center} · through P${object.kind.data.through}`;
  }
}

/** The same in the list of objects, where a point on a side of the paper is said to be there first. */
export function objectLine(object: GeometryObject, shown: PointPositions | null): string {
  const place = sidePlace(object.id), made = place && (object.kind.type === 'point' || object.kind.type === 'point_on') ? '' : objectDetails(object, shown);
  return [place && `${place.part} of ${place.side}`, made].filter(Boolean).join(' · ');
}

export const isTransform = (object: GeometryObject | undefined) => !!object && ['reflect', 'rotate', 'boost', 'dilate', 'translate', 'projective_image', 'inversion', 'perspectivity', 'involution'].includes(object.kind.type);

export const layerBit = (mask: number, layer: number | undefined) => (mask & (1 << (layer ?? 0))) !== 0;
