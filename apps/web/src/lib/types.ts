export type DashKind = 'solid' | 'dashed' | 'dotted' | 'dash_dot';
/** Appearance overrides for one object; absent fields use the theme. */
export interface ObjectStyle { color?: string; width?: number; dash?: DashKind; opacity?: number; point_size?: number; arrow?: boolean; text_size?: number; name_hidden?: boolean; name_offset?: [number, number]; name_shown?: boolean;
  /** Ticks across the middle of a segment (equal ones), and arrows there on a line (parallel ones). */
  ticks?: number;
  parallel?: number;
  /** The arcs of an angle, whether one of 90° has a square, and whether its size is not written. */
  arcs?: number;
  square?: boolean;
  size_hidden?: boolean;
}

export interface Vec2 {
  x: number;
  y: number;
}

export interface PointObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'point'; data: { position: Vec2 } };
}

export interface LineObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'line'; data: { start: number; end: number } };
}

export interface CircleObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'circle'; data: { center: number; through: number } };
}

export interface SegmentObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'segment'; data: { start: number; end: number } };
}

export interface RayObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'ray'; data: { start: number; through: number } };
}

export interface PerpendicularObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'perpendicular'; data: { through: number; reference: number } };
}

export interface ParallelObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'parallel'; data: { through: number; reference: number } };
}

export interface AntipodeObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'antipode'; data: { of: number } }; }
export interface PoleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'pole'; data: { of: number } }; }
export interface PointAtInfinityObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'point_at_infinity'; data: { of: number } }; }
export interface HarmonicConjugateObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'harmonic_conjugate'; data: { a: number; b: number; c: number } }; }
export interface ProjectiveImageObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'projective_image'; data: { point: number; from: number[]; to: number[] } }; }
export interface ConicPolarObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'conic_polar'; data: { point: number; conic: number } }; }
export interface ConicPoleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'conic_pole'; data: { line: number; conic: number } }; }
export interface PolarObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'polar'; data: { of: number } }; }
export interface CenterObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'center'; data: { of: number } }; }
export interface OffsetObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'offset'; data: { from: number; length: number; degrees: number } }; }
export interface MidpointObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'midpoint'; data: { a: number; b: number } };
}

/** A point by its coordinates, which are formulas of the sliders and of what they name. */
export interface PointAtObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'point_at'; data: { x: string; y: string; refs?: [string, number][] } }; }

export interface IntersectionObject {
  id: number;
  label?: string;
  hidden?: boolean; style?: ObjectStyle;
  kind: { type: 'intersection'; data: { first: number; second: number; index: number; /** Of a graph that is no polynomial: the x of the place it stays closest to. */ near?: number } };
}

export interface PerpendicularBisectorObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'perpendicular_bisector'; data: { a: number; b: number } }; }
export interface AngleBisectorObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'angle_bisector'; data: { a: number; vertex: number; b: number } }; }
export interface CircleThroughThreeObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'circle_through_three'; data: { a: number; b: number; c: number } }; }
export interface PolygonObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'polygon'; data: { vertices: number[] } }; }
export interface InversionObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'inversion'; data: { point: number; circle: number } }; }
export interface TriangleCentreObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'triangle_centre'; data: { a: number; b: number; c: number; centre: 'centroid' | 'circumcentre' | 'incentre' | 'orthocentre' } }; }
export interface ReflectObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'reflect'; data: { point: number; mirror: number } }; }
export interface RotateObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'rotate'; data: { point: number; center: number; degrees: number } }; }
export interface BoostObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'boost'; data: { point: number; center: number; rapidity: number } }; }
export interface NullLineObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'null_line'; data: { through: number; index: number } }; }
export interface HoleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'hole'; data: { center: number; mass: number } }; }
export interface BeamObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'beam'; data: { source: number; toward: number } }; }
/** What only inversive geometry has. */
export interface InversiveObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'infinity'; data?: undefined } | { type: 'orthogonal'; data: { to: number[] } } | { type: 'apollonius'; data: { to: number[]; index: number } } | { type: 'curve_inversion'; data: { curve: number; circle: number } } | { type: 'mobius_image'; data: { point: number; from: number[]; to: number[] } } | { type: 'mobius_curve'; data: { curve: number; from: number[]; to: number[] } } | { type: 'steiner_chain'; data: { circle: number; point: number; count: number; turn: number } } | { type: 'gasket'; data: { a: number; b: number; c: number; depth: number } } | { type: 'limit_set'; data: { mirrors: number[]; maps?: number[][]; figure?: number[]; depth: number } } | { type: 'flow'; data: { from: number; to: number } }; }
export interface TranslateObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'translate'; data: { point: number; from: number; to: number } }; }
export interface DilateObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'dilate'; data: { point: number; center: number; factor: number; /** A formula of sliders the factor follows. */ by?: string } }; }

export interface CircleRadiusObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'circle_radius'; data: { center: number; radius: number } }; }
export interface CommonPerpendicularObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'common_perpendicular'; data: { first: number; second: number } }; }
export interface PerspectivityObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'perspectivity'; data: { point: number; center: number; line: number } }; }
export interface InvolutionObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'involution'; data: { point: number; center: number; axis: number } }; }
export interface HorocycleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'horocycle'; data: { center: number; through: number } }; }
export interface HypercycleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'hypercycle'; data: { line: number; through: number } }; }
export interface LimitingParallelObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'limiting_parallel'; data: { through: number; reference: number; index: number } }; }
export interface TangentObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'tangent'; data: { point: number; circle: number; index: number } }; }

export interface PointOnObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'point_on'; data: { curve: number; parameter: number; /** On the curve of an equation: the place it was put, and stays closest to. */ near?: Vec2 } }; }
export interface ArcObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'arc'; data: { center: number; start: number; end: number } }; }
export interface SectorObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'sector'; data: { center: number; start: number; end: number } }; }
export interface SemicircleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'semicircle'; data: { a: number; b: number } }; }
export interface ConicObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'ellipse' | 'hyperbola'; data: { f1: number; f2: number; through: number } } | { type: 'parabola'; data: { focus: number; directrix: number } } | { type: 'conic_five'; data: { points: number[] } } | { type: 'conic_tangents'; data: { lines: number[] } } | { type: 'conic_matrix'; data: { coefficients: number[] } }; }
export interface AngleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'angle'; data: { a: number; vertex: number; b: number; inner?: boolean } }; }
export interface LineAngleObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'line_angle'; data: { first: number; second: number } }; }
/** What only one of the geometries with a module of its own can build: `what`, made of the objects `of`. */
export interface BuiltObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'built'; data: { what: BuiltKind; of: number[]; numbers?: number[] } }; }
export type BuiltKind = 'affine_image' | 'tropical_curve' | 'padic_triangle' | 'galaxy' | 'particle_horizon' | 'event_horizon' | 'signals' | 'faller' | 'hovering' | 'turned_line' | 'turned_circle' | 'touching_circle' | 'common_tangent' | 'car' | 'drive' | 'in_reach';
/** Which of these are points. */
const BUILT_POINTS: ReadonlySet<BuiltKind> = new Set(['affine_image']);
/** Whether an object is a region with an inside. */
export const isFilled = ({ kind }: GeometryObject): boolean => kind.type === 'polygon' || kind.type === 'sector' || (kind.type === 'built' && (kind.data.what === 'car' || kind.data.what === 'in_reach'));
/** The regions of places nearest to some points, or the lines between those whose regions touch. */
export interface NearestObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'nearest'; data: { points: number[]; links?: boolean } }; }
export interface MeasureObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'measure'; data: { quantity: 'distance' | 'length' | 'perimeter' | 'area' | 'radius' | 'slope' | 'cross_ratio' | 'parallel_angle' | 'corner' | 'dot' | 'quadrance' | 'ratio' | 'turn' | 'redshift'; targets: number[] } }; }
export interface TraceObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'locus'; data: { tracer: number; mover: number } } | { type: 'envelope'; data: { path: number; mover: number } }; }
export interface TangentAtObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'tangent_at'; data: { point: number } }; }
export interface ImplicitObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'implicit'; data: { expression: string; /** The objects its names mean. */ refs?: [string, number][] } }; }
export interface TextObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'text'; data: { content: string; /** What stands between braces is a value, which the engine writes. */ live?: boolean; /** What stands between two `$` is a formula. */ math?: boolean; /** It was written when there was something in space. */ space?: boolean; position: Vec2; anchor?: number } }; }
export interface ParametricObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'parametric'; data: { x: string; y: string; parameter: string; from: number; to: number } }; }
export interface FunctionObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'function'; data: { expression: string } }; }
/** Where on its strip a sum of Riemann takes the height. */
export type SumRule = 'left' | 'right' | 'middle' | 'lower' | 'upper' | 'trapezoid' | 'point';
/** The region between a graph and the axis Ox, or the graph of `other`, with its integral, its area or a sum. */
export interface GraphAreaObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'graph_area'; data: { function: number; other?: number; from: string; to: string; area?: boolean; sum?: { rule: SumRule; parts: string; at?: string }; refs?: [string, number][] } }; }
/** What only a sheet of paper has: its corners, sides, middle and rim, the creases it is folded along, a cell of creases that is repeated and a cut. */
export interface PaperObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'paper_corner' | 'paper_edge'; data: { index: number } } | { type: 'paper_middle' | 'paper_rim'; data?: undefined } | { type: 'fold'; data: { conditions: FoldCondition[]; index: number; /** On folded paper, or when the paper stays folded. */ folded?: { on?: number[]; layer: number; keep?: unknown } } } | { type: 'fold_layer'; data: { fold: number; layer: number } } | { type: 'repeat'; data: { corners: [number, number, number]; /** 0 for as many as the paper takes. */ columns: number; rows: number } } | { type: 'cut'; data: { from: number; to: number; on?: number[]; other: boolean } }; }
/** Paper that is kept folded: its folds, the crease and the way of the last one, how many layers lie on each other and how high, and `[id, x, y, ...]` for where the points are. */
export interface KeptPaper { folds: number[]; crease: Crease; way: 1 | 2; layers: number; deep: number; high: number; points: number[] }
export interface CircleCompassObject { id: number; label?: string; hidden?: boolean; style?: ObjectStyle; kind: { type: 'circle_compass'; data: { center: number; a: number; b: number } }; }

/** A part of a line that is folded for good, between the lines `from` and `to` that cross it (`null` for its end). */
export interface FoldedPart { way: 'mountain' | 'valley'; /** How far it is folded when all is, in degrees; half a turn without it. */ angle?: number; from?: number | null; to?: number | null }
export type GeometryObject = { layer?: number; folds?: FoldedPart[] } & (
  | BuiltObject | NearestObject | TextObject | ParametricObject | PerspectivityObject | InvolutionObject | LimitingParallelObject | HorocycleObject | HypercycleObject | CommonPerpendicularObject | PointOnObject | ArcObject | SectorObject | SemicircleObject | ConicObject | AngleObject | LineAngleObject | MeasureObject | TraceObject | TangentAtObject | FunctionObject | ImplicitObject | GraphAreaObject | CircleCompassObject
  | CircleRadiusObject
  | TangentObject
  | PerpendicularBisectorObject
  | AngleBisectorObject
  | CircleThroughThreeObject
  | PolygonObject
  | InversionObject
  | TriangleCentreObject
  | ReflectObject
  | RotateObject | BoostObject | NullLineObject | HoleObject | BeamObject | InversiveObject | PaperObject
  | TranslateObject
  | DilateObject
  | PointObject
  | LineObject
  | CircleObject
  | SegmentObject
  | RayObject
  | PerpendicularObject
  | ParallelObject
  | CenterObject | OffsetObject | PointAtObject | MidpointObject | AntipodeObject | PoleObject | PolarObject | PointAtInfinityObject | ConicPolarObject | ConicPoleObject | HarmonicConjugateObject | ProjectiveImageObject
  | IntersectionObject);

/** A straight object as `origin + t * direction` for `t` in `min..=max` (bounds may be infinite). */
export interface StraightGeometry {
  origin: Vec2;
  direction: Vec2;
  min: number;
  max: number;
}

export type StraightGeometries = Map<number, StraightGeometry>;

/** Current position of every defined point, free or derived. */
/** The two arrows that an affine plane is counted along, drawn from the origin. */
export interface AffineFrame { u: Vec2; v: Vec2 }
export type PointPositions = Map<number, Vec2>;

const POINT_KINDS = new Set(['point', 'point_at', 'paper_corner', 'paper_middle', 'midpoint', 'center', 'antipode', 'pole', 'offset', 'intersection', 'inversion', 'triangle_centre', 'perspectivity', 'involution', 'reflect', 'rotate', 'boost', 'translate', 'dilate', 'point_on', 'point_at_infinity', 'conic_pole', 'harmonic_conjugate', 'projective_image', 'infinity', 'mobius_image']);

export function isPointObject(object: GeometryObject): boolean {
  return object.kind.type === 'built' ? BUILT_POINTS.has(object.kind.data.what) : POINT_KINDS.has(object.kind.type);
}

/** How far, in pixels each way, a name may be put from its usual place (`MAX_NAME_OFFSET` in the engine). */
export const NAME_REACH = 120;

const UNNAMED_KINDS = new Set(['polygon', 'angle', 'line_angle', 'measure', 'text', 'hole', 'beam', 'flow', 'steiner_chain', 'gasket', 'limit_set', 'nearest', 'graph_area']);

/** A curve whose name can stand beside it on the figure (`is_named_curve` in the engine). */
export const isNamedCurve = (object: GeometryObject): boolean => !isPointObject(object) && !UNNAMED_KINDS.has(object.kind.type);

/** What only one geometry builds and is a line or circle all the same, by the kind that it is coloured and listed like. */
const BUILT_LIKE: Partial<Record<BuiltKind, GeometryObject['kind']['type']>> = { turned_line: 'line', turned_circle: 'circle', touching_circle: 'apollonius', common_tangent: 'tangent' };
/** The kind of an object, or the one that it is like. */
export const likeKind = ({ kind }: { kind: { type: string; data?: unknown } }): string => (kind.type === 'built' ? BUILT_LIKE[(kind.data as BuiltObject['kind']['data']).what] : undefined) ?? kind.type;
const STRAIGHT_KINDS = new Set(['line', 'segment', 'ray', 'perpendicular', 'parallel', 'perpendicular_bisector', 'angle_bisector', 'tangent', 'tangent_at', 'limiting_parallel', 'common_perpendicular', 'polar', 'conic_polar', 'null_line', 'paper_edge', 'fold', 'fold_layer']);
/** A line, a segment or a ray, on whose middle marks can stand (`is_straight` in the engine), and an angle, which has marks of its own. */
export const isStraight = (object: GeometryObject): boolean => STRAIGHT_KINDS.has(likeKind(object));
export const isAngle = (object: GeometryObject): boolean => object.kind.type === 'angle' || object.kind.type === 'line_angle';

/** An inequality is kept as an equation is, only without the `=` that makes one. */
export const isInequality = (object: GeometryObject): boolean => object.kind.type === 'implicit' && !/(^|[^<>=!])=(?!=)/.test(object.kind.data.expression);

/** A vector is a segment with an arrowhead. */
export const isVector = (object: GeometryObject): boolean => object.kind.type === 'segment' && !!object.style?.arrow;

export interface CircleGeometry { center: Vec2; radius: number; }
export type CircleGeometries = Map<number, CircleGeometry>;

export function isCurveObject(object: GeometryObject): boolean {
  return !isPointObject(object);
}

export type FlowKind = 'turn' | 'spiral' | 'stretch';
/** The domain of a Hilbert geometry; `polygon` is one shaped by hand. */
export type DomainKind = 'triangle' | 'square' | 'hexagon' | 'disk' | 'polygon';

export type PolyhedronKind = 'box' | 'prism' | 'pyramid' | 'tetrahedron' | 'octahedron' | 'dodecahedron' | 'icosahedron' | 'cuboctahedron' | 'truncated_octahedron';

export type PaperKind = 'square' | 'rectangle' | 'triangle' | 'right_triangle' | 'pentagon' | 'hexagon' | 'octagon' | 'circle' | 'drawn';
export type PaperColours = 'blue' | 'red' | 'green' | 'gold' | 'violet' | 'white';
/** A sheet of paper: `size` is a side, the width of a rectangle (`ratio` is that by its height), or the radius of a round one. */
export interface PaperConfig { kind: PaperKind; size: number; ratio?: number; corners?: Vec2[]; colours: PaperColours }
/** What a fold has to do: go through a point, bring a point onto a point, line or circle, a line onto a line, or a line onto itself. */
/** By crease the number of the axiom that made it, and by point on a side of the sheet how much of that side is before it, also as a fraction if it is one. */
export interface PaperFacts { axioms: Record<number, number>; places: Record<number, { side: number; ratio: number; fraction: [number, number] | null }> }
export type FoldCondition =
  | { type: 'through'; point: number }
  | { type: 'onto'; point: number; target: number }
  | { type: 'align'; line: number; target: number }
  | { type: 'itself'; line: number };
/** The line `nx x + ny y = d`, the normal of length 1. */
export type Crease = [nx: number, ny: number, d: number];
/** The curves that creases touch, or a point runs round, with their runs `[x0, y0, ...]` on the paper; and `[px, py, x, y, qx, qy]` of each point that is
 * brought somewhere: where it is, where the crease touches the curve, and where it lands. */
export interface FoldReasons { curves: { name: 'parabola' | 'ellipse' | 'hyperbola' | 'circle'; runs: number[][] }[]; touches: number[][] }
export interface FoldChoice { index: number; crease: Crease; /** Whether it goes across the paper. */ cuts: boolean; /** Whether what is brought somewhere lands on the paper. */ lands: boolean; /** Where the crease leaves the paper: `[x0, y0, x1, y1]`. */ ends: number[] | null; /** Where the points that are brought somewhere land. */ images: number[] }

/** The net of a solid. Each cut is an edge of the solid that is twice in the net: `first[0]` is glued to `second[0]`, and `first[1]` to `second[1]`. */
export interface PolyhedronNet {
  kind: PolyhedronKind;
  /** The length, width and height of a box. */
  size?: [number, number, number];
  /** The corners of every face, anticlockwise. */
  faces: Vec2[][];
  /** The edges the faces are folded about. */
  folds: [Vec2, Vec2][];
  cuts: { first: [Vec2, Vec2]; second: [Vec2, Vec2] }[];
}

/** What is added to the id of an object of the plane among the items of the space of a spherical document (see `space_json`). */
export const PLANE_FIGURE = 2 ** 31;

export interface Construction {
  schema_version: number;
  next_id: number;
  metadata?: { title?: string; generator?: string; source?: { format: string; file_name?: string; skipped?: unknown[] } };
  objects: GeometryObject[];
  /** Absent means Euclidean. */
  geometry?: { family: 'euclidean' | 'hyperbolic' | 'spherical' | 'elliptic' | 'minkowski' | 'cayley_klein' | 'normed' | 'hilbert' | 'riemannian' | 'inversive' | 'projective' | 'torus' | 'mobius' | 'klein_bottle' | 'polyhedral' | 'finite' | 'origami' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car'; model: string; /** The sheet of an origami document. */ paper?: PaperConfig; /** The prime a finite plane counts by, from 3 to 23. */ finite?: { p: number }; /** The settings of a geometry with a module of its own (see planes.ts), under its name. */ plane?: { affine?: AffineFrame } & Record<string, Record<string, number | Vec2 | Vec2[]>>; /** The solid whose surface the plane is, and the length, width and height of a box. */ polyhedron?: { kind: PolyhedronKind; size?: [number, number, number] }; /** How the picture of an inversive plane is moved: how far along its flow, of which kind, and the turn of the Riemann sphere. */ motion?: { flow: number; kind?: FlowKind; ball?: number[] }; /** The norm of a normed plane: ℓp with `q = 1/p` (absent is 0, ℓ∞), the regular hexagon, or a shaped unit circle; and the wind that carries that off, if there is one. */ gauge?: { kind: 'lp' | 'hexagon' | 'polygon'; q?: number; corners?: { x: number; y: number }[]; wind?: Vec2 }; /** Whether cosmic strings stand in a Riemannian plane, and not black holes. */ strings?: boolean; /** The domain of a Hilbert geometry, and whether it measures Funk's distance. */ domain?: { kind: DomainKind; funk?: boolean; corners?: { x: number; y: number }[] }; /** The chosen curvature of a bent plane and the unit it is counted in; absent means the family's own value. */ curvature?: number; unit?: number; /** The two numbers of a Cayley–Klein plane: the curvature of distances and the kind of angle. */ signature?: { k1: number; k2: number }; /** The curved surface of a Riemannian plane; without one it is the plane of the black holes. */ surface?: { kind: 'wormhole' | 'saddle' | 'ring' | 'wheel'; size: number; /** The outline of a potter's wheel. */ outline?: Vec2[] }; /** The kaleidoscope the figure is repeated in. */ symmetry?: { p: number; q: number; turns?: boolean; /** Without its tiles. */ plain?: boolean }; /** Whether a spherical document is shown in 3D as space, the 3-sphere, rather than as the globe. */ space?: boolean };
  constraints?: { type: string; data: Record<string, number> }[];
  /** Drawing layers that are hidden or locked, one bit per layer. */
  hidden_layers?: number;
  locked_layers?: number;
}

export type Tool =
  | 'select' | 'point' | 'line' | 'circle' | 'segment' | 'ray' | 'midpoint' | 'intersection' | 'perpendicular' | 'parallel'
  | 'circle_radius' | 'tangent' | 'point_on' | 'arc' | 'sector' | 'semicircle' | 'function' | 'ellipse' | 'hyperbola' | 'parabola' | 'conic_five' | 'conic_tangents' | 'tangent_at' | 'locus' | 'envelope' | 'angle' | 'angle_lines' | 'vector'
  | 'text' | 'perspectivity' | 'involution' | 'tangent_line' | 'horocycle' | 'hypercycle' | 'measure_parallel_angle'
  | 'measure_distance' | 'measure_length' | 'measure_perimeter' | 'measure_area' | 'measure_radius' | 'measure_slope' | 'measure_cross_ratio' | 'measure_quadrance' | 'measure_ratio' | 'measure_compare' | 'measure_turn' | 'affine_map' | 'steiner_ellipse' | 'tropical_conic' | 'tropical_cubic' | 'padic_triangle' | 'galaxy' | 'particle_horizon' | 'event_horizon' | 'signals' | 'faller' | 'hovering' | 'turn_round' | 'touching_circle' | 'common_tangents' | 'car' | 'drive' | 'in_reach'
  | 'inversion' | 'circumcentre' | 'incentre' | 'orthocentre' | 'centroid'
  | 'nearest_regions' | 'neighbours' | 'harmonic' | 'quadrangle' | 'projective_map' | 'infinity_point'
  | 'constrain_on_ellipse' | 'constrain_on_hyperbola' | 'constrain_on_parabola' | 'constrain_on_conic'
  | 'constrain_fixed' | 'constrain_horizontal' | 'constrain_vertical' | 'constrain_distance' | 'constrain_parallel' | 'constrain_perpendicular' | 'constrain_equal'
  | 'perpendicular_bisector' | 'angle_bisector' | 'circle_three' | 'polygon' | 'reflect' | 'rotate' | 'translate' | 'dilate'
  | 'compass' | 'regular_polygon' | 'measure_volume' | 'limiting_parallel' | 'center' | 'segment_length' | 'angle_size' | 'antipode' | 'centre_on' | 'pole' | 'polar' | 'conic_polar' | 'conic_pole' | 'reflect_point' | 'regular_polygon_center' | 'median' | 'foot' | 'common_perpendicular'
  | 'boost' | 'light_cone' | 'hole' | 'string' | 'beam' | 'fold' | 'fold_2' | 'fold_3' | 'fold_4' | 'fold_5' | 'fold_6' | 'fold_7' | 'lands' | 'mark' | 'vertex_check' | 'repeat' | 'cut'
  | 'region_corners' | 'graph_area' | 'vector_sum' | 'vector_chain' | 'vector_multiple' | 'vector_projection' | 'measure_dot'
  | 'infinity' | 'orthogonal' | 'apollonius' | 'steiner' | 'gasket' | 'limit_set' | 'cross_ratio' | 'invert' | 'mobius_map' | 'flow'
  | 'plane' | 'perp_plane' | 'parallel_plane' | 'cube' | 'tetrahedron' | 'octahedron' | 'dodecahedron' | 'icosahedron' | 'cuboctahedron' | 'truncated_octahedron' | 'pyramid' | 'prism' | 'hull' | 'cone' | 'tilted_plane' | 'dandelin' | 'cylinder' | 'solid_cone' | 'frustum' | 'revolution';

/** What an import produced and what it could not represent. */
export interface ImportReport {
  format: string;
  format_version: string | null;
  total: number;
  imported: number;
  skipped: number;
  diagnostics: { severity: 'info' | 'warning' | 'unsupported'; label: string | null; message: string }[];
}

export type ExportFormat = 'svg' | 'tikz' | 'pdf' | 'png';

export interface SolveReport {
  status: 'fully_constrained' | 'under_constrained' | 'over_constrained' | 'inconsistent';
  degrees_of_freedom: number;
  redundant: number;
  iterations: number;
  residual: number;
  failing: number[];
  message: string;
  applied: boolean;
}
export interface ExportOptions { theme: 'print' | 'universe'; grid: boolean; axes: boolean; labels: boolean; }

/** Where a bend arrived, and what stood in the way of going all of it. */
export interface BendReport { curvature: number; blockers: { objects: number[]; constraints: number[]; solids: number[]; scene: boolean }; /** Drawn lengths that could not be kept as they measured. */ loosened: number }

/** A slider: a named number that formulas read. */
export interface ParameterInfo { name: string; value: number; min: number; max: number; step?: number; }

export interface PnmEngine {
  snapshot(): Construction;
  to_json(): string;
  load_json(source: string): void;
  reset(): void;
  snap_to_grid(x: number, y: number, step: number): number[];
  next_on_grid(x: number, y: number, dx: number, dy: number, step: number): Float64Array | number[];
  snap_to_object(x: number, y: number, tolerance: number, exclude?: number): number[];
  add_point(x: number, y: number): number;
  add_line(start: number, end: number): number;
  add_circle(center: number, through: number): number;
  add_segment(start: number, end: number): number;
  add_ray(start: number, through: number): number;
  add_midpoint(a: number, b: number): number;
  add_intersection(first: number, second: number, index: number): number;
  add_perpendicular(through: number, reference: number): number;
  add_parallel(through: number, reference: number): number;
  add_perpendicular_bisector(a: number, b: number): number;
  add_angle_bisector(a: number, vertex: number, b: number): number;
  add_circle_three(a: number, b: number, c: number): number;
  add_polygon(vertices: number[]): number;
  add_reflection(point: number, mirror: number): number;
  add_rotation(point: number, center: number, degrees: number): number;
  add_translation(point: number, from: number, to: number): number;
  add_dilation(point: number, center: number, factor: number): number;
  /** The factor as a formula of numbers and sliders, such as `2k`. */
  add_dilation_by(point: number, center: number, by: string): number;
  circle_geometries(): Float64Array;
  arc_geometries(): Float64Array;
  function_samples(id: number, xMin: number, xMax: number, count: number): Float64Array;
  add_point_on(curve: number, x: number, y: number): number;
  add_arc(center: number, start: number, end: number): number;
  add_sector(center: number, start: number, end: number): number;
  add_semicircle(a: number, b: number): number;
  add_ellipse(f1: number, f2: number, through: number): number;
  add_hyperbola(f1: number, f2: number, through: number): number;
  add_parabola(focus: number, directrix: number): number;
  add_conic_five(ids: number[] | Uint32Array): number;
  add_conic_tangents(ids: number[] | Uint32Array): number;
  add_tangent_at(point: number): number;
  add_vector(start: number, end: number): number;
  /** The sum of two vectors, by the parallelogram rule or tip to tail. */
  add_vector_sum(u: number, v: number, parallelogram: boolean): number;
  /** A vector times a formula of numbers and sliders, drawn from a point. */
  add_vector_multiple(u: number, from: number, by: string): number;
  add_vector_projection(u: number, v: number): number;
  add_line_angle(first: number, second: number): number;
  add_measure(quantity: string, targets: number[] | Uint32Array): number;
  /** Flat list, see `readMeasurements` in measure.ts; the value is NaN while undefined. */
  /** Whether a figure of this geometry can be tried in other positions, and what held in all of them: `[{ relation, objects }]`. */
  can_try(): boolean;
  always_true(): string;
  add_nearest(points: number[] | Uint32Array, links: boolean): number;
  /** Per diagram of nearest places: `id, cells, [point, x, y, n, [x, y] * n] * cells, runs, [n, [x, y] * n] * runs`. */
  nearest_regions(): Float64Array;
  /** Per arrow carried round a polygon: `id, n, [x, y, dx, dy] * n`. */
  carried_arrows(): Float64Array;
  measurements(pixelsPerUnit: number): Float64Array;
  /** What is written before the number of a measurement. */
  measure_name(id: number): string;
  /** A region under a graph or between two; `kind` is the JSON of its `kind`. */
  add_graph_area(kind: string): number;
  set_graph_area(id: number, kind: string): void;
  /** Runs of points, each followed by a NaN and what it is: 0 above, 1 below, 2 and 3 the same for strips, 4 a line at an end. */
  graph_area(id: number, x_min: number, y_min: number, x_max: number, y_max: number, cols: number): Float64Array | undefined;
  graph_area_frame(id: number): Float64Array | undefined;
  graph_area_problem(id: number): string | undefined;
  /** The inner angle between the rays, or the one that opens anticlockwise from the first to the second. */
  add_angle(a: number, vertex: number, b: number, inner: boolean): number;
  set_angle_inner(id: number, inner: boolean): void;
  show_names(ids: Uint32Array, shown: boolean): void;
  curve_places(frame: Float64Array, pixels_per_unit: number, wanted: Float64Array): Float64Array;
  curve_marks(frame: Float64Array, pixelsPerUnit: number, wanted: Float64Array): Float64Array;
  add_locus(tracer: number, mover: number): number;
  add_envelope(path: number, mover: number): number;
  conic_geometries(): Float64Array;
  /** The dual of a projective figure, under the numbers of its objects: a count and `id, x, y` of the points, a count and the straights, then the curves. */
  projective_dual(): Float64Array;
  /** Whether the 3D view shows it too. */
  set_dual(on: boolean): void;
  solids_json(): string;
  solid_checkpoint(): void;
  add_solid(kindJson: string): number;
  add_dandelin(plane: number, cone: number): number;
  add_solid_point(x: number, y: number, z: number): number;
  /** A pyramid on these corners, or a prism, as high as they are far apart: its apex, or the first corner of its top, and the solid. */
  raise_solid(base: Uint32Array | number[], prism: boolean): Uint32Array;
  move_solid_point(id: number, x: number, y: number, z: number): void;
  add_solid_point_on(object: number, ex: number, ey: number, ez: number, dx: number, dy: number, dz: number): number;
  slide_solid_point(id: number, ex: number, ey: number, ez: number, dx: number, dy: number, dz: number): void;
  delete_solids(ids: Uint32Array): Uint32Array;
  duplicate_solids(ids: Uint32Array, dx: number, dy: number, dz: number): Uint32Array;
  delete_solid(id: number): Uint32Array;
  set_solid_hidden(id: number, hidden: boolean): void;
  /** Opens a solid with flat faces to its net, from 0, the solid, to 1. */
  set_solid_unfold(id: number, share: number): void;
  set_solid_label(id: number, label: string): void;
  show_solid_names(ids: Uint32Array, shown: boolean): void;
  move_solid_name(id: number, offset: Float64Array): void;
  space_names(): string;
  names_beside(frame: Float64Array, lines: Float64Array): Float64Array;
  history_depths(): Uint32Array;
  can_undo_solid(): boolean;
  can_redo_solid(): boolean;
  undo_solid(): boolean;
  redo_solid(): boolean;
  add_compass(center: number, a: number, b: number): number;
  add_regular_polygon(a: number, b: number, sides: number): number;
  add_function(expression: string): number;
  add_formula(text: string): number;
  /** Gives a point that was made by its coordinates other ones; both are formulas. */
  set_point_at(id: number, x: string, y: string): void;
  /** The curve of an equation or the border of an inequality: `[x, y, ...]`, with a NaN pair between two pieces. */
  implicit_runs(id: number, x_min: number, y_min: number, x_max: number, y_max: number, cols: number, rows: number): Float64Array;
  /** What some inequalities have in common, as closed outlines in the same form. */
  region(ids: Uint32Array, x_min: number, y_min: number, x_max: number, y_max: number, cols: number, rows: number): Float64Array;
  /** The texture of it, with strokes `gap` apart: the middles of the crosses on what is left out, a NaN pair, then the strokes. */
  /** The equations and inequalities that name something which is not defined now. */
  undefined_equations(): Uint32Array;
  region_texture(ids: Uint32Array, x_min: number, y_min: number, x_max: number, y_max: number, cols: number, rows: number, gap: number): Float64Array;
  /** Points on the corners of the common region of the shown inequalities, in which the place must lie. */
  add_region_corners(x: number, y: number): Uint32Array;
  function_reference(): string;
  timeline_json(): string;
  set_timeline(json: string): void;
  timeline_frame(timeMs: number, x: number, y: number, zoom: number, yaw: number, pitch: number, orbitZoom: number): string;
  add_circle_radius(center: number, radius: number): number;
  add_tangent(point: number, circle: number, index: number): number;
  add_center(of: number): number;
  add_antipode(of: number): number;
  /** Projective only: the point at infinity of a line. */
  add_point_at_infinity(of: number): number;
  /** Projective only: the harmonic conjugate of the third point with respect to the first two (three collinear points). */
  add_harmonic_conjugate(a: number, b: number, c: number): number;
  add_conic_polar(point: number, conic: number): number;
  add_conic_pole(line: number, conic: number): number;
  add_inversion(point: number, circle: number): number;
  add_triangle_centre(a: number, b: number, c: number, centre: string): number;
  /** Chooses the model the document is drawn in (see `lib/geometries.ts`); the document itself does not change. */
  set_model(model: string): void;
  /** Shows the figure part of the way from another model to the one now chosen, until `end_model_frame`. */
  model_frame(from: string, fraction: number): void;
  end_model_frame(): void;
  /** While on, positions and curves come in the coordinates the document is kept in, not those of the model shown. */
  /** Shows the 3D view of a hyperbolic document part of the way from one surface to another. */
  set_surface(from: string, to: string, fraction: number): void;
  /**
   * The disk position under the ray `[ox, oy, oz, dx, dy, dz]` on the surface shown; empty when it misses.
   * Where one spot shows several places of the plane, `near` (`[x, y]` or empty) picks the closest to it.
   */
  surface_to_plane(ray: Float64Array, near: Float64Array): Float64Array;
  /** The heights `[from, to]` between which the surface shown fades out; empty when all of it is there. */
  surface_fade(): Float64Array;
  /** The distances `[from, to]` from the centre between which the quadric of a Cayley–Klein plane or of spacetime, or the space of a spherical document, dissolves; empty elsewhere. */
  surface_reach(): Float64Array;
  /** Shows the flat sheets of a plane at K = 0 in a unit that brings the figure into what is seen of them. */
  fit_surface(): void;
  /** The grid on that quadric as x, y, z triples, NaN between two lines; it changes only with the signature. */
  surface_grid(): Float64Array;
  /** How many points the surface shown does not reach. */
  surface_hidden_points(): number;
  /** The boundary of the model shown where it is not the unit circle (empty when there is none to draw). */
  model_boundary(pixels_per_unit: number): Float64Array | undefined;
  /** The points of a hyperbolic document that lie at infinity. */
  ideal_points(): Uint32Array;
  /** How many points the model shown leaves out. */
  hidden_points(): number;
  show_stored(on: boolean): void;
  /** Projective only: the image of a point under the projectivity taking four points to four others. */
  add_projective_image(point: number, from: number[] | Uint32Array, to: number[] | Uint32Array): number;
  /** Spherical only: turns the whole sphere so that the point is at the centre. */
  recentre_sphere(on: number): void;
  turn_sphere_frame(on: number, fraction: number): void;
  end_turn(): void;
  add_pole(of: number): number;
  add_polar(of: number): number;
  add_offset(from: number, length: number, degrees: number): number;
  add_limiting_parallel(through: number, reference: number, index: number): number;
  add_horocycle(center: number, through: number): number;
  add_perspectivity(point: number, center: number, line: number): number;
  add_involution(point: number, center: number, axis: number): number;
  add_hypercycle(line: number, through: number): number;
  add_common_perpendicular(first: number, second: number): number;
  /** The plane position `[x, y]` of the globe point in a direction from its centre; empty at the south pole. */
  globe_to_plane(x: number, y: number, z: number): number[];
  set_layer(id: number, layer: number): void;
  add_text(content: string, x: number, y: number): number;
  set_text(id: number, content: string): void;
  text_positions(): Float64Array;
  /** What each text with values in it says now: JSON `[[id, shown, problem | null, whether of something in space], ...]`. */
  live_texts(): string;
  /** A text with formulas as plain words. */
  plain_text(text: string): string;
  /** The texts in the letters of a TrueType font, as path data in sizes of the letters; `?` for one it cannot write. */
  letter_outlines(font: Uint8Array, texts: string[]): string[];
  set_layer_state(layer: number, hidden: boolean, locked: boolean): void;
  duplicate(ids: Uint32Array, dx: number, dy: number): Uint32Array;
  export_geogebra(): string;
  export_fold(): string;
  set_hidden(id: number, hidden: boolean): void;
  set_style(ids: number[] | Uint32Array, styleJson: string): void;
  set_label(id: number, label?: string): void;
  set_export_time(timeMs: number, unseen?: Uint32Array): void;
  suggest(prefix: string, limit: number): string;
  check_expression(source: string): string;
  parameters_json(): string;
  set_parameter(name: string, value: number, min: number, max: number, step?: number): void;
  /** Moves a slider: one with a step to the nearest of its places, while the ends of another give way. */
  slide(name: string, value: number): void;
  /** Makes a slider, or sets the one with this name; making one can be undone. */
  add_slider(name: string, value: number, min: number, max: number, step?: number): void;
  /** Removes a slider, which can be undone. One that a formula needs is refused. */
  remove_parameter(name: string): void;
  space_json(): string;
  /** The points of the polylines and polygons, which `space_json` leaves empty, one after another: for each run or face the
   *  number of its points and their x, y, z, and a 0 after its last. */
  space_lines(): Float64Array;
  /** The lines of the round solids seen from a place: for each piece the number of its solid, whether that hides it (1 or 0),
   *  how many points it has, and their `x, y, z`. */
  space_edges(x: number, y: number, z: number): Float64Array;
  /** Why round solids are not there now: JSON of pairs of the number of one and the reason. */
  missing_round_solids(): string;
  /** The 3D view as TikZ or PDF, from what was drawn of it (JSON of `Flat`). */
  picture_tikz(picture: string): string;
  picture_pdf(picture: string, face: string, font?: Uint8Array, typeset?: string): Uint8Array;
  /** Whether `space_json` also gives the skin of the surface shown, to shade it (the Manim stage). */
  set_skin(on: boolean): void;
  space_item_count(): number;
  space_point(id: number): Float64Array;
  live_solve(): void;
  end_live_solve(dragged: number, x: number, y: number): void;
  add_constraint(kind: string, ids: number[] | Uint32Array, value: number): string;
  remove_constraint(index: number): void;
  solve_constraints(): string;
  import_geogebra(xml: string, fileName?: string): string;
  import_fold(text: string, fileName?: string): string;
  parents_of(id: number): Uint32Array;
  children_of(id: number): Uint32Array;
  descendants_of(id: number): Uint32Array;
  dependency_pairs(): Uint32Array;
  point_positions(): Float64Array;
  straight_geometries(): Float64Array;
  new_document(family: 'euclidean' | 'hyperbolic' | 'spherical' | 'elliptic' | 'minkowski' | 'cayley_klein' | 'normed' | 'hilbert' | 'riemannian' | 'inversive' | 'projective' | 'torus' | 'mobius' | 'klein_bottle' | 'polyhedral' | 'finite' | 'origami' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car'): void;
  /** Gives a normed plane another norm; returns how many lengths could not be kept. */
  /** `share` below 1 is that part of the way from the norm it had. */
  set_gauge(kind: 'lp' | 'hexagon', q: number, share: number): number;
  /** Lets the wind of a normed plane die down; `share` and the result as in `set_gauge`. */
  still_air(share: number): number;
  /** Gives a Hilbert geometry another domain (`polygon`: the one shaped by hand), or Funk's distance. */
  set_domain(kind: DomainKind, funk: boolean, share: number): void;
  /** Where the unit circle about `(cx, cy)` with radius `r`, or the domain (for 0, 0, 1), can be taken hold of: `[x, y, kind, ...]`, 0 a corner, 1 the middle of a side, 2 the place that says what `p` is. */
  shape_handles(cx: number, cy: number, r: number): Float64Array;
  /** Drags one of them to `(x, y)`; one `begin_action` is one undo step. Returns where it is then. */
  drag_shape(handle: number, cx: number, cy: number, r: number, x: number, y: number): Float64Array;
  /** The unit circle of a normed plane about `(cx, cy)` with radius `r`, closed. */
  unit_circle(cx: number, cy: number, r: number, pixelsPerUnit: number): Float64Array;
  /** The edge of a Hilbert geometry's domain as a closed polyline. */
  metric_boundary(): Float64Array;
  /** The circle of a normed plane or Hilbert geometry about `(cx, cy)` through `(x, y)` as a closed polyline; empty where there is none. */
  metric_circle_preview(cx: number, cy: number, x: number, y: number, pixelsPerUnit: number): Float64Array;
  /** The points of a Hilbert geometry outside its domain. */
  metric_outside(): Uint32Array;
  /** Among black holes: a hole of a given mass at a free point, or a string round which that part of a turn is missing; a fan of light from a point. */
  add_hole(center: number, mass: number): number;
  add_beam(source: number, toward: number): number;
  /** A hole at the free point `center`, or at `(x, y)`, still without a mass; the masses set next belong to the same undo step. */
  place_hole(center: number | undefined, x: number, y: number): number;
  /** Gives holes another mass; one drag is one undo step. */
  set_masses(holes: Uint32Array | number[], mass: number): void;
  /** Takes the plane to a curved surface, or to the plane of the black holes or of the cosmic strings; the size given next belongs to the same undo step. */
  enter_surface(kind: 'holes' | 'strings' | 'wormhole' | 'saddle' | 'ring' | 'wheel', size: number, remove: boolean): BendReport;
  /** Shows a spherical document in 3D as space, the 3-sphere, or as the globe; one undo step. Solids are in the way of the globe. */
  set_sphere_space(space: boolean, remove: boolean): BendReport;
  /** Turns that space in the 3D view by an angle in radians, π for its far half; places in space are given and taken as seen then. */
  set_space_turn(angle: number): void;
  /** The place the document keeps for one seen in that space, to drag a point of the plane (`z = 0`) there; empty when there is none. */
  kept_in_space(x: number, y: number, z: number): Float64Array;
  /** Where a place the document keeps is seen in that space; empty when it is out of sight. */
  seen_in_space(x: number, y: number, z: number): Float64Array;
  /** Gives the surface another size; one drag is one undo step. */
  set_surface_size(size: number): void;
  /** Gives the potter's wheel one of the outlines to begin with, in one undo step with the sizes given before and after. */
  set_outline(name: string): void;
  /** Which of those the outline is; empty when it has been shaped by hand. */
  outline_name(): string;
  /** The outline, `r` from the axis and `z` up: how many points the curve has, `r, z` of each, then `[r, z, kind, ...]` of the places it can be taken hold of, as in `shape_handles`. */
  outline(): Float64Array;
  /** Drags one of them to `(r, z)`; one `begin_action` is one undo step. Returns where it is then. */
  drag_outline(handle: number, r: number, z: number): Float64Array;
  /** The `(r, z)` under a ray of the 3D view, in the plane through the axis that faces it. */
  outline_under(ray: Float64Array): Float64Array;
  /** Takes the plane to the surface of a solid, drawn as its net, or from one solid to another; `size` is the length, width and height of a box, or empty for the usual ones. */
  enter_polyhedron(kind: PolyhedronKind, size: Float64Array | number[], remove: boolean): BendReport;
  /** Gives a box other edges, each from 0.5 to 6; one drag is one undo step. */
  set_box_size(length: number, width: number, height: number): void;
  /** Folds the solid of the 3D view, from its net (0) to closed (1); it belongs to the view. */
  set_fold(fold: number): void;
  /** Shows a curved plane on its way from its flat picture (0) to the surface in space (1). */
  set_rise(rise: number): void;
  /** How the flat picture lies in space at the start of that way: `[units of the plane in one of space, how it stands, x, y of the place in the middle]`, or empty: on the ground (0), or upright and looked at along the x-axis (1) or the y-axis (2). */
  flat_in_space(): Float64Array;
  /** The net of the solid; nothing in another geometry. */
  polyhedron_net(): PolyhedronNet | undefined;
  /** The place on the net nearest `(x, y)`, and how far `(x, y)` is from the net; empty in another geometry. */
  polyhedron_place(x: number, y: number): Float64Array;
  /** Where else in the net the points are that lie on an edge it is cut along: `id, x, y` of each such place. */
  polyhedron_twins(): Float64Array;
  /** Puts a sheet of paper under the figure, or another one. */
  enter_paper(kind: PaperKind, ratio: number | undefined, remove: boolean): BendReport;
  /** Gives the sheet another size, proportion, colours or corners; one drag is one undo step. */
  set_paper(paper: PaperConfig): void;
  /** The outline of the sheet, `[x0, y0, ...]`; empty in another geometry. */
  paper_outline(): Float64Array;
  /** The place of the sheet nearest `(x, y)`; empty in another geometry. */
  paper_place(x: number, y: number): Float64Array;
  /** The JSON of `{ axiom, folds }`: every fold that does what the conditions say, and the axiom that they are, if one. */
  fold_choices(conditions: FoldCondition[], places: ArrayLike<number>): string;
  /** The JSON of `FoldReasons`: what shows why the folds that do what the conditions say are where they are, and where a crease touches it. */
  fold_reasons(conditions: FoldCondition[], crease: ArrayLike<number>): string;
  /** The creases of the families whose envelopes are shown: `id, n` and then `n` creases `ax, ay, bx, by`, and so on. */
  swept_creases(): Float64Array;
  /** Folds a point onto a line or a circle near `(x, y)` and lets that place run along it: makes the moving point, its crease and the envelope, in this order. */
  add_fold_trace(point: number, target: number, x: number, y: number): number;
  /** The crease that takes the place `(px, py)` as near to `(x, y)` as the condition given before allows; empty when there is none. */
  fold_toward(before: FoldCondition | null, px: number, py: number, x: number, y: number, places: ArrayLike<number>): Float64Array;
  /** `PaperFacts` as JSON. */
  paper_facts(): string;
  /** The crease `[nx, ny, d]` of a fold in the document; empty while there is none. */
  crease(id: number): Float64Array;
  /** Makes a crease, and the same one in the other layers of folded paper. With a `way` (1 beneath the rest, 2 over it) the paper stays folded, `layers` of it or all (0). `places` are `[id, x, y, ...]`, where each line of the conditions was pointed at. */
  add_fold(conditions: FoldCondition[], index: number, places: ArrayLike<number>, toward: ArrayLike<number>, way: number, layers: number): Uint32Array;
  /** Repeats what is folded in the parallelogram with these corners, the first beside the two others, over the paper. */
  add_repeat(at: number, along: number, up: number): number;
  /** How many columns and rows a repeated cell has, 0 for as many as the paper takes; one drag of a slider (see `begin_action`) is one undo step. */
  set_repeat(id: number, columns: number, rows: number): void;
  /** The corners of the cell that an object repeats, `[x, y, ...]`; empty while it has none. */
  repeated_cell(id: number): Float64Array;
  /** What an end of a drawn crease is caught by on the paper as it lies: `[x, y, kind]`, a corner (0), another point (1), a crossing (2), a midpoint (3) or a line (4); empty where there is nothing within `reach`. */
  caught(x: number, y: number, reach: number): Float64Array;
  /** The crease through two places, `[nx, ny, d, ax, ay, bx, by]`, and from where to where it goes over the paper; empty when it misses it. Its normal is to the part that turns: the one with the place `toward`, or the smaller one when that is empty. */
  drawn_crease(ax: number, ay: number, bx: number, by: number, toward: ArrayLike<number>): Float64Array;
  /** Folds along the line drawn between two places `[ax, ay, reach, bx, by, reach]`, the rest as in `add_fold`; returns the creases and then the points it made. */
  draw_fold(ends: ArrayLike<number>, toward: ArrayLike<number>, way: number, layers: number): Uint32Array;
  /** Cuts the paper as it lies through all its layers, from one place to another (`[ax, ay, bx, by]`), each at a point or getting one, and takes the smaller part away. */
  add_cut(ends: ArrayLike<number>, from?: number, to?: number): number;
  /** Keeps what a cut took away, and takes the rest away. */
  turn_cut(id: number): void;
  /** What such a cut would take away: `[ax, ay, bx, by, n, x, y, ..., n, ...]`, from where to where it goes and the outline of each part with `n` numbers; empty when it misses the paper. */
  cut_off(ax: number, ay: number, bx: number, by: number): Float64Array;
  /** The JSON of `KeptPaper`, or `null`. */
  kept_paper(): string;
  /** The place of the paper as it lies kept folded that a ray in space meets, or with `table` that of the plane it lies on. */
  kept_under(ray: ArrayLike<number>, table: boolean): Float64Array;
  /** Shows the sheet folded, `share` of the way, with the side of the place `toward` turning (empty for the smaller one); an empty crease opens it. `folds` is how many of the kept folds lie under it. False where the paper would tear: it stays as it was. */
  /** The arrows of a fold, `grown` of their way: from what is brought onto something to where it comes to lie. None without a `crease`. */
  set_fold_arrows(crease: number | undefined, toward: ArrayLike<number>, share: number, below: boolean, grown: number): void;
  /** Each as `[n, x, y, ...n points]`, the tip last; `x, y` is the place of a line where a point comes to lie, or NaN. `px` is the size of a pixel. */
  fold_arrows(px: number): Float64Array;
  set_folding(crease: ArrayLike<number>, toward: ArrayLike<number>, share: number, way: number, layers: number, folds: number): boolean;
  /** The sheet as it is folded now, seen from above (see `readFolded`). The strokes of `unseen` may be left out. */
  folded_view(unseen?: Uint32Array): Float64Array;
  /** Folds everything that is marked `share` of the way; whether anything is. */
  set_folded(share: number): boolean;
  /** Works out a little of how the paper folds ahead of time; whether there is more to do. */
  prepare_fold(): boolean;
  /** Tells the faces between the creases apart in the 3D view, for their two colours. */
  set_faces(on: boolean): void;
  /** `[flat, n, x, y, ...]`: whether what is marked folds flat (1), stops short of it as some creases do (2) or cannot be folded so (0), the `n` corners round which it does not, and the places where a crease ends on the paper; empty when nothing is marked. */
  pattern_state(): Float64Array;
  /** `[id, way, n, ax, ay, bx, by, ...]` for every line that is folded somewhere, the way being 0 for not at all, 1 for a mountain and 2 for a valley. */
  folded_parts(): Float64Array;
  /** The part of a line nearest to a place, `[way, ax, ay, bx, by]`; empty where nothing can be folded. */
  crease_part_at(id: number, x: number, y: number): Float64Array;
  /** Folds that part, or the whole line, as a mountain (1), a valley (2) or not at all (0). */
  fold_part(id: number, x: number, y: number, way: number, whole: boolean): void;
  /** How far the folded parts of a line are folded when all is, in degrees up to 180. */
  fold_to(id: number, angle: number): void;
  /** The JSON of a list of `CornerCheck`. */
  corner_checks(): string;
  /** Makes the paper fold flat round the point: `[added, turned, marked]`, the crease that was added and the one that was turned (0 for none), and how many are marked another way. */
  flatten_corner(id: number): Uint32Array;
  /** `[second, n, x0, y0, ...]` for the faces between the creases: whether each has the second of two colours, and its corners. */
  two_colours(): Float64Array;
  /** The place of the sheet seen at a place while it is folded; empty beside it. */
  paper_beneath(x: number, y: number): Float64Array;
  /** Lets a finite plane count by another prime from 3 to 23; one drag of the slider is one undo step. */
  set_plane(config: string): void;
  /** What only a geometry with a module of its own can tell: numbers, with NaN between runs. */
  ask_plane(what: string, numbers: Float64Array): Float64Array;
  /** Gives such an object other numbers, as many as it has; one drag of a slider is one undo step. */
  set_numbers(id: number, numbers: Float64Array): void;
  /** Turns the direction of a circle or line of a Laguerre plane round. */
  turn_round(id: number): void;
  /** Pulls such an object by a place on it, `[fromX, fromY, toX, toY]` since the drag began. */
  pull_built(id: number, way: Float64Array, reach: number): void;
  /** Adds objects that only such a geometry has, a JSON list of their kinds. */
  add_built(kinds: string): Uint32Array;
  set_modulus(p: number): void;
  /** `[id, count of numbers, x0, y0, x1, y1, ...]` of every line, circle and conic of a finite plane: its points. The strokes of the lines are in `hyperbolic_curves`. */
  finite_dots(): Float64Array;
  /** The line through two places of a finite plane, or the circle about the first through the second: how many numbers its strokes have, those, then its points. */
  finite_preview(circle: boolean, x0: number, y0: number, x1: number, y1: number): Float64Array;
  /** The point `[x, y]` of a finite plane nearest to a place; empty elsewhere. */
  finite_nearest(x: number, y: number): Float64Array;
  /** Repeats the figure in the kaleidoscope of two numbers, with its mirrors or only its turns, and its tiles drawn or not (`plain`); `p = 0` ends it. */
  set_symmetry(p: number, q: number, turns: boolean, plain: boolean): void;
  /** The curvature such a kaleidoscope needs: 1, 0 or -1. */
  symmetry_curvature(p: number, q: number): number;
  /** The copies on the surface shown in 3D, for the graphics card (see `readCopies` in `lib/spaceCopies.ts`). */
  space_copies(): Float32Array;
  /** The largest copies seen in a view as curves in the drawing, for a page without WebGL: packed, the mirrors with the ID 0. */
  symmetry_lines(view: number[], scale: number, most: number, front: number): Float64Array;
  /** Whether an exported picture leaves out copies that belong in it. */
  export_leaves_copies_out(): boolean;
  /** How far from the figure the 3D view shows copies. */
  set_symmetry_front(front: number): void;
  /** The three mirrors of the first tile and a point inside it; empty without a kaleidoscope. */
  symmetry_tile(): Float64Array;
  /** The magnification of the drawing, and the shares of the Klein disk, the half plane and the gnomonic view in it. */
  view_weights(): Float64Array;
  /** The copies seen in a view: the size below which there are none, then 12 numbers each, the largest first (see `lib/copies.ts`). */
  symmetry_copies(view: Float64Array | number[], scale: number, least: number, most: number): Float32Array;
  /** The curves of the figure in the document's coordinates: `[id, count, x0, y0, ...]`, one after another. */
  symmetry_runs(step: number): Float64Array;
  /** The insides of its polygons and sectors as triangles, packed the same way. */
  symmetry_fills(step: number, cells: number): Float64Array;
  /** The point of the figure of which a copy is seen near a place, no farther than `reach` in the plane: its ID and the matrix that leads there, or nothing. */
  symmetry_point(x: number, y: number, reach: number): Float64Array;
  /** The places of the figure of which a copy lies at `(x, y)`: `[x, y, scale, 9 numbers of the matrix]` each. */
  symmetry_sources(x: number, y: number): Float64Array;
  /** Where such a matrix takes `(x, y)`. */
  symmetry_moved(deck: Float64Array | number[], x: number, y: number): Float64Array;
  /** Twists the wormhole of the 3D view, from the catenoid (0) to the helicoid (1); it belongs to the view. */
  set_twist(twist: number): void;
  /** The curvature over the view `[x0, y0, x1, y1]` from -1 to 1, `rows` of `columns` from the lower left. */
  riemann_tint(view: Float64Array | number[], columns: number, rows: number): Float64Array;
  /** `[kind, size, twist, ...]` of the curved surface of the 3D view, then the nodes of its outline; empty when there is none. */
  surface_state(): Float64Array;
  /** That surface as a grid: how many places are in a row and in a turn, then `x, y, z` and the curvature of each, turn by turn. */
  surface_mesh(): Float64Array;
  /** `[id, count, x, y, mass, x0, y0, ...]`: each hole with the ring round which light circles it. */
  riemann_holes(): Float64Array;
  /** `[id, count, turn, ...]`: how far each line goes round each hole; it changes by a whole turn when the shortest way goes over to the other side. */
  riemann_sides(): Float64Array;
  /** Rays of light in the view `[x0, y0, x1, y1]`: polylines, each after a point `(NaN, 1)` or, for every other one, `(NaN, 0)`. */
  riemann_grid(view: Float64Array | number[], step: number, pixelsPerUnit: number): Float64Array;
  /** Inversive geometry: adds the objects only it has, a JSON list of their kinds, in one undo step. */
  add_inversive(kinds: string): Uint32Array;
  /** A flow between two new points of the picture. */
  place_flow(ax: number, ay: number, bx: number, by: number): number;
  /** The numbers of the circles that touch three circles or points. */
  touching_circles(to: Uint32Array | number[]): Uint8Array;
  /** How many circles a chain has and the angle of the first, or how deep a packing goes; one drag is one undo step. */
  set_circle_count(id: number, count: number, start: number): void;
  /** Moves the picture along the flow, from -1 to 1; the document does not change. */
  set_flow(flow: number, kind: FlowKind): void;
  /** Turns the Riemann sphere, taking what is under one direction `[x, y, z]` to another. */
  drag_ball(from: number[], to: number[]): void;
  /** Shows the picture `share` of the way back to where nothing is moved; at 1 it stays there. */
  settle_motion(share: number): void;
  /** The grid moved as the picture is, in the form of `riemann_grid`. */
  /** Circles at equal steps about a point or the middle, and the net of a Hilbert geometry, as `[count, strength, x, y, ...]`. */
  metric_rings(about: number | undefined, view: Float64Array | number[], step: number, finer: number, pixelsPerUnit: number, share: number): Float64Array;
  metric_grid(view: Float64Array | number[], step: number, finer: number, pixelsPerUnit: number): Float64Array;
  /** How many units of distance one unit of the picture is worth in view, where that is least. */
  metric_density(view: Float64Array | number[]): number;
  inversive_grid(view: Float64Array | number[], step: number, pixelsPerUnit: number): Float64Array;
  /** A line, segment, ray or circle through places `[x, y, ...]` of the picture; a NaN place is infinity. */
  inversive_preview(places: Float64Array | number[], kind: string, pixelsPerUnit: number): Float64Array;
  /** `[id, x, y, ...]`: where the points at infinity are marked on the edge of a view `[x0, y0, x1, y1]`. */
  rim_points(view: Float64Array | number[]): Float64Array;
  /** `[id, real, imaginary, ...]` of every cross-ratio that is defined. */
  cross_ratios(): Float64Array;
  riemann_preview(ax: number, ay: number, bx: number, by: number, kind: string, pixelsPerUnit: number): Float64Array;
  /** Glued surfaces: the meeting of two curves nearest a place; the rectangle and its copies; places taken into it. */
  add_graph_intersections(first: number, second: number, x: number, y: number): Uint32Array;
  add_intersection_near(first: number, second: number, x: number, y: number): number;
  glued_domain(): Float64Array;
  glued_wrap(x: number, y: number): Float64Array;
  glued_nearest(ax: number, ay: number, bx: number, by: number): Float64Array;
  glued_middle(ax: number, ay: number, bx: number, by: number): Float64Array;
  glued_preview(kind: string, ax: number, ay: number, bx: number, by: number): Float64Array;
  add_null_line(through: number, index: number): number;
  add_boost(point: number, center: number, rapidity: number): number;
  minkowski_circle_preview(cx: number, cy: number, x: number, y: number): Float64Array;
  /** Bends the plane to curvature `k`; what has no meaning there stops it, unless `remove` deletes it. */
  bend(k: number, elliptic: boolean, remove: boolean): BendReport;
  /** Takes the flat plane to another metric or other sides; what stands in the way stops it, unless `remove`. */
  switch_plane(plane: 'euclidean' | 'minkowski' | 'cayley_klein' | 'normed' | 'riemannian' | 'inversive' | 'torus' | 'mobius' | 'klein_bottle' | 'finite' | 'affine' | 'moulton' | 'double_torus' | 'tropical' | 'padic' | 'universe' | 'horizon' | 'laguerre' | 'car', remove: boolean): BendReport;
  /** At the ends of the Time slider: keeps a Cayley–Klein plane as the ordinary one it is there, or an ordinary one as a Cayley–Klein plane. */
  cross_time(elliptic: boolean, remove: boolean): BendReport;
  /** Cayley–Klein planes: chooses the signature (one drag is one undo step); reads it (`[k1, k2]`, empty elsewhere). */
  /** Returns how many lengths could not be kept. */
  set_signature(k1: number, k2: number): number;
  signature(): Float64Array;
  /** The absolute as a polyline `[x0, y0, ...]`, NaN between pieces; empty when it has no real point. */
  ck_absolute(pixelsPerUnit: number): Float64Array;
  /** The square grid as the conformal model bends it: a NaN and 0 or 1 before each line, 1 for every other one; empty in the chart. */
  ck_grid(step: number, reach: number, pixelsPerUnit: number): Float64Array;
  /** How far the two axes reach from the origin in the model shown, `[x, y]`. */
  ck_axis_ends(): Float64Array;
  /** The points outside the absolute, which have no metric. */
  ck_outside(): Uint32Array;
  /** The two light directions `[x0, y0, x1, y1]` at a point; empty where there are none. */
  ck_light(x: number, y: number): Float64Array;
  /** The circle with centre `(cx, cy)` through `(x, y)` as a polyline, NaN between pieces. */
  ck_circle_preview(cx: number, cy: number, x: number, y: number, pixelsPerUnit: number): Float64Array;
  /** Shows the plane at curvature `k` without changing the document; ended by `end_turn`. */
  bend_preview(k: number, elliptic: boolean): void;
  curvature_rim(): number | undefined;
  /** `[count, x0, y0, ...]` per line of the bent grid. */
  curvature_grid(extent: number, pixelsPerUnit: number): Float64Array;
  curvature_polar_grid(extent: number, pixelsPerUnit: number): Float64Array;
  /** `[id, count, x0, y0, ...]` per line or segment of a hyperbolic document. */
  hyperbolic_curves(pixelsPerUnit: number, tolerancePx: number): Float64Array;
  hyperbolic_angles(): Float64Array;
  hyperbolic_circle_preview(ends: number[], pixels_per_unit: number): Float64Array;
  hyperbolic_preview(ends: number[], kind: 'line' | 'segment' | 'ray', pixelsPerUnit: number, tolerancePx: number): Float64Array;
  begin_action(): void;
  move_point(id: number, x: number, y: number): void;
  /** `[moving, staying]`: the free objects that move when `ids` move as one, and those of them that are pinned or locked. */
  movable(ids: number[]): Uint32Array;
  /** Moves `ids` as one, by `(dx, dy)` from where the drag began. */
  move_many(ids: number[], dx: number, dy: number): void;
  end_live_move(ids: number[], dx: number, dy: number): void;
  delete_objects(ids: number[]): void;
  delete_object(id: number): void;
  undo(): boolean;
  redo(): boolean;
  can_undo(): boolean;
  can_redo(): boolean;
  export_svg(): string;
  /** `typeset`: the texts with formulas as the page lays them out (`lib/outlines.ts`). */
  export_text(format: 'svg' | 'tikz', theme: string, grid: boolean, axes: boolean, labels: boolean, typeset?: string): string;
  export_pdf(theme: string, grid: boolean, axes: boolean, labels: boolean, face: string, typeset?: string): Uint8Array;
  export_pdf_with_font(theme: string, grid: boolean, axes: boolean, labels: boolean, font: Uint8Array, typeset?: string): Uint8Array;
}

export interface PnmWasmModule {
  default(from: { module_or_path: Promise<Response> }): Promise<unknown>;
  PnmEngine: new () => PnmEngine;
}
