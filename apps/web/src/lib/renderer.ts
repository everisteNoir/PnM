import { joined, blended, foldsFlat, isCrease, WAY_DASH, type CornerCheck, type FoldedSheet, type PaperFace, type WayRun } from './paper';
import { BESIDE_SANS, laidText, paint, type Laid } from './formula';
import { NAME_MS, nameGlides, nameSpotNow, nextNames, smoothStep, type CurveName } from './curveNames';
import { CREST, CREST_END, CurveLayer, FRONT_PX, type CurveStroke, type Dot, type PathSink } from './glLayer';
import { Stack } from './layers';
import { behind, legible, legibleHex } from './ground';
import { belowColor, curvatureInk, fixedPoints, MANIM_GOLD, MANIM_INK, MANIM_TONES, regionTone, TONES, toneOf, wayColor } from './palette';
import type { Kaleidoscope } from './copies';
import type { PinDraw } from './pins';
import { EDGE } from './edgeFade';
import { pixelRatio } from './embed';
import { glow, lowQuality } from './quality';
import { CHOOSING, wholeCurve, type Lattice, type LatticeCurve, type LatticeFigure } from './lattice';
import { isManim, smooth } from './theme';
import { cornerText, measureNumber, measureText, type MeasureValue, type Nearest, type Quantity } from './measure';
import { isFilled, isInequality, isAngle, isPointObject, isStraight, isVector, type CircleGeometries, type PolyhedronNet, type DashKind, type ObjectStyle, type Construction, type GeometryObject, type PointPositions, type StraightGeometries, type Vec2 } from './types';

const WORLD_SCALE = 52;
/** Grid lines closer on screen than this are not drawn; they are at full strength twice as far apart. */
const GRID_PX = 34;
/** How many strengths grid lines are grouped into, each group one stroke. */
const GRID_LEVELS = 8;

/** Current circles (however defined). Set by the app whenever the construction changes, so the draw and hit-test code can stay pure per call. */
let circleShapes: CircleGeometries = new Map();
export function setCircleGeometries(circles: CircleGeometries): void { circleShapes = circles; }
export interface ArcShape { center: Vec2; radius: number; start: number; sweep: number; }
/** Arcs, sectors and semicircles; set by the app next to the circles. */
let arcShapes: Map<number, ArcShape> = new Map();
export function setArcGeometries(arcs: Map<number, ArcShape>): void { arcShapes = arcs; }
/** Outlines of ellipses, hyperbolas and parabolas (world coordinates). */
let conicShapes: Map<number, Vec2[]> = new Map();
export function setConicGeometries(conics: Map<number, Vec2[]>): void { conicShapes = conics; }
/** Current value and label position of every measurement, set by the app before each frame. */
let measureValues: Map<number, MeasureValue> = new Map();
export function setMeasurements(values: Map<number, MeasureValue>): void { measureValues = values; }
/** The arrows carried round polygons, by their measurement: `[x, y, dx, dy]` at each place of the way, `(dx, dy)` of length 1. */
let carried: ReadonlyMap<number, Float64Array> = new Map();
/** The regions of nearest places and the lines between neighbours, by their object. */
let diagrams: ReadonlyMap<number, Nearest> = new Map();
export function setNearest(next: ReadonlyMap<number, Nearest>): void { diagrams = next; }
export function setCarried(arrows: ReadonlyMap<number, Float64Array>): void { carried = arrows; }
/** Geodesics of a hyperbolic document as world-space polylines `[x0, y0, x1, y1, ...]`; null when the document is Euclidean. */
/** Whether the polylines are those of a spherical document: the unit circle is the equator, not a boundary at infinity. */
let sphericalView = false;
export function setSphericalView(on: boolean): void { sphericalView = on; }
/** The projective plane drawn as a disk: its rim is the line at infinity and opposite rim points are one point, so a point on it is drawn twice. */
let projectiveDisk = false;
export function setProjectiveDisk(on: boolean): void { projectiveDisk = on; }
/** The elliptic plane as a disk: opposite points of its rim are one point, so what leaves over it comes back opposite. */
let ellipticDisk = false;
export function setEllipticDisk(on: boolean): void { ellipticDisk = on; }
/** How far the axes reach from the origin, where the plane ends on the picture. */
let axisEnds: ArrayLike<number> = [Infinity, Infinity];
export function setAxisEnds(ends: ArrayLike<number> | null): void { axisEnds = ends ?? [Infinity, Infinity]; }
/** A plane of chosen curvature: its bent grid, `[count, strength, x0, y0, ...]` per line, the radius of its
 * equator (positive) or of its boundary (negative), the curvature itself, and whether nothing lies beyond the
 * equator, as in the elliptic plane. */
export interface BentPlane {
  grid: ArrayLike<number>; rim: number; k: number; closed: boolean;
  /** The polar grid (circles about the origin, lines through it) and how far it has taken the square grid's place, 0..1. */
  polar: ArrayLike<number>; polarMix: number;
}
let bent: BentPlane | null = null;
export function setBentPlane(plane: BentPlane | null): void { bent = plane; }
/** Where the same projective point is drawn a second time (the opposite place on the rim); null for a point inside the disk. */
function rimTwin(position: Vec2): Vec2 | null {
  return projectiveDisk && Math.hypot(position.x, position.y) > 1 - 1e-9 ? { x: -position.x, y: -position.y } : null;
}
/** The boundary of the model: the unit circle, the axis of the half plane, or a polyline (empty when there is none). */
let boundary: 'circle' | 'axis' | ArrayLike<number> = 'circle';
/** Points at infinity of the hyperbolic plane, which are drawn hollow wherever the model puts them. */
let idealPoints: ReadonlySet<number> = new Set();
/** A line about the figure that the model cannot say by drawing. */
let viewNote = '';
export function setModelView(next: 'circle' | 'axis' | ArrayLike<number>, ideal: ReadonlySet<number>, note: string): void { boundary = next; idealPoints = ideal; viewNote = note; }
let hyperbolicShapes: Map<number, Float64Array> | null = null;
/** A glued surface: its rectangle, how its sides are joined, and the place halfway along the short way between two others. */
export interface GluedView { width: number; height: number; twisted: boolean; strip: boolean; middle(a: Vec2, b: Vec2): Vec2 }
let glued: GluedView | null = null;
export function setGlued(view: GluedView | null): void { glued = view; }
/** The points of the curves of a finite plane, and the picture on its way to them. */
let finite: LatticeFigure | null = null;
let lattice: Lattice | null = null;
export function setLattice(figure: LatticeFigure | null, picture: Lattice | null): void { finite = figure; lattice = picture; }
/** The net of a solid, with the other places of the points on its cut edges, and the pair of cut edges that is pointed at. */
let net: PolyhedronNet | null = null;
let twins: Map<number, Vec2[]> = new Map();
let pointedCut: number | null = null;
export function setNet(next: PolyhedronNet | null, others: Map<number, Vec2[]> = new Map(), pointed: number | null = null): void { net = next; twins = others; pointedCut = pointed; }
/** How strongly each pair of cut edges is lit, and whether that is still changing. */
let cutLight: number[] = [];
let cutLightAt = 0;
export const netMoving = (): boolean => !!net && net.cuts.some((_, i) => Math.abs((cutLight[i] ?? 0) - (i === pointedCut ? 1 : 0)) > .01);
/** Which pair of cut edges is within reach of a place of the canvas. */
export function hitTestCut(x: number, y: number, width: number, height: number, view: CanvasView): number | null {
  let best: number | null = null, near = 14;
  net?.cuts.forEach(({ first, second }, i) => {
    for (const edge of [first, second]) {
      const [a, b] = edge.map((p) => screenPoint(p, width, height, view)), dx = b.x - a.x, dy = b.y - a.y;
      const t = Math.max(0, Math.min(1, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy)));
      const away = Math.hypot(x - a.x - t * dx, y - a.y - t * dy);
      if (away < near) { near = away; best = i; }
    }
  });
  return best;
}
/** A sheet of paper: its parts, the last on top, its front and back as `r,g,b`, and, while it is folded, where what is on it has come to and how far it is
 * folded. */
export interface PaperNow {
  faces: PaperFace[]; ink: [string, string]; folded: FoldedSheet | null; share: number;
  /** Whether it is folded at everything that is marked, and not at one crease alone. */
  all: boolean;
  /** The lines that are folded for good, in their parts. */
  creases: Map<number, WayRun[]>;
  /** How much of the creases is seen, and of the one whose fold is shown with its arrows. */
  shown: number; told: { id: number; share: number } | null;
  /** How far the faces between the creases show in two colours, and on the flat sheet those in the second one. */
  two: number; tint: Float64Array[];
  checks: CornerCheck[];
  /** The places round which the paper does not fold flat, while it is folded. */
  stiff: Vec2[];
}
let paper: PaperNow | null = null;
const creaseShare = (id: number): number => (paper ? Math.max(paper.shown, paper.told?.id === id ? paper.told.share : 0) : 1);
export function setPaper(next: PaperNow | null): void { paper = next; }
/** How much is left of each point that paper lies over, and whether that is still changing. */
const covers = new Map<number, number>();
let coversAt = 0, covering = false;
export const paperMoving = (): boolean => covering || judging;
/** Angles, measurements and the names of lines belong to the sheet as it is opened out: they are gone soon after it begins to fold. */
const calm = (): number => (paper ? Math.max(0, 1 - 5 * paper.share) : 1);
/** Every place a point is drawn in: also the opposite one on the rim of the projective disk, and the other copy of a cut edge. */
function spotsOf(id: number, position: Vec2): Vec2[] {
  const twin = rimTwin(position);
  return [position, ...(twin ? [twin] : []), ...(twins.get(id) ?? [])];
}
export function setHyperbolicCurves(curves: Map<number, Float64Array> | null): void { hyperbolicShapes = curves; }
/** The grid of light among black holes: polylines after a point `(NaN, 1)` for the lines that fade as they come close together,
 *  and after `(NaN, -s)` for those that are `s` strong. */
let lightGrid: ArrayLike<number> | null = null;
/** `strength`: how much of the ink that bent lines need to look as strong as straight ones they get. */
let lightGridStrength = 1;
export function setLightGrid(grid: ArrayLike<number> | null, strength = 1): void { lightGrid = grid; lightGridStrength = strength; }
/** The shape of distance in a normed plane or a Hilbert geometry: circles at equal steps, those that are leaving with what is
 *  left of them, and the net of a domain, each as runs `[count, strength, x, y, ...]`. */
export interface DistanceShape { net: ArrayLike<number>; rings: ArrayLike<number>; leaving: ArrayLike<number>; left: number }
let distanceShape: DistanceShape | null = null;
export function setDistanceShape(shape: DistanceShape | null): void { distanceShape = shape; }
/** A black hole: where it is, and the ring round which light circles it. */
export interface HoleShape { id: number; x: number; y: number; mass: number; ring: Float64Array }
/** The neck of a wormhole: the circle of this radius round the origin. */
let neck = 0;
export function setNeck(radius: number): void { neck = radius; }
/** The curvature over the view from -1 to 1, `rows` of `columns` from the lower left, shown `strength` strong. */
export interface Tint { values: ArrayLike<number>; columns: number; rows: number; strength: number }
let tint: Tint | null = null;
export function setTint(next: Tint | null): void { tint = next; }
let kaleidoscope: Kaleidoscope | null = null;
export function setKaleidoscope(now: Kaleidoscope | null): void { kaleidoscope = now; }
let holeShapes: readonly HoleShape[] = [];
/** Whether they are cosmic strings. */
let stringy = false;
export function setHoles(holes: readonly HoleShape[], strings = false): void { holeShapes = holes; stringy = strings; }
/** Decodes the engine's `[id, count, ...]` lists. */
export function readPacked(flat: Float64Array): Map<number, Float64Array> {
  const map = new Map<number, Float64Array>();
  for (let i = 0; i + 1 < flat.length; i += 2 + flat[i + 1]) map.set(flat[i], flat.subarray(i + 2, i + 2 + flat[i + 1]));
  return map;
}
/** The spacing of the square grid in world units, and how much of every other line is left before they go. */
export function gridStep(scale: number, least = 1): { step: number; finer: number } {
  const step = Math.max(least, 2 ** Math.ceil(Math.log2(GRID_PX / scale)));
  return { step, finer: Math.max(0, Math.min(1, (step * scale - GRID_PX) / GRID_PX)) };
}
/** Decodes the engine's flat `[id, count, x, y, ...]` list. */
export function readHyperbolicCurves(flat: ArrayLike<number>): Map<number, Float64Array> {
  const map = new Map<number, Float64Array>();
  for (let i = 0; i + 1 < flat.length;) {
    const id = flat[i], count = flat[i + 1];
    const points = new Float64Array(count * 2);
    for (let k = 0; k < count * 2; k++) points[k] = flat[i + 2 + k];
    map.set(id, points);
    i += 2 + count * 2;
  }
  return map;
}
/** The runs cut to what a `width` × `height` canvas shows, with `margin` pixels to spare. A run that reaches far past the
 * screen (a line of a chart, thousands of units long) would make its glow and its draw-in cover all of that length. */
/** One polyline cut to the view, as {@link clipRunsToView} cuts each curve. */
export function clipToView(run: ArrayLike<number>, view: CanvasView, width: number, height: number): Float64Array {
  return clipRunsToView(new Map([[0, run instanceof Float64Array ? run : Float64Array.from(run)]]), view, width, height).get(0) ?? new Float64Array();
}
export function clipRunsToView(runs: Map<number, Float64Array>, view: CanvasView, width: number, height: number, margin = 80): Map<number, Float64Array> {
  const scale = WORLD_SCALE * view.zoom;
  const left = (-width / 2 - margin - view.x) / scale, right = (width / 2 + margin - view.x) / scale;
  const top = (height / 2 + margin + view.y) / scale, bottom = (-height / 2 - margin + view.y) / scale;
  const out = new Map<number, Float64Array>();
  // What stays within a few screens is left whole, so a polygon keeps its outline for its fill.
  const far = 4 * Math.max(width, height) / scale;
  const near = (x: number, y: number) => !Number.isFinite(x) || (x > left - far && x < right + far && y > bottom - far && y < top + far);
  for (const [id, run] of runs) {
    let whole = true;
    for (let i = 0; whole && i + 1 < run.length; i += 2) whole = near(run[i], run[i + 1]);
    if (whole) { out.set(id, run); continue; }
    const kept: number[] = [];
    // Whether the last point kept is where this segment starts; a piece that does not go on from it is set apart.
    let open = false;
    const apart = () => { if (kept.length && Number.isFinite(kept[kept.length - 1])) kept.push(NaN, NaN); };
    for (let i = 0; i + 3 < run.length; i += 2) {
      const [x0, y0, x1, y1] = [run[i], run[i + 1], run[i + 2], run[i + 3]];
      if (!Number.isFinite(x0) || !Number.isFinite(x1)) { open = false; continue; }
      // Liang–Barsky: the part of the segment inside the rectangle.
      let lo = 0, hi = 1;
      const dx = x1 - x0, dy = y1 - y0;
      for (const [p, q] of [[-dx, x0 - left], [dx, right - x0], [-dy, y0 - bottom], [dy, top - y0]]) {
        if (p === 0) { if (q < 0) { lo = 1; hi = 0; } continue; }
        const r = q / p;
        if (p < 0) lo = Math.max(lo, r); else hi = Math.min(hi, r);
      }
      if (lo > hi) { open = false; continue; }
      if (!open || lo > 0) { apart(); kept.push(x0 + dx * lo, y0 + dy * lo); }
      kept.push(x0 + dx * hi, y0 + dy * hi);
      open = hi >= 1;
    }
    while (kept.length && !Number.isFinite(kept[kept.length - 1])) kept.length -= 2;
    if (kept.length >= 4) out.set(id, Float64Array.from(kept));
  }
  return out;
}
/**
 * An angle: its vertex, where the first arm leaves (radians), how far its arc opens
 * counter-clockwise, and what it measures (which is not the arc in a model that bends angles).
 */
export interface AngleShape { vertex: Vec2; first: number; sweep: number; size: number; /** Whether it is a right one. */ right: boolean; }
let hyperbolicAngleShapes: Map<number, AngleShape> = new Map();
export function setHyperbolicAngles(angles: Map<number, AngleShape>): void { hyperbolicAngleShapes = angles; }

/** Set for a document of spacetime: its angles as the engine reads them, each with its rapidity. */
let spacetime: Map<number, AngleShape> | null = null;
/** The dual of a projective figure, under the ids of its objects, and how far it is drawn (0..1). */
export interface DualFigure { points: PointPositions; straights: StraightGeometries; curves: Map<number, Vec2[]>; }
let dual: DualFigure | null = null;
let dualProgress = 1;
export function setDual(figure: DualFigure | null, progress = 1): void { dual = figure; dualProgress = progress; }
/** How steeply light runs through the origin: 1 in Minkowski spacetime, flatter as time becomes absolute; 0 where it does not run
 *  alike everywhere, and is not drawn. */
let lightSlope = 1;
export function setSpacetime(angles: Map<number, AngleShape> | null, slope = 1): void { spacetime = angles; lightSlope = slope; }

/** The absolute of a Cayley–Klein plane, `[x0, y0, ...]` with NaN between pieces, when it is shown. */
let absolute: ArrayLike<number> | null = null;
let absoluteAlpha = 1;
export function setAbsolute(curve: ArrayLike<number> | null, alpha = 1): void { absolute = curve; absoluteAlpha = alpha; }

/** The light cone at a chosen event: its two light directions, and since when it comes in (`show`) or goes. */
export interface LightCone { x: number; y: number; light: ArrayLike<number>; t0: number; show: boolean }
let cone: LightCone | null = null;
export const CONE_IN_MS = 260, CONE_OUT_MS = 170;
export function setLightCone(next: LightCone | null): void { cone = next; }
/** Whether the light cone is still fading in or out at `now`. */
export const coneMoving = (now: number): boolean => !!cone && now - cone.t0 < (cone.show ? CONE_IN_MS : CONE_OUT_MS);
/** Reads the engine's flat `[id, x, y, first, sweep, size, ...]` angle list. */
export function readHyperbolicAngles(flat: ArrayLike<number>): Map<number, AngleShape> {
  const map = new Map<number, AngleShape>();
  for (let i = 0; i + 6 < flat.length; i += 7) map.set(flat[i], { vertex: { x: flat[i + 1], y: flat[i + 2] }, first: flat[i + 3], sweep: flat[i + 4], size: flat[i + 5], right: flat[i + 6] > 0 });
  return map;
}
/** Screen polyline of a conic. */
function conicRun(id: number, width: number, height: number, view: CanvasView): Vec2[] {
  return (conicShapes.get(id) ?? []).map((p) => (Number.isFinite(p.x) ? screenPoint(p, width, height, view) : p));
}
/** The separate pieces of a conic (a hyperbola has two), split at NaN points. */
function conicPieces(run: Vec2[]): Vec2[][] {
  const pieces: Vec2[][] = [[]];
  for (const p of run) {
    if (Number.isFinite(p.x)) pieces[pieces.length - 1].push(p);
    else pieces.push([]);
  }
  return pieces.filter((piece) => piece.length > 1);
}
/** Returns flat [x, y, x, y...] samples of a function over a world x range. Set by the app. */
type FunctionSampler = (id: number, xMin: number, xMax: number, count: number) => Float64Array | null;
let functionSampler: FunctionSampler | null = null;
export function setFunctionSampler(sampler: FunctionSampler | null): void { functionSampler = sampler; }

/** The curve of an equation or the border of an inequality inside a world box: `[x, y, ...]`, with a NaN pair between two pieces. Set by the app. */
type ImplicitSampler = (id: number, xMin: number, yMin: number, xMax: number, yMax: number, cols: number, rows: number) => Float64Array | null;
/** The same for what some inequalities have in common: closed outlines. */
type RegionSampler = (ids: number[], xMin: number, yMin: number, xMax: number, yMax: number, cols: number, rows: number) => Float64Array | null;
/** The texture of it: the middles of the crosses on what is left out, then the strokes of the hatching, `gap` apart. */
type TextureSampler = (...at: [...Parameters<RegionSampler>, gap: number]) => Float64Array | null;
let implicitSampler: ImplicitSampler | null = null;
let textureSampler: TextureSampler | null = null;
let regionSampler: RegionSampler | null = null;
let implicitRevision = 0;
export function setImplicitSampler(sampler: ImplicitSampler | null): void { implicitSampler = sampler; }
export function setRegionSampler(region: RegionSampler | null, texture: TextureSampler | null): void { regionSampler = region; textureSampler = texture; }
/** Call when anything an equation depends on may have changed (the construction or a slider). */
export function invalidateImplicit(): void { implicitRevision++; }
let silentCurves: ReadonlySet<number> = new Set();
/** Equations that name something which is not defined now. Each keeps its last shape while it fades out. Set by the app. */
export function setSilentCurves(ids: ReadonlySet<number>): void { silentCurves = ids; }

/**
 * World-space samples are taken over a box larger than the screen and reused while the view stays inside
 * it, so panning (and the hover hit-test) costs no WebAssembly call; only zoom, resize or a document change resamples.
 */
const OVERSCAN = .25;
interface WorldCache { key: string; lo: Vec2; hi: Vec2; flat: Float64Array; screenKey: string; screen: Vec2[][]; }
const implicitCache = new Map<number, WorldCache>();
/** By the ids of the inequalities, joined with commas. */
const regionCache = new Map<string, WorldCache>(), textureCache = new Map<string, WorldCache>();
const functionCache = new Map<number, WorldCache>();

function viewBox(width: number, height: number, view: CanvasView) {
  const scale = WORLD_SCALE * view.zoom;
  return { scale, xMin: (-width / 2 - view.x) / scale, xMax: (width / 2 - view.x) / scale, yMax: (height / 2 + view.y) / scale, yMin: (height / 2 + view.y - height) / scale };
}
const inside = (cache: Pick<WorldCache, 'lo' | 'hi'>, box: ReturnType<typeof viewBox>) => box.xMin >= cache.lo.x && box.xMax <= cache.hi.x && box.yMin >= cache.lo.y && box.yMax <= cache.hi.y;

/** Screen runs of what `sample` finds in a world box, sampled again only when the view leaves that box. */
function sampledRuns<Key>(caches: Map<Key, WorldCache>, of: Key, width: number, height: number, view: CanvasView, sample: (lo: Vec2, hi: Vec2, cols: number, rows: number) => Float64Array | null | undefined): Vec2[][] {
  const box = viewBox(width, height, view);
  // While the machine lags the cells are twice as wide. Where a curve crosses them stays exact, so it hardly shows.
  const cell = lowQuality() ? 9 : 4.5;
  const key = `${width}|${height}|${view.zoom}|${implicitRevision}|${cell}`;
  let cache = caches.get(of);
  if (!cache || cache.key !== key || !inside(cache, box)) {
    // Zooming or editing resamples every frame, so sample tightly then; extra margin only once the view is just panning.
    const over = cache && cache.key === key ? OVERSCAN : 0;
    const mx = (box.xMax - box.xMin) * over, my = (box.yMax - box.yMin) * over;
    const lo = { x: box.xMin - mx, y: box.yMin - my }, hi = { x: box.xMax + mx, y: box.yMax + my };
    const cols = Math.min(500, Math.max(8, Math.ceil(width * (1 + 2 * over) / cell))), rows = Math.min(500, Math.max(8, Math.ceil(height * (1 + 2 * over) / cell)));
    let flat: Float64Array | null = null;
    try { flat = sample(lo, hi, cols, rows) ?? null; } catch { flat = null; }
    // A deleted curve is gone from the engine; keep drawing its last shape while it fades out.
    if (!flat && cache) return cache.screen;
    cache = { key, lo, hi, flat: flat ?? new Float64Array(0), screenKey: '', screen: [] };
    caches.set(of, cache);
  }
  const screenKey = `${view.x}|${view.y}`;
  if (cache.screenKey !== screenKey) {
    const runs: Vec2[][] = [];
    const flat = cache.flat;
    let run: Vec2[] = [];
    for (let i = 0; i + 1 < flat.length; i += 2) {
      if (Number.isFinite(flat[i])) run.push(screenPoint({ x: flat[i], y: flat[i + 1] }, width, height, view));
      else { runs.push(run); run = []; }
    }
    if (run.length) runs.push(run);
    cache.screen = runs;
    cache.screenKey = screenKey;
  }
  return cache.screen;
}

/** Screen runs of an equation's curve or an inequality's border. */
const implicitRuns = (id: number, width: number, height: number, view: CanvasView) =>
  sampledRuns(implicitCache, id, width, height, view, (lo, hi, cols, rows) => silentCurves.has(id) ? null : implicitSampler?.(id, lo.x, lo.y, hi.x, hi.y, cols, rows));
/** Screen outlines of the region of the inequality `id`. */
const regionRings = (id: number, width: number, height: number, view: CanvasView) =>
  sampledRuns(regionCache, String(id), width, height, view, (lo, hi, cols, rows) => silentCurves.has(id) ? null : regionSampler?.([id], lo.x, lo.y, hi.x, hi.y, cols, rows));
/** The middles of the crosses on what the inequalities `ids` leave out, then the strokes on what they have in common. */
const regionTexture = (ids: number[], width: number, height: number, view: CanvasView) =>
  sampledRuns(textureCache, ids.join(), width, height, view, (lo, hi, cols, rows) => ids.some((id) => silentCurves.has(id)) ? null : textureSampler?.(ids, lo.x, lo.y, hi.x, hi.y, cols, rows, HATCH_GAP / (WORLD_SCALE * view.zoom)));

/** Screen runs of a function graph, broken at undefined values and poles. */
function functionRuns(id: number, width: number, height: number, view: CanvasView): Vec2[][] {
  const box = viewBox(width, height, view);
  const key = `${width}|${height}|${view.zoom}|${implicitRevision}`;
  let cache = functionCache.get(id);
  // Only the x range matters for a function, so the box check ignores y.
  if (!cache || cache.key !== key || box.xMin < cache.lo.x || box.xMax > cache.hi.x) {
    const over = cache && cache.key === key ? OVERSCAN : 0;
    const mx = (box.xMax - box.xMin) * over;
    const lo = { x: box.xMin - mx, y: -Infinity }, hi = { x: box.xMax + mx, y: Infinity };
    let samples: Float64Array | null = null;
    try { samples = functionSampler?.(id, lo.x, hi.x, Math.min(2400, Math.max(60, Math.round(width * (1 + 2 * over) / 2)))) ?? null; } catch { samples = null; }
    // A deleted graph is gone from the engine; keep drawing its last shape while it fades out.
    if (!samples) return cache?.screen ?? [];
    cache = { key, lo, hi, flat: samples, screenKey: '', screen: [] };
    functionCache.set(id, cache);
  }
  const screenKey = `${view.x}|${view.y}`;
  if (cache.screenKey !== screenKey) {
    const runs: Vec2[][] = [];
    const samples = cache.flat;
    let run: Vec2[] = [];
    for (let i = 0; i < samples.length; i += 2) {
      const y = samples[i + 1];
      const p = Number.isFinite(y) ? screenPoint({ x: samples[i], y }, width, height, view) : null;
      const last = run[run.length - 1];
      if (!p || (last && Math.abs(p.y - last.y) > height * 2)) {
        if (run.length > 1) runs.push(run);
        run = [];
      }
      if (p) run.push(p);
    }
    if (run.length > 1) runs.push(run);
    cache.screen = runs;
    cache.screenKey = screenKey;
  }
  return cache.screen;
}

/** What lies under the graph `id` in a world box, `cols` places wide (`PnmEngine.graph_area`). Set by the app before each frame. */
type AreaSampler = (id: number, xMin: number, yMin: number, xMax: number, yMax: number, cols: number) => Float64Array | null;
let areaSampler: AreaSampler | null = null;
export function setAreaSampler(sampler: AreaSampler | null): void { areaSampler = sampler; }
interface AreaCache { key: string; lo: Vec2; hi: Vec2; flat: Float64Array; /** Which number is written at it and how it was asked for: another sum has other strips. */ says: string; /** The strips it had before, while they turn into the present ones. */ old: Float64Array | null; t0: number }
const areaCache = new Map<number, AreaCache>();
/** The engine joins strips narrower than this many pixels into one outline. */
const NARROW = 3;
/** How large the points are whose heights the strips of a sum have. */
const DOT = 3;
/** Milliseconds the strips of a sum take to turn into others. */
const AREA_MS = 200;

/** The outlines of a region, in the world, sampled again only when the document or the zoom changes or the view leaves its box. */
function areaShape({ id, kind }: GeometryObject, width: number, height: number, view: CanvasView, now: number): AreaCache | undefined {
  const box = viewBox(width, height, view);
  const key = `${width}|${height}|${view.zoom}|${implicitRevision}`;
  const cache = areaCache.get(id);
  if (cache && cache.key === key && inside(cache, box)) return cache;
  const over = cache && cache.key === key ? OVERSCAN : 0;
  const mx = (box.xMax - box.xMin) * over, my = (box.yMax - box.yMin) * over;
  const lo = { x: box.xMin - mx, y: box.yMin - my }, hi = { x: box.xMax + mx, y: box.yMax + my };
  const flat = silentCurves.has(id) ? null : areaSampler?.(id, lo.x, lo.y, hi.x, hi.y, Math.round(width * (1 + 2 * over) / (lowQuality() && !(kind.type === 'graph_area' && kind.data.sum) ? 6 : NARROW)));
  // A deleted region, or one without ends, keeps its last shape while it fades out.
  if (!flat) return cache;
  const says = `${measureValues.get(id)?.name} ${JSON.stringify(kind.data)}`;
  const turned = cache && cache.says !== says;
  const made = { key, lo, hi, flat, says, old: turned ? cache.flat : cache?.old ?? null, t0: turned ? now : cache?.t0 ?? 0 };
  areaCache.set(id, made);
  return made;
}

export interface CanvasView { x: number; y: number; zoom: number; }

/** A projective document reports a point at infinity this far out along its direction (the engine's `INFINITE_REACH`). */
const INFINITY_REACH = 1e8;
/** Nothing in a real view is this far out, so a position beyond it is a point at infinity. */
export const isAtInfinity = (point: Vec2): boolean => Math.max(Math.abs(point.x), Math.abs(point.y)) >= INFINITY_REACH / 2;

/** Where a point at infinity is drawn: on the rim of the view, in its direction from the middle, just inside the edge fade. */
function rimPoint(point: Vec2, width: number, height: number): Vec2 {
  const length = Math.hypot(point.x, point.y);
  const dx = point.x / length, dy = -point.y / length;
  const inset = Math.min(110, Math.min(width, height) * 0.3);
  const reach = Math.min(dx === 0 ? Infinity : (width / 2 - inset) / Math.abs(dx), dy === 0 ? Infinity : (height / 2 - inset) / Math.abs(dy));
  return { x: width / 2 + dx * reach, y: height / 2 + dy * reach };
}

function screenPoint(point: Vec2, width: number, height: number, view: CanvasView): Vec2 {
  if (isAtInfinity(point)) return rimPoint(point, width, height);
  const scale = WORLD_SCALE * view.zoom;
  return { x: width / 2 + view.x + point.x * scale, y: height / 2 + view.y - point.y * scale };
}

export function hitTestPoint(
  construction: Construction,
  positions: PointPositions,
  x: number,
  y: number,
  width: number,
  height: number,
  tolerance = 12,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
): number | null {
  let nearest: number | null = null;
  let nearestDistance = tolerance;
  for (const object of construction.objects) {
    if (!isPointObject(object) || object.hidden) continue;
    const position = positions.get(object.id);
    if (!position) continue;
    for (const spot of spotsOf(object.id, position)) {
      const p = screenPoint(spot, width, height, view);
      const distance = Math.hypot(x - p.x, y - p.y);
      if (distance < nearestDistance) {
        nearestDistance = distance;
        nearest = object.id;
      }
    }
  }
  return nearest;
}

/** Nearest line, segment, ray or circle within `tolerance` screen pixels of (x, y). */
export function hitTestCurve(
  construction: Construction,
  positions: PointPositions,
  straights: StraightGeometries,
  x: number,
  y: number,
  width: number,
  height: number,
  tolerance = 8,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
): number | null {
  let nearest: number | null = null;
  let nearestDistance = tolerance;
  for (const object of construction.objects) {
    if (object.hidden || (paper && isCrease(object) && creaseShare(object.id) < .5)) continue;
    let distance = Infinity;
    const dots = finite?.dots.get(object.id) ?? [];
    for (let i = 0; i < dots.length; i += 2) {
      const at = screenPoint({ x: dots[i], y: dots[i + 1] }, width, height, view);
      distance = Math.min(distance, Math.hypot(x - at.x, y - at.y));
    }
    const straight = straights.get(object.id), diagram = diagrams.get(object.id);
    if (diagram) {
      for (const run of diagram.runs) for (let i = 2; i < run.length; i += 2) {
        const a = screenPoint({ x: run[i - 2], y: run[i - 1] }, width, height, view), b = screenPoint({ x: run[i], y: run[i + 1] }, width, height, view);
        const dx = b.x - a.x, dy = b.y - a.y, t = Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy || 1)));
        distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
      }
    } else if (!straight && isVector(object)) {
      const ends = object.kind.data as { start: number; end: number };
      const p = positions.get(ends.start), q = positions.get(ends.end);
      if (!p || !q || hyperbolicShapes) continue;
      const at = screenPoint(p, width, height, view);
      if (!isZeroVector(at, screenPoint(q, width, height, view))) continue;
      distance = Math.abs(Math.hypot(x - at.x, y - at.y) - ZERO_RING);
    } else if (straight) {
      const pa = screenPoint(straight.origin, width, height, view);
      const pb = screenPoint(
        { x: straight.origin.x + straight.direction.x, y: straight.origin.y + straight.direction.y },
        width, height, view,
      );
      const dx = pb.x - pa.x;
      const dy = pb.y - pa.y;
      const lengthSquared = dx * dx + dy * dy;
      if (lengthSquared === 0) continue;
      const t = Math.min(straight.max, Math.max(straight.min, ((x - pa.x) * dx + (y - pa.y) * dy) / lengthSquared));
      distance = Math.hypot(x - (pa.x + dx * t), y - (pa.y + dy * t));
    } else if ((hyperbolicShapes?.has(object.id) && !isPointObject(object)) || object.kind.type === 'repeat') {
      const run = hyperbolicShapes?.get(object.id) ?? joined((paper?.creases.get(object.id) ?? []).map((part) => part.run));
      // A polygon's outline closes on itself.
      // A glued polygon comes as rings that each end where they began.
      const closed = !glued && (object.kind.type === 'polygon' || object.kind.type === 'sector') && run.length >= 4;
      let rim = false;
      for (let i = 2; i < run.length + (closed ? 2 : 0); i += 2) {
        const j = i % run.length;
        // A region of the elliptic disk is closed along the rim, where it has no side.
        if (!Number.isFinite(run[i - 2]) && (run[i - 1] === 1 || run[i - 1] === 2)) rim = run[i - 1] === 1;
        if (rim || !Number.isFinite(run[i - 2]) || !Number.isFinite(run[j])) continue;
        const a = screenPoint({ x: run[i - 2], y: run[i - 1] }, width, height, view), b = screenPoint({ x: run[j], y: run[j + 1] }, width, height, view);
        const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
        const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / l2));
        distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
      }
    } else if (object.kind.type === 'polygon') {
      if (hyperbolicShapes) continue; // it has no sides there
      const ring = object.kind.data.vertices.map((id) => positions.get(id));
      if (ring.some((corner) => !corner)) continue;
      const screen = ring.map((corner) => screenPoint(corner!, width, height, view));
      for (let i = 0; i < screen.length; i++) {
        const a = screen[i], b = screen[(i + 1) % screen.length];
        const dx = b.x - a.x, dy = b.y - a.y, lengthSquared = dx * dx + dy * dy;
        const t = lengthSquared === 0 ? 0 : Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / lengthSquared));
        distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
      }
    } else if (arcShapes.has(object.id)) {
      const arc = arcShapes.get(object.id)!;
      const pc = screenPoint(arc.center, width, height, view);
      let angle = Math.atan2(-(y - pc.y), x - pc.x) - arc.start;
      angle = ((angle % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2);
      if (angle <= arc.sweep) distance = Math.abs(Math.hypot(x - pc.x, y - pc.y) - arc.radius * WORLD_SCALE * view.zoom);
      else continue;
    } else if (conicShapes.has(object.id)) {
      for (const piece of conicPieces(conicRun(object.id, width, height, view))) for (let i = 1; i < piece.length; i++) {
        const a = piece[i - 1], b = piece[i];
        const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
        const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / l2));
        distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
      }
    } else if (object.kind.type === 'implicit') {
      if (silentCurves.has(object.id)) continue;
      for (const run of implicitRuns(object.id, width, height, view)) {
        for (let i = 1; i < run.length; i++) {
          const a = run[i - 1], b = run[i];
          const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
          const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / l2));
          distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
        }
      }
    } else if (object.kind.type === 'function') {
      for (const run of functionRuns(object.id, width, height, view)) {
        for (let i = 1; i < run.length; i++) {
          const a = run[i - 1], b = run[i];
          const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
          const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / l2));
          distance = Math.min(distance, Math.hypot(x - (a.x + dx * t), y - (a.y + dy * t)));
        }
      }
    } else if (circleShapes.has(object.id)) {
      const circle = circleShapes.get(object.id)!;
      const pc = screenPoint(circle.center, width, height, view);
      distance = Math.abs(Math.hypot(x - pc.x, y - pc.y) - circle.radius * WORLD_SCALE * view.zoom);
    } else if (!dots.length) {
      continue;
    }
    if (distance < nearestDistance) {
      nearestDistance = distance;
      nearest = object.id;
    }
  }
  return nearest;
}

/** How strong the axes are in space. */
export const AXIS_ALPHA = .28;
/** What the grid and the axes become before the plane is seen in space: `share` of the way there, how far the axes go from the origin
 * in that picture, in pixels (0 where it has none yet), and its floor, where it has one. */
export interface SpaceGround { share: number; reach: number; floor: ((context: CanvasRenderingContext2D) => void) | null }
/** The ways that the axes go when they are not level and upright: those of an affine plane. */
let axisWays: [Vec2, Vec2] | null = null;
export function setAxisWays(ways: [Vec2, Vec2] | null): void { axisWays = ways; }
/** `gridProgress` / `axesProgress` (0..1) animate toggling: the grid and axes spread out from the origin while fading in or out. */
export interface DisplayOptions { showGrid: boolean; showAxes: boolean; /** Without the words beside what is glued. */ bare?: boolean; gridProgress?: number; axesProgress?: number; /** What the grid is a grid of: another one takes the place of the last. */ gridOf?: string; ground?: SpaceGround | null; }
/** A rubber-band guide shown while the second point of a two-click tool is still to be chosen. */
export interface Preview { kind: 'line' | 'segment' | 'ray' | 'circle'; from: Vec2; to: Vec2; /** World-space polyline `[x0, y0, ...]` of the hyperbolic geodesic, when the preview is not a straight line. */ geodesic?: Float64Array; /** The circle as drawn in the disk (centre and radius in world units), when a hyperbolic circle is being made. */ ring?: { center: Vec2; radius: number }; }
export interface Pulse { x: number; y: number; t0: number; }
/** `reveals` maps an object id to the time its draw-in animation began. */
/** An object that was just deleted, kept for a moment so it can fade out instead of vanishing. */
export interface Ghost { t0: number; objects: GeometryObject[]; /** What its copies in a kaleidoscope are drawn from. */ figure?: Pick<Kaleidoscope, 'runs' | 'fills'>; positions: PointPositions; straights: StraightGeometries; circles: CircleGeometries; texts?: Map<number, Vec2>; shapes?: CurveShapes; }
/** The shapes the engine gave the curves, arcs, conics and angles drawn now. A ghost keeps them, so that a curve
 * of any geometry fades out in its last shape instead of vanishing with the engine's copy. */
export interface CurveShapes { curves: Map<number, Float64Array> | null; arcs: Map<number, ArcShape>; conics: Map<number, Vec2[]>; angles: Map<number, AngleShape>; spacetime: Map<number, AngleShape> | null; names: ReadonlyMap<number, CurveName>; marks: ReadonlyMap<number, LineMarks>; dual: DualFigure | null; finite: LatticeFigure | null; diagrams: ReadonlyMap<number, Nearest>; carried: ReadonlyMap<number, Float64Array>; }
export function curveShapes(): CurveShapes {
  return { curves: hyperbolicShapes, arcs: arcShapes, conics: conicShapes, angles: hyperbolicAngleShapes, spacetime, names: curveNames, marks: lineMarks, dual, finite, carried, diagrams };
}
function useShapes(shapes: CurveShapes): void {
  ({ curves: hyperbolicShapes, arcs: arcShapes, conics: conicShapes, angles: hyperbolicAngleShapes, spacetime, names: curveNames, marks: lineMarks, dual, finite, carried, diagrams } = shapes);
}
/** Visibility transitions: `show` fades the object in, otherwise out. Keyed by object id. */
export interface Fade { t0: number; show: boolean; }
export interface Extras {
  hoverId: number | null; preview: Preview | null; pulses: readonly Pulse[]; reveals: ReadonlyMap<number, number>; now: number;
  fades?: ReadonlyMap<number, Fade>; ghosts?: readonly Ghost[];
  /** Objects that were just picked: a spark of light runs once along each (id -> start time). */
  sweeps?: ReadonlyMap<number, number>;
  /** Arrows on their way round a polygon (the id of the measurement -> start time). */
  rounds?: ReadonlyMap<number, number>;
  /** Points of the 3D view seen from above, drawn faintly in the Oxy plane. */
  shadows?: readonly { x: number; y: number; z: number; label?: string }[];
  /** The pushpins of pinned points that show right now, by point. */
  pins?: ReadonlyMap<number, PinDraw>;
  /** Presentation opacity multipliers (0..1) for objects the timeline controls. */
  timeline?: ReadonlyMap<number, number>;
  /** Presentation: draw-in progress (0..1) of objects being drawn by a timeline step, and flash strength (0..1) of objects being indicated. */
  draw?: ReadonlyMap<number, number>;
  indicate?: ReadonlyMap<number, number>;
  /** Manim theme: how far each object is on its way to (1) or from (0) its picked or hovered look, while it moves. */
  levels?: ReadonlyMap<number, number>;
  /** Drawn last, over the figure. */
  over?: (context: CanvasRenderingContext2D) => void;
}
const NO_EXTRAS: Extras = { hoverId: null, preview: null, pulses: [], reveals: new Map(), now: 0 };

/** Milliseconds a deleted object takes to fade away, and a visibility change to cross-fade. */
export const GHOST_MS = 520;
export const FADE_MS = 380;
const DASH_PATTERNS: Record<DashKind, number[]> = { solid: [], dashed: [5, 3.5], dotted: [.1, 3], dash_dot: [5, 3, .1, 3] };
const isDefaultStyle = (style?: ObjectStyle) => !style || (!style.color && style.width === undefined && (!style.dash || style.dash === 'solid') && style.opacity === undefined && style.point_size === undefined && !style.arrow);
const rgbOf = (style?: ObjectStyle) => {
  const hex = style?.color;
  return hex && /^#[0-9a-f]{6}$/i.test(hex) ? legible(`${parseInt(hex.slice(1, 3), 16)},${parseInt(hex.slice(3, 5), 16)},${parseInt(hex.slice(5, 7), 16)}`) : inkRgb();
};

/** The colour an object is drawn in: its own, or white; the accent while it is selected or hovered and has none. */
const inkOf = (style: ObjectStyle | undefined, emphasised: boolean) => (emphasised && !style?.color ? accent() : rgbOf(style));

/** The points pinned by a constraint in the construction being drawn. */
let pinned: ReadonlySet<number> = new Set();
/** An object's style with the default colour of its kind filled in. An emphasised object keeps none, so it takes the accent. */
function toned(object: GeometryObject, emphasised = false): ObjectStyle | undefined {
  // The rays of a fan of light lie close together: thinner strokes keep them apart.
  if (object.kind.type === 'beam' && object.style?.width === undefined) object = { ...object, style: { ...object.style, width: (isManim() ? 1.6 : 1.1) + (emphasised ? .5 : 0) } };
  // The ways of a flow are drawn thin.
  if (object.kind.type === 'flow') object = { ...object, style: { ...object.style, width: object.style?.width ?? 1.1 } };
  if (object.style?.color || emphasised) return object.style;
  const color = toneOf(object, pinned, !!finite);
  return color ? { ...object.style, color } : object.style;
}

/** 0..1 opacity of an object right now: its own opacity times any show/hide transition. 0 means "do not draw". */
function visibility(object: GeometryObject, extras: Extras, lit: boolean): number {
  // The ways of a flow are the ground the figure stands on: as strong as in the 3D view.
  let alpha = object.style?.opacity ?? (object.kind.type === 'flow' ? .4 : 1);
  const fade = extras.fades?.get(object.id);
  if (fade) {
    const raw = Math.min(1, Math.max(0, (extras.now - fade.t0) / FADE_MS));
    // Appearing eases out; vanishing eases in and out, so there is no sudden drop at the start or a faint tail at the end.
    alpha *= isManim() ? (fade.show ? smooth(raw) : 1 - smooth(raw)) : fade.show ? easeOut(raw) : 1 - smoothStep(raw);
  } else if (object.hidden) {
    alpha = lit ? .3 : 0; // a hidden object can still be peeked at while selected
  }
  if (paper && paper.shown < 1 && !lit && isCrease(object)) alpha *= creaseShare(object.id);
  const timeline = extras.timeline?.get(object.id);
  return timeline === undefined ? alpha : alpha * timeline;
}

/** Milliseconds the spark of light takes to run along a picked object. */
export const SWEEP_MS = 900;
/** Milliseconds an arrow takes to be carried round a polygon. */
export const ROUND_MS = 4200;

/** Milliseconds a new object takes to draw itself in. */
export const REVEAL_MS = 1900;
/** Manim's default run time: how long Create, Write and the other Manim-style motions take. */
const MANIM_RUN_MS = 1000;
const easeInOut = (t: number) => t * t * (3 - 2 * t);
const easeOut = (t: number) => 1 - Math.pow(1 - t, 3.2);

/** The one colour of light that marks what you are touching: a selected, hovered or dragged object. */
export const ACCENT = legible('127,212,255');
/** In the Manim theme what you touch turns yellow, as Manim marks things. */
export const accent = () => (isManim() ? MANIM_GOLD : ACCENT);

/** The grid's colour and strength: faint starlight in Space, faint parchment lines in the Manim theme. */
const gridInk = (): [string, number] => (isManim() ? [MANIM_INK, .14] : [WHITE, .07]);

/** A grid as it was drawn last, so that it can still leave when another has come. */
interface GridPicture {
  /** Grids that bend into each other are of one kind. */
  kind: string;
  /** The curvature it is drawn at, how far it has come, and in which look and strength. */
  k: number; p: number; manim: boolean; ink: string; alpha: number;
  /** What it is made of; none of them, and it is the square grid. */
  light: ArrayLike<number> | null; net: ArrayLike<number> | null; bent: BentPlane | null; glued: GluedView | null;
}
function pictureOf(of: string, p: number): GridPicture {
  const [ink, full] = gridInk(), manim = isManim(), light = lightGrid, net = !light && distanceShape?.net.length ? distanceShape.net : null, plane = !light && !net ? bent : null;
  // The grid of a Cayley–Klein plane bends out of the square one of its chart.
  const own = light ? !of.startsWith('cayley_klein') && `light ${of}` : net && `net ${of}`;
  return {
    kind: `${manim}|${own || 'plane'}|${glued ? of : ''}`, k: plane?.k ?? 0, p, manim,
    ink, alpha: full * (light ? 1 + .35 * lightGridStrength : net ? 1.6 : 1), light, net, bent: plane, glued,
  };
}
/** How long a grid takes to come, or to go. */
export const GRID_MS = 1000;
let laidGrid: GridPicture | null | undefined, oldGrid: GridPicture | null = null, turnP = 1, turnAt = 0;
/** What comes is the grid of before seen in another way, and the pictures fade into each other: no wave goes out. */
export function keepGrid(): void { laidGrid = undefined; }
/** Whether one grid is taking the place of another. */
export const gridTurning = (): boolean => turnP < 1;
/** The grid to draw, the one that is leaving and how far the change between them has come. */
function followGrid(next: GridPicture | null, now: number): { now: GridPicture | null; old: GridPicture | null; turned: number } {
  // A slow frame, as the first one of a new geometry can be, does not swallow the change.
  turnP = Math.min(1, turnP + Math.min(48, now - turnAt) / GRID_MS);
  turnAt = now;
  const last = laidGrid, bends = last && next && last.kind === next.kind && Math.abs(last.k - next.k) < .3;
  // The first grid of all is there from the start, and one that is switched on or off comes and goes by itself.
  if (last !== undefined && last !== next && !bends && (last ? last.p > .05 || !!next : !!next)) {
    oldGrid = last && last.p > .05 ? { ...last, p: Math.min(last.p, turnP) } : null;
    turnP = 0;
  }
  laidGrid = next;
  if (turnP >= 1) oldGrid = null;
  return { now: next, old: oldGrid, turned: turnP };
}
/** The lines of the square grid that cross the canvas, in pixels, and how strong each is. */
function squareLines(manim: boolean, width: number, height: number, cx: number, cy: number, scale: number): { strength: number; line: number[] }[] {
  // Zoomed out, every other line fades away rather than the grid turning into a wash.
  const { step, finer } = gridStep(scale), spacing = step * scale, lines: { strength: number; line: number[] }[] = [];
  // Manim's NumberPlane: every other line is a faint one between the main lines.
  const own = (offset: number) => (Math.round(offset / spacing) % 2 ? (manim ? .3 * Math.max(.4, finer) : finer) : 1);
  for (let x = ((cx % spacing) + spacing) % spacing; x <= width; x += spacing) lines.push({ strength: own(x - cx), line: [Math.round(x) + .5, 0, Math.round(x) + .5, height] });
  for (let y = ((cy % spacing) + spacing) % spacing; y <= height; y += spacing) lines.push({ strength: own(y - cy), line: [0, Math.round(y) + .5, width, Math.round(y) + .5] });
  return lines;
}
/** Lines end at the boundary of the hyperbolic plane, and at the rim of the elliptic one. */
function clipToRim(context: CanvasRenderingContext2D | CurveLayer, plane: BentPlane, cx: number, cy: number, scale: number): void {
  if (plane.rim >= 0 && !plane.closed) return;
  if (context instanceof CurveLayer) { context.within(cx, cy, Math.abs(plane.rim) * scale); return; }
  context.beginPath();
  context.arc(cx, cy, Math.abs(plane.rim) * scale, 0, Math.PI * 2);
  context.clip();
}
/** A wave that goes out from the origin, `p` of its way: what is drawn stands behind it, or `out` in front of it. */
interface Front { p: number; out: boolean }
/** Into how many strengths a full line is parted while its grid moves; twice those of a grid that stands still, whose lines are at the odd ones. */
const MOVING_LEVELS = 2 * GRID_LEVELS;
/** How long the pieces are that lines are cut into to be brighter in one place than in another. */
const PIECE_PX = 26;
/**
 * What the lines of a grid are traced with, `at` a strength of so many `MOVING_LEVELS`.
 */
interface GridPen { at: (level: number) => Path2D; stroke: (ink: string, alpha: number) => void }
function gridPen(on: CanvasRenderingContext2D): GridPen {
  const paths: (Path2D | undefined)[] = [];
  return {
    at: (level) => (paths[level] ??= new Path2D()),
    stroke: (ink, alpha) => {
      on.lineWidth = 1;
      paths.forEach((path, level) => {
        on.strokeStyle = `rgba(${ink},${Math.min(1, alpha * level / MOVING_LEVELS)})`;
        on.stroke(path!);
      });
    },
  };
}
/** Strokes what a pen has traced of a grid, up to the sides of its surface or the rim of its plane. */
function strokeGrid(on: CanvasRenderingContext2D, pen: GridPen, grid: GridPicture, cx: number, cy: number, scale: number): void {
  on.save();
  if (grid.glued) clipToDomain(on, grid.glued, cx, cy, scale);
  if (grid.bent) clipToRim(on, grid.bent, cx, cy, scale);
  pen.stroke(grid.ink, grid.alpha);
  on.restore();
}
/**
 * A grid that is on its way. In Space it goes out from the origin like a ripple with a soft edge and a brighter crest; in the
 * Manim look each line draws itself from its middle to both ends, those near the origin first. Short pieces keep its moving light consistent.
 */
function drawMovingGrid(on: CanvasRenderingContext2D, grid: GridPicture, fronts: Front[], near: number, far: number, width: number, height: number, cx: number, cy: number, scale: number): void {
  // The square grid gives way to the polar one in the same manner as the plane takes on positive curvature, and back again.
  const mix = grid.bent?.polarMix ?? 0;
  if (grid.bent && mix > 0 && mix < 1) {
    for (const out of [true, false]) drawMovingGrid(on, { ...grid, bent: { ...grid.bent, polarMix: out ? 0 : 1 } }, [...fronts, { p: mix, out }], near, far, width, height, cx, cy, scale);
    return;
  }
  const pen = gridPen(on), { at } = pen;
  /** How far the edge of a wave has come, in pixels. */
  const reachOf = (p: number): number => near + easeInOut(p) * (far - near + CREST_END * FRONT_PX);
  /** Draws one line, `points` in pixels, that is `strength` strong once it has come. */
  const lay = (points: number[], strength: number): void => {
    const full = Math.max(0, Math.ceil(strength * GRID_LEVELS) * 2 - 1);
    if (!full || points.length < 4) return;
    // A line that runs far out is cut to the canvas first: it would fall into no end of pieces, or take too long to draw itself.
    if (points.some((v) => Math.abs(v) > 6 * Math.max(width, height) + 200)) {
      const cut = clipToView(points, { x: -width / 2, y: height / 2, zoom: 1 / WORLD_SCALE }, width, height);
      let run: number[] = [];
      for (let i = 0; i < cut.length; i += 2) if (Number.isNaN(cut[i])) { lay(run, strength); run = []; } else run.push(cut[i], cut[i + 1]);
      lay(run, strength);
      return;
    }
    if (grid.manim) { create(points, full); return; }
    let last = 0, path: PathSink | null = null;
    for (let i = 2; i + 1 < points.length; i += 2) {
      const [ax, ay, bx, by] = [points[i - 2], points[i - 1], points[i], points[i + 1]], pieces = Math.max(1, Math.ceil(Math.hypot(bx - ax, by - ay) / PIECE_PX));
      for (let n = 0; n < pieces; n++) {
        const mid = (n + .5) / pieces, d = Math.hypot(ax + (bx - ax) * mid - cx, ay + (by - ay) * mid - cy);
        let light = 1;
        for (const { p, out } of fronts) {
          const behind = (reachOf(p) - d) / FRONT_PX, come = easeInOut(Math.max(0, Math.min(1, behind)));
          light *= out ? 1 - come : come + (behind > 0 && behind < CREST_END ? CREST * Math.sin(Math.PI * behind / CREST_END) ** 2 : 0);
        }
        const level = Math.round(full * light);
        if (!level) { path = null; continue; }
        if (!path || level !== last) { path = at(level); path.moveTo(ax + (bx - ax) * n / pieces, ay + (by - ay) * n / pieces); last = level; }
        path.lineTo(ax + (bx - ax) * (n + 1) / pieces, ay + (by - ay) * (n + 1) / pieces);
      }
    }
  };
  const create = (points: number[], full: number): void => {
    // Where the line is nearest to the origin is its middle; a circle about the origin is drawn from one place both ways round.
    let whole = 0, middle = 0, nearest = Infinity;
    const until: number[] = [0];
    for (let i = 2; i + 1 < points.length; i += 2) {
      const [ax, ay, bx, by] = [points[i - 2], points[i - 1], points[i], points[i + 1]], length = Math.hypot(bx - ax, by - ay);
      const t = length ? Math.max(0, Math.min(1, ((cx - ax) * (bx - ax) + (cy - ay) * (by - ay)) / length ** 2)) : 0, d = Math.hypot(ax + (bx - ax) * t - cx, ay + (by - ay) * t - cy);
      if (d < nearest - .5) { nearest = d; middle = whole + t * length; }
      until.push(whole += length);
    }
    const end = points.length - 2, round = Math.hypot(points[0] - points[end], points[1] - points[end + 1]) < 1;
    if (round) middle = whole / 2;
    let drawn = 1, light = 1;
    for (const { p, out } of fronts) {
      const come = easeInOut(Math.max(0, Math.min(1, (p - .55 * Math.min(1, Math.max(0, nearest - near) / (far - near))) / .45)));
      if (out) light *= 1 - come; else drawn = Math.min(drawn, come);
    }
    const level = Math.round(full * light);
    if (!level || drawn <= 0) return;
    const from = middle * (1 - drawn), to = middle + (whole - middle) * drawn, path = at(level);
    let down = false;
    for (let i = 1; i < until.length; i++) {
      const [a, b] = [until[i - 1], until[i]];
      if (b < from || a > to || b === a) continue;
      const place = (l: number): [number, number] => { const t = (l - a) / (b - a); return [points[2 * i - 2] + (points[2 * i] - points[2 * i - 2]) * t, points[2 * i - 1] + (points[2 * i + 1] - points[2 * i - 1]) * t]; };
      if (!down) { path.moveTo(...place(Math.max(a, from))); down = true; }
      path.lineTo(...place(Math.min(b, to)));
    }
  };
  const runs = (flat: ArrayLike<number>): void => {
    for (let i = 0; i < flat.length;) {
      const count = flat[i++], strength = flat[i++];
      let points: number[] = [];
      for (let k = 0; k < count; k++, i += 2) {
        if (Number.isFinite(flat[i])) { points.push(cx + flat[i] * scale, cy - flat[i + 1] * scale); continue; }
        lay(points, strength);
        points = [];
      }
      lay(points, strength);
    }
  };
  if (grid.light) {
    const { finer } = gridStep(scale);
    let points: number[] = [], strength = 1;
    for (let i = 0; i + 1 < grid.light.length; i += 2) {
      if (Number.isFinite(grid.light[i])) { points.push(cx + grid.light[i] * scale, cy - grid.light[i + 1] * scale); continue; }
      lay(points, strength);
      points = [];
      const mark = grid.light[i + 1];
      strength = mark < 0 ? -mark : mark === 1 ? (grid.manim ? .3 * Math.max(.4, finer) : finer) : 1;
    }
    lay(points, strength);
  } else if (grid.net) runs(grid.net);
  else if (grid.bent) runs(mix ? grid.bent.polar : grid.bent.grid);
  else for (const { strength, line } of squareLines(grid.manim, width, height, cx, cy, scale)) lay(line, strength);
  strokeGrid(on, pen, grid, cx, cy, scale);
}

/** The lettering of the drawing: the system face, or Computer Modern (KaTeX's) in the Manim theme, a little larger. */
export function uiFont(px: number, style = ''): string {
  const face = isManim() ? `${Math.round(px * 1.2)}px KaTeX_Main, "Latin Modern Roman", "CMU Serif", serif` : `${px}px system-ui, sans-serif`;
  return style ? `${style} ${face}` : face;
}

/** Pre-rendered soft glows (one per colour), stamped with drawImage: far cheaper than a gradient or shadowBlur per object. */
const glowSprites = new Map<string, HTMLCanvasElement>();
function stampGlow(context: CanvasRenderingContext2D, x: number, y: number, radius: number, alpha: number, rgb = WHITE): void {
  const light = glow();
  if (light > .01) stampSprite(context, x, y, radius, alpha * light, rgb);
}

function stampSprite(context: CanvasRenderingContext2D, x: number, y: number, radius: number, alpha: number, rgb: string): void {
  let sprite = glowSprites.get(rgb);
  if (!sprite) {
    sprite = document.createElement('canvas');
    sprite.width = sprite.height = 64;
    const g = sprite.getContext('2d')!;
    const gradient = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    gradient.addColorStop(0, `rgba(${rgb},1)`);
    gradient.addColorStop(.25, `rgba(${rgb},.35)`);
    gradient.addColorStop(1, `rgba(${rgb},0)`);
    g.fillStyle = gradient;
    g.fillRect(0, 0, 64, 64);
    glowSprites.set(rgb, sprite);
  }
  const outer = context.globalAlpha; // keep any fade the caller set
  context.globalAlpha = outer * alpha;
  context.drawImage(sprite, x - radius, y - radius, radius * 2, radius * 2);
  context.globalAlpha = outer;
}

const WHITE = legible('255,255,255');
/** Light in spacetime; the absolute, the line at infinity and the arrows of a glued side; what a hole or a neck gives off. */
const LIGHT = legible('255,209,128'), AMBER = legible('217,164,65');
/** The dual of a projective figure, as in the 3D view (`DUAL_COLOR` in the engine). */
const DUAL = '#f07a8c';
const starlight = () => legible(isManim() ? '242,178,94' : '255,201,138');
/** The ink of lines, points, names and axes: white in Space, parchment cream in the Manim theme. */
const inkRgb = () => (isManim() ? MANIM_INK : WHITE);
const MANIM_JADE = rgbOf({ color: MANIM_TONES.line });

export function drawConstruction(
  canvas: HTMLCanvasElement,
  construction: Construction,
  pointPositions: PointPositions,
  straights: StraightGeometries,
  selectedId: number | null,
  display: DisplayOptions,
  view: CanvasView = { x: 0, y: 0, zoom: 1 },
  highlightIds: ReadonlySet<number> = new Set(),
  extras: Extras = NO_EXTRAS,
): void {
  // Layers: higher ones are drawn later (in front); the sort is stable, so equal layers keep their order.
  if (construction.objects.some((o) => o.layer)) construction = { ...construction, objects: [...construction.objects].sort((p, q) => (p.layer ?? 0) - (q.layer ?? 0)) };
  // On the way back from the 3D view the canvas is shown smaller than it is: its own size counts, not the one it is shown in.
  if (parked.of !== construction) parked = { of: construction, points: new Set(construction.geometry?.family === 'car' ? construction.objects.flatMap(({ kind }) => (kind.type === 'built' && kind.data.what === 'car' ? kind.data.of : [])) : []) };
  const rect = canvas.getBoundingClientRect(), shrunk = Math.abs(rect.width - canvas.clientWidth) > 1;
  const width = shrunk ? canvas.clientWidth : rect.width, height = shrunk ? canvas.clientHeight : rect.height;
  if (width < 1 || height < 1) return;

  const dpr = Math.max(1, Math.min(pixelRatio(), 2));
  const pixelWidth = Math.round(width * dpr);
  const pixelHeight = Math.round(height * dpr);
  if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
    canvas.width = pixelWidth;
    canvas.height = pixelHeight;
  }

  const front = canvas.getContext('2d');
  if (!front) return;
  pinned = fixedPoints(construction.constraints);
  front.setTransform(dpr, 0, 0, dpr, 0, 0);

  const cx = width / 2 + view.x;
  const cy = height / 2 + view.y;
  const scale = WORLD_SCALE * view.zoom;

  // Transparent: the cosmos canvas behind provides the black sky and the stars.
  front.clearRect(0, 0, width, height);
  const layer = curveLayer(), stack = Stack.of(canvas);
  stack.begin(width, height, dpr);
  layer?.begin(width, height, dpr);
  /** What the curves lie over is drawn on the canvas behind their layer. */
  const below = (): CanvasRenderingContext2D => (layer ? stack.back() : front);
  // The grid and the axes are on the layer too, unless the strong fills of the Manim theme hide them.
  const ruled = (isManim() && construction.objects.some((o) => o.style?.arrow || isFilled(o) || o.kind.type === 'graph_area' || isInequality(o))) || paper ? null : layer;

  if (tint && tint.strength > .002) drawTint(below(), tint, width, height, cx, cy, scale);
  const gridP = display.showGrid ? display.gridProgress ?? 1 : 0, { share = 0, reach = 0, floor } = display.ground ?? {};
  if (floor && share > 0) {
    // The one grid fades into the other: the lines they share stay where they are.
    const on = below();
    on.save();
    on.globalAlpha = share;
    floor(on);
    on.restore();
    on.save();
    on.globalAlpha = 1 - share;
  }
  const { now: laid, old: gone, turned } = followGrid(gridP > 0 ? pictureOf(display.gridOf ?? '', gridP) : null, performance.now());
  /** From the origin of the grid to the nearest and the farthest place of the canvas. */
  const span = (): [number, number] => [Math.hypot(Math.max(0, -cx, cx - width), Math.max(0, -cy, cy - height)), Math.hypot(Math.max(cx, width - cx), Math.max(cy, height - cy))];
  if (gone) {
    // One grid takes the place of the other as a wave goes out from the origin; with none to come, the old one goes back there.
    const [near, far] = span(), stay = Math.min(gone.p, laid ? 1 : 1 - turned);
    if (stay > 0) drawMovingGrid(below(), gone, [{ p: stay, out: false }, ...(laid ? [{ p: turned, out: true }] : [])], near, far, width, height, cx, cy, scale);
  }
  if (laid && (turned < 1 || gridP < 1 || (laid.bent && laid.bent.polarMix > 0 && laid.bent.polarMix < 1))) {
    const [near, far] = span();
    drawMovingGrid(below(), laid, [{ p: Math.min(turned, gridP), out: false }], near, far, width, height, cx, cy, scale);
  } else if (laid) {
    const on = below(), pen = gridPen(on);
    if (laid.light) {
      // Rays of light that ran side by side far away: the square grid they are without a hole.
      const { finer } = gridStep(scale), between = Math.round((isManim() ? .3 * Math.max(.4, finer) : finer) * MOVING_LEVELS);
      let line = pen.at(MOVING_LEVELS), down = false;
      for (let i = 0; i + 1 < laid.light.length; i += 2) {
        const x = laid.light[i], y = laid.light[i + 1];
        if (!Number.isFinite(x)) { line = pen.at(y < 0 ? Math.round(-y * MOVING_LEVELS) : y === 1 ? between : MOVING_LEVELS); down = false; continue; }
        if (down) line.lineTo(cx + x * scale, cy - y * scale);
        else line.moveTo(cx + x * scale, cy - y * scale);
        down = true;
      }
    } else if (laid.net) traceRuns(pen, laid.net, cx, cy, scale);
    else if (laid.bent) traceRuns(pen, laid.bent.polarMix ? laid.bent.polar : laid.bent.grid, cx, cy, scale);
    else for (const { strength, line: [x0, y0, x1, y1] } of squareLines(isManim(), width, height, cx, cy, scale)) {
      const level = Math.ceil(strength * GRID_LEVELS) * 2 - 1;
      if (level < 0) continue;
      const line = pen.at(level);
      line.moveTo(x0, y0);
      line.lineTo(x1, y1);
    }
    strokeGrid(on, pen, laid, cx, cy, scale);
  }

  if (gridP > 0.002 && distanceShape) {
    const ink = rgbOf({ color: (isManim() ? MANIM_TONES : TONES).circle }), full = (isManim() ? .5 : .3) * Math.min(1, gridP * 1.6);
    const rings = (runs: ArrayLike<number>, alpha: number) => { const pen = gridPen(below()); traceRuns(pen, runs, cx, cy, scale); pen.stroke(ink, alpha); };
    if (distanceShape.left > .002) rings(distanceShape.leaving, full * distanceShape.left);
    rings(distanceShape.rings, full);
  }

  if (floor && share > 0) below().restore();

  const axesP = display.showAxes ? easeInOut(display.axesProgress ?? 1) : 0;
  if (axesP > 0.002) {
    // The axes stretch out from the origin in both directions.
    const half = Math.max(width, height) * axesP, pen = ruled ?? canvasPen(below()), left = 1 - share;
    // At negative curvature the plane, and its axes with it, ends at the boundary; the elliptic one at its rim.
    const end = bent && (bent.rim < 0 || bent.closed) ? Math.min(half, Math.abs(bent.rim) * scale) : half;
    const endX = Math.min(end, axisEnds[0] * scale), endY = Math.min(end, axisEnds[1] * scale);
    // Manim's axes are plain white and as strong as any line.
    const style = plainStroke(inkRgb(), (isManim() ? 1.6 : 1.2) * left + share, (isManim() ? .8 : .3) * Math.min(1, axesP * 1.6) * left + AXIS_ALPHA * share);
    // In space they go one way only, and not as far: from the sides of the picture each end is drawn in to there.
    for (const way of axisWays ?? []) {
      // Far enough to cross the picture from wherever the origin is.
      const far = (Math.hypot(width, height) + Math.hypot(cx - width / 2, cy - height / 2)) * axesP / Math.hypot(way.x, way.y);
      pen.beginPath();
      pen.moveTo(cx - way.x * far, cy + way.y * far);
      pen.lineTo(cx + way.x * far, cy - way.y * far);
      pen.stroke(style);
    }
    if (!axisWays) {
      pen.beginPath();
      pen.moveTo(cx + (Math.max(0, cx - endX) - cx) * left, cy);
      pen.lineTo(cx + (Math.min(width, cx + endX) - cx) * left + reach * share, cy);
      pen.stroke(style);
      pen.beginPath();
      pen.moveTo(cx, cy + (Math.min(height, cy + endY) - cy) * left);
      pen.lineTo(cx, cy + (Math.max(0, cy - endY) - cy) * left - reach * share);
      pen.stroke(style);
    }
  }

  if (spacetime) {
    // Light through the origin, stretching out with the axes, and the names of the two directions.
    if (axesP > 0.002 && share < 1) {
      const there = Math.min(1, axesP * 1.6) * (1 - share), far = (Math.abs(view.x) + Math.abs(view.y) + width + height) * axesP;
      // Light runs at `lightSlope`: as time becomes absolute it lies down flat.
      const rise = far * Math.min(1, lightSlope), run = lightSlope && far * Math.min(1, 1 / Math.max(lightSlope, 1e-9)), context = below();
      context.beginPath();
      context.setLineDash([3, 7]);
      context.moveTo(cx - run, cy + rise);
      context.lineTo(cx + run, cy - rise);
      context.moveTo(cx - run, cy - rise);
      context.lineTo(cx + run, cy + rise);
      context.lineWidth = 1.2;
      context.strokeStyle = `rgba(${LIGHT},${.34 * there})`;
      context.stroke();
      context.setLineDash([]);
      // The system's italic face is used nowhere else, and loading it would stop the picture for a sixth of a second.
      // The upright one is there already: it is slanted here.
      context.font = isManim() ? uiFont(13, 'italic') : uiFont(13);
      context.textAlign = 'center';
      context.textBaseline = 'middle';
      context.fillStyle = `rgba(${inkRgb()},${.55 * there})`;
      const name = (letter: string, x: number, y: number) => {
        context.save();
        context.translate(x, y);
        if (!isManim()) context.transform(1, 0, -.2, 1, 0, 0);
        context.fillText(letter, 0, 0);
        context.restore();
      };
      name('x', width - 18, Math.max(14, Math.min(height - 14, cy - 12)));
      // At the foot of the axis: the top belongs to the dock and the status line.
      name('t', Math.max(14, Math.min(width - 14, cx + 12)), height - 20);
      context.textAlign = 'start';
      context.textBaseline = 'alphabetic';
    }
  }

  if (cone) {
    // The light cone of the chosen event: what can be reached in time faintly warm, the rest faintly cool.
    const age = extras.now - cone.t0;
    const t = Math.min(1, Math.max(0, age / (cone.show ? CONE_IN_MS : CONE_OUT_MS)));
    const strength = cone.show ? t * t * (3 - 2 * t) : 1 - t * t * (3 - 2 * t);
    if (strength > 0.002 && cone.light.length === 4) {
      const at = { x: cx + cone.x * scale, y: cy - cone.y * scale };
      const reach = width + height + Math.abs(view.x) + Math.abs(view.y);
      const arm = (dx: number, dy: number) => {
        const length = Math.hypot(dx, dy) || 1;
        return { x: at.x + dx / length * reach, y: at.y - dy / length * reach };
      };
      const context = below();
      // The engine orders the two light directions so that the wedge between them is the time-like one.
      const [ax, ay, bx, by] = [cone.light[0], cone.light[1], cone.light[2], cone.light[3]];
      const wedges: [number, number, number, number, boolean][] = [
        [ax, ay, bx, by, true], [-ax, -ay, -bx, -by, true], [bx, by, -ax, -ay, false], [-bx, -by, ax, ay, false],
      ];
      for (const [ux, uy, vx, vy, timeLike] of wedges) {
        const p = arm(ux, uy), q = arm(vx, vy);
        context.beginPath();
        context.moveTo(at.x, at.y);
        context.lineTo(p.x, p.y);
        context.lineTo(q.x, q.y);
        context.closePath();
        context.fillStyle = timeLike ? `rgba(${LIGHT},${.055 * strength})` : `rgba(140,180,255,${.035 * strength})`;
        context.fill();
      }
      context.beginPath();
      context.setLineDash([4, 6]);
      for (const [dx, dy] of [[ax, ay], [bx, by]]) {
        const p = arm(dx, dy), q = arm(-dx, -dy);
        context.moveTo(p.x, p.y);
        context.lineTo(q.x, q.y);
      }
      context.lineWidth = 1.1;
      context.strokeStyle = `rgba(${LIGHT},${.5 * strength})`;
      context.stroke();
      context.setLineDash([]);
    }
  }

  if (absolute && absolute.length >= 4) {
    // The absolute of a Cayley–Klein plane: thin, and broken where the engine puts a NaN between its pieces.
    // Cut to the view first: its lines reach far past the screen, and a dashed stroke costs its whole length.
    const shown = clipToView(absolute, view, width, height), context = ruled ?? canvasPen(below());
    context.beginPath();
    let pen = false;
    for (let i = 0; i + 1 < shown.length; i += 2) {
      const x = shown[i], y = shown[i + 1];
      if (!Number.isFinite(x) || !Number.isFinite(y)) { pen = false; continue; }
      const px = cx + x * scale, py = cy - y * scale;
      if (pen) context.lineTo(px, py); else context.moveTo(px, py);
      pen = true;
    }
    context.stroke({ ...plainStroke(AMBER, 1.1, .62 * absoluteAlpha), dash: [6, 5] });
  }

  /** A circle about the origin that a plane ends at, with one even tint inside, or, dashed, one that is only a guide. */
  const drawRim = (radius: number, guide: boolean, strength: number): void => {
    const pen = ruled ?? canvasPen(below()), tint = .028 * strength;
    pen.beginPath();
    pen.arc(cx, cy, radius, 0, Math.PI * 2);
    if (!guide && ruled) ruled.dot({ x: cx, y: cy, size: radius, rgb: inkRgb(), alpha: tint, glow: 0, glowAlpha: 0, ring: 0, ringRgb: inkRgb(), ringAlpha: 0, hollow: null });
    else if (!guide) { below().fillStyle = `rgba(${inkRgb()},${tint})`; below().fill(); }
    pen.stroke({ ...plainStroke(inkRgb(), 1.2, (guide ? .22 : .38) * strength), dash: guide ? [5, 6] : undefined });
  };

  if (bent && bent.rim !== 0) {
    // The boundary of the hyperbolic plane, or the equator of the sphere: both come in from infinity as the
    // curvature leaves 0, and both gather strength gradually, so that nothing appears at once.
    const radius = Math.abs(bent.rim) * scale;
    const near = Math.min(1, Math.abs(bent.k) / .4), strength = near * near * (3 - 2 * near);
    drawRim(radius, bent.rim > 0, strength);
  }
  if (hyperbolicShapes && boundary === 'axis') {
    // The half plane: the plane is what lies above the axis, which is its boundary at infinity.
    const context = below();
    context.fillStyle = `rgba(${inkRgb()},.028)`;
    context.fillRect(0, 0, width, Math.max(0, Math.min(height, cy)));
    context.beginPath();
    context.moveTo(0, cy);
    context.lineTo(width, cy);
    context.lineWidth = 1.2;
    context.strokeStyle = `rgba(${inkRgb()},.38)`;
    context.stroke();
  } else if (hyperbolicShapes && (boundary === 'circle' || boundary.length > 0)) {
    // The Poincaré disk: the boundary circle is not part of the plane, so it is drawn faint and thin. On the sphere the same circle is the equator, a guide only, and nothing is outside it.
    // While one model turns into another the boundary comes from the engine, bending from the one into the other.
    const context = below();
    context.beginPath();
    if (boundary === 'circle') context.arc(cx, cy, scale, 0, Math.PI * 2);
    else if (typeof boundary !== 'string') {
      let pen = false;
      for (let i = 0; i < boundary.length; i += 2) {
        if (!Number.isFinite(boundary[i])) { pen = false; continue; }
        if (pen) context.lineTo(cx + boundary[i] * scale, cy - boundary[i + 1] * scale);
        else context.moveTo(cx + boundary[i] * scale, cy - boundary[i + 1] * scale);
        pen = true;
      }
    }
    if (projectiveDisk) {
      // The projective plane: the rim is the line at infinity, in amber like the equator of its sphere model.
      context.fillStyle = `rgba(${inkRgb()},.02)`;
      context.fill();
      context.lineWidth = 1.6;
      context.strokeStyle = `rgba(${AMBER},.62)`;
      context.stroke();
      if (!display.bare && cy - scale > 22) {
        context.fillStyle = `rgba(${AMBER},.7)`;
        context.font = uiFont(11);
        context.textAlign = 'center';
        context.fillText('line at infinity · opposite points are one', cx, cy - scale - 9);
        context.textAlign = 'start';
      }
    } else {
      const guide = sphericalView || ellipticDisk;
      if (guide) context.setLineDash([5, 6]);
      else { context.fillStyle = `rgba(${inkRgb()},.028)`; context.fill(); }
      context.lineWidth = 1.2;
      context.strokeStyle = `rgba(${inkRgb()},${guide ? .22 : .38})`;
      context.stroke();
      // Below the disk, clear of the dock.
      if (!display.bare && ellipticDisk && boundary === 'circle' && cy + scale < height - 24) {
        context.fillStyle = `rgba(${inkRgb()},.45)`;
        context.font = uiFont(11);
        context.textAlign = 'center';
        context.fillText('opposite points of the rim are one', cx, cy + scale + 17);
        context.textAlign = 'start';
      }
    }
    context.setLineDash([]);
  }
  if (viewNote) {
    const context = below();
    context.fillStyle = `rgba(${inkRgb()},.55)`;
    context.font = uiFont(11);
    context.textAlign = 'center';
    context.fillText(viewNote, width / 2, height - 64);
    context.textAlign = 'start';
  }

  if (net) drawNet(below(), net, width, height, view);

  // Curves first so points always sit on top of them.
  const margin = 40;
  const lit = (id: number) => selectedId === id || highlightIds.has(id) || extras.hoverId === id;
  covering = false;
  if (paper) drawPaper(below(), paper, construction, extras, lit, width, height, view); else covers.clear();
  const maps: SceneMaps = { positions: pointPositions, straights, circles: circleShapes };
  // Ordinary curves share one path and three strokes per colour, however many there are; only highlighted,
  // styled, fading or still-animating curves are drawn one by one. That keeps thousands of objects cheap.
  const special: GeometryObject[] = [];
  const shared = new Map<string | undefined, GeometryObject[]>();
  for (const object of lattice ? [] : construction.objects) {
    if (isPointObject(object) || object.kind.type === 'text') continue;
    const fading = extras.fades?.has(object.id);
    if (object.hidden && !fading && !lit(object.id)) continue;
    if (silentCurves.has(object.id) && !fading) continue;
    if (lit(object.id) || extras.levels?.has(object.id) || extras.timeline?.has(object.id) || extras.reveals.has(object.id) || fading || object.hidden || paper?.creases.has(object.id) || (paper && paper.shown < 1 && isCrease(object)) || object.kind.type === 'polygon' || isFilled(object) || object.kind.type === 'beam' || object.kind.type === 'flow' || !isDefaultStyle(object.style)) special.push(object);
    else {
      const tone = toneOf(object, pinned);
      const group = shared.get(tone);
      if (group) group.push(object); else shared.set(tone, [object]);
    }
  }
  // Fills go first, under every stroke, so a polygon never dulls a line or circle drawn across it.
  if (!hyperbolicShapes) drawRegions(below, construction, extras, width, height, view);
  if (diagrams.size) for (const object of construction.objects) drawNearest(below(), object, lit(object.id), visibility(object, extras, lit(object.id)), revealProgress(extras, object.id), width, height, view);
  if (!paper?.folded) for (const object of special) if (isFilled(object)) drawFill(below(), maps, object, width, height, view, revealProgress(extras, object.id), lit(object.id), visibility(object, extras, lit(object.id)));
  drawAreas(below, construction, extras, width, height, view, lit);
  if (neck > 0) drawNeck(below(), cx, cy, neck * scale);
  for (const hole of holeShapes) if (!construction.objects.some((o) => o.id === hole.id && o.hidden)) {
    if (stringy) drawString(below(), hole, width, height, view);
    else drawHole(below(), ruled, hole, width, height, view);
  }
  const pen: Pen = layer ?? canvasPen(front);
  if (kaleidoscope && !(layer && drawCopies(layer, kaleidoscope, construction, extras, lit, cx, cy, scale))) drawCopiesPlainly(below(), kaleidoscope, construction, extras, lit, cx, cy, scale);
  drawDual(pen, (dot) => (layer ? layer.dot(dot) : drawDot(front, dot)), construction.objects, extras, width, height, view, lit);
  if (lattice) drawLattice(pen, (dot) => (layer ? layer.dot(dot) : drawDot(front, dot)), lattice, construction.objects, extras, width, height, view, lit);
  for (const [color, group] of shared) {
    pen.beginPath();
    for (const object of group) traceCurve(pen, maps, object, width, height, view, 1, null);
    pen.stroke(strokeOf(false, color ? { color } : undefined));
  }
  let batch: string | null = null;
  for (const object of special) {
    const on = lit(object.id), alpha = visibility(object, extras, on);
    // On the layer, neighbours of one style that are doing nothing are stroked together.
    const parts = paper?.creases.get(object.id);
    const still = layer && !parts && !on && !object.hidden && !object.style?.arrow && !extras.levels?.has(object.id) && !extras.timeline?.has(object.id) && !extras.reveals.has(object.id)
      && !extras.draw?.has(object.id) && !extras.indicate?.has(object.id) && !extras.sweeps?.has(object.id) && !extras.fades?.has(object.id);
    const key = still ? JSON.stringify([toned(object), alpha]) : null;
    if (layer && batch !== null && key !== batch) { const [style, faded] = JSON.parse(batch); layer.stroke(strokeOf(false, style ?? undefined), Math.min(1, faded)); }
    if (key !== null) {
      if (key !== batch) pen.beginPath();
      if (alpha > .003) traceCurve(pen, maps, object, width, height, view, 1, null);
    } else for (const part of parts ?? [null]) {
      drawCurve(pen, maps, part?.way ? foldedWay(object, part.way) : object, width, height, view, revealProgress(extras, object.id), on, alpha * (part?.alpha ?? 1), sweepProgress(extras, object.id), extras.indicate?.get(object.id) ?? 0, extras.levels?.get(object.id), part?.run);
    }
    batch = key;
  }
  if (layer && batch !== null) { const [style, faded] = JSON.parse(batch); layer.stroke(strokeOf(false, style ?? undefined), Math.min(1, faded)); }
  // Under the points; an arrowhead is as strong as its line, so it may as well be drawn before it.
  for (const object of special) {
    if (!object.style?.arrow || object.kind.type !== 'segment') continue;
    const alpha = visibility(object, extras, lit(object.id)), progress = revealProgress(extras, object.id);
    if (alpha <= .003 || progress <= 0) continue;
    drawArrowhead(pen, maps, object, width, height, view, Math.min(1, alpha), progress);
  }
  if (extras.preview) drawPreview(pen, extras.preview, width, height, view);
  for (const object of construction.objects) drawGrown(pen, maps, object, width, height, view, revealProgress(extras, object.id), lit(object.id), visibility(object, extras, lit(object.id)));
  const context = front;
  const dots: [Dot, GeometryObject, number][] = [];
  const light = glow();
  for (const object of construction.objects) {
    if (!isPointObject(object) || !pointPositions.has(object.id)) continue; // a derived point with no current solution is not drawn
    const alpha = visibility(object, extras, lit(object.id)) * (covers.get(object.id) ?? 1);
    if (alpha <= .003) continue;
    // A new point grows out of its centre in the Manim theme (its Create); Space marks it with rings instead.
    const grow = isManim() ? revealProgress(extras, object.id) : 1;
    for (const dot of dotsOf(pointPositions, object, width, height, lit(object.id), view, margin, alpha, extras.indicate?.get(object.id) ?? 0, grow, light)) {
      if (layer) { layer.dot(dot); dots.push([dot, object, grow]); }
      else { drawDot(context, dot); setNameInk(context); drawPointName(context, dot, object, grow); context.globalAlpha = 1; }
    }
  }
  layer?.finish();
  drawChosen(context);
  if (lineMarks.size) for (const object of construction.objects) {
    if (lineMarks.has(object.id)) drawLineMarks(context, object, calm() * visibility(object, extras, lit(object.id)) * revealProgress(extras, object.id), lit(object.id), width, height, view);
  }
  drawNames(context, dots, width, height, dpr, !!layer);
  if (curveNames.size) for (const object of construction.objects) {
    if (curveNames.has(object.id)) drawCurveName(context, object, calm() * visibility(object, extras, lit(object.id)) * revealProgress(extras, object.id), width, height, view);
  }
  if (calm() > .003) {
    drawAngles(context, construction, width, height, view, lit);
    if (carried.size) for (const object of construction.objects) {
      const start = extras.rounds?.get(object.id);
      if (carried.has(object.id)) drawCarried(context, object, calm() * visibility(object, extras, lit(object.id)), extras.draw?.get(object.id) ?? (start === undefined ? 1 : Math.min(1, Math.max(0, (extras.now - start) / ROUND_MS))), revealProgress(extras, object.id), width, height, view);
    }
    drawMeasures(context, construction, width, height, view, lit);
    if (paper) drawChecks(context, paper.checks, construction, extras, width, height, view, lit);
  }
  if (paper?.stiff.length) drawStiff(context, paper, width, height, view);
  for (const object of construction.objects) {
    const world = object.kind.type === 'text' ? textPositions.get(object.id) : undefined;
    // A new text fades in as the other objects draw themselves in.
    // In the Manim theme it is written instead (Manim's Write).
    const shown = revealProgress(extras, object.id);
    if (world) drawText(context, object, screenPoint(world, width, height, view), lit(object.id), visibility(object, extras, lit(object.id)) * (isManim() ? 1 : Math.min(1, 2 * shown)), isManim() ? shown : 1);
  }
  drawGhosts(context, extras, width, height, view, margin);
  drawShadows(context, extras, width, height, view);
  drawPulses(context, extras.pulses, extras.now, width, height, view);
  if (glued) drawDomain(context, glued, height, cx, cy, scale, display.bare);
  if (lattice) drawDomain(context, { width: 2 * lattice.side, height: 2 * lattice.side, twisted: false, strip: false }, height, cx, cy, scale, display.bare);

  drawConstraintMarks(context, construction, pointPositions, width, height, view);
  if (extras.pins?.size) drawPins(context, construction, pointPositions, extras, width, height, view);
  drawSelectionHandles(context, construction, pointPositions, selectedId, width, height, view);
  extras.over?.(context);
  // The dissolve at the edge of the screen stays however slow the machine is, in both themes.
  layer?.fadeEdges(EDGE);
  stack.end(layer ? [layer.canvas] : []);
}

function clipToDomain(context: CanvasRenderingContext2D | CurveLayer, surface: GluedView, cx: number, cy: number, scale: number): void {
  const wide = surface.width / 2 * scale, high = surface.height / 2 * scale;
  if (context instanceof CurveLayer) { context.inside(cx - wide, cy - high, cx + wide, cy + high); return; }
  context.beginPath();
  context.rect(cx - wide, cy - high, 2 * wide, 2 * high);
  context.clip();
}

/** The small picture the curvature is painted in, what it shows, and the colours from the most negative curvature to the most positive. */
let tintPicture: { canvas: HTMLCanvasElement; of: ArrayLike<number>; manim: boolean; colours: Uint32Array } | null = null;
/** So many colours on either side of no curvature. */
const TINTS = 255;
function tintColours(): Uint32Array {
  const bytes = new Uint8ClampedArray(4 * (2 * TINTS + 1));
  for (let i = -TINTS; i <= TINTS; i++) bytes.set([...curvatureInk(Math.sign(i) || 1), 105 * Math.abs(i / TINTS) ** .7], 4 * (i + TINTS));
  return new Uint32Array(bytes.buffer);
}
/** The plane coloured by its curvature: a small picture, one pixel for each value, stretched smoothly over the view. */
function drawTint(context: CanvasRenderingContext2D, { values, columns, rows, strength }: Tint, width: number, height: number, cx: number, cy: number, scale: number): void {
  tintPicture ??= { canvas: document.createElement('canvas'), of: [], manim: isManim(), colours: tintColours() };
  const { canvas } = tintPicture;
  if (tintPicture.of !== values || tintPicture.manim !== isManim()) {
    if (tintPicture.manim !== isManim()) tintPicture.colours = tintColours();
    tintPicture.of = values;
    tintPicture.manim = isManim();
    canvas.width = columns;
    canvas.height = rows;
    // Kept in main memory: on the graphics card every new picture would first be read back from there.
    const ink = canvas.getContext('2d', { willReadFrequently: true })!, image = ink.createImageData(columns, rows);
    const pixels = new Uint32Array(image.data.buffer), { colours } = tintPicture;
    for (let row = 0, i = 0; row < rows; row++) {
      let at = (rows - 1 - row) * columns;
      for (let column = 0; column < columns; column++) pixels[at++] = colours[Math.round((values[i++] + 1) * TINTS)];
    }
    ink.putImageData(image, 0, 0);
  }
  context.save();
  if (glued) clipToDomain(context, glued, cx, cy, scale);
  context.globalAlpha = strength;
  context.imageSmoothingEnabled = true;
  context.imageSmoothingQuality = 'high';
  context.drawImage(canvas, 0, 0, width, height);
  context.restore();
}

/** The neck of a wormhole: the shortest circle round it, and the light it seems to give off. */
function drawNeck(context: CanvasRenderingContext2D, cx: number, cy: number, radius: number): void {
  if (radius < 1) return;
  const light = starlight(), strength = Math.min(1, radius / 14);
  const from = radius * .55, to = radius * 1.7, at = (radius - from) / (to - from);
  const glow = context.createRadialGradient(cx, cy, from, cx, cy, to);
  glow.addColorStop(0, `rgba(${light},0)`);
  glow.addColorStop(at * .7, `rgba(${light},${.06 * strength})`);
  glow.addColorStop(at, `rgba(${light},${.26 * strength})`);
  glow.addColorStop(at + (1 - at) * .3, `rgba(${light},${.06 * strength})`);
  glow.addColorStop(1, `rgba(${light},0)`);
  context.fillStyle = glow;
  context.beginPath();
  context.arc(cx, cy, to, 0, Math.PI * 2);
  context.arc(cx, cy, from, 0, Math.PI * 2, true);
  context.fill();
  context.beginPath();
  context.arc(cx, cy, radius, 0, Math.PI * 2);
  context.lineWidth = isManim() ? 2.4 : 1.6;
  context.strokeStyle = `rgba(${light},${.85 * strength})`;
  context.stroke();
}

/** A black hole: the dark inside of its ring, which hides the grid on the layer too, and the light it gathers round itself. The ring is drawn as a curve. */
function drawHole(context: CanvasRenderingContext2D, grid: CurveLayer | null, hole: HoleShape, width: number, height: number, view: CanvasView): void {
  const at = screenPoint(hole, width, height, view);
  const ring = Array.from({ length: hole.ring.length / 2 }, (_, i) => screenPoint({ x: hole.ring[2 * i], y: hole.ring[2 * i + 1] }, width, height, view));
  const reach = Math.max(...ring.map((p) => Math.hypot(p.x - at.x, p.y - at.y)));
  if (!(reach > .3) || at.x + 3 * reach < 0 || at.y + 3 * reach < 0 || at.x - 3 * reach > width || at.y - 3 * reach > height) return;
  const light = starlight();
  const glow = context.createRadialGradient(at.x, at.y, reach * .9, at.x, at.y, reach * 3);
  const strength = Math.min(1, reach / 12);
  glow.addColorStop(0, `rgba(${light},${.3 * strength})`);
  glow.addColorStop(.18, `rgba(${light},${.13 * strength})`);
  glow.addColorStop(.5, `rgba(${light},${.035 * strength})`);
  glow.addColorStop(1, `rgba(${light},0)`);
  context.fillStyle = glow;
  context.beginPath();
  context.arc(at.x, at.y, reach * 3, 0, Math.PI * 2);
  context.fill();
  const dark = context.createRadialGradient(at.x, at.y, 0, at.x, at.y, reach);
  dark.addColorStop(0, 'rgba(0,0,0,1)');
  dark.addColorStop(.72, 'rgba(0,0,0,.97)');
  dark.addColorStop(1, 'rgba(0,0,0,.8)');
  context.fillStyle = dark;
  context.beginPath();
  for (const p of ring) context.lineTo(p.x, p.y);
  context.closePath();
  context.fill();
  grid?.erase(ring.flatMap(({ x, y }) => [x, y]), .95);
}

/** A cosmic string, seen from its end: a point of light in a ring that is open by the part of a turn that is missing. */
function drawString(context: CanvasRenderingContext2D, string: HoleShape, width: number, height: number, view: CanvasView): void {
  const at = screenPoint(string, width, height, view), size = isManim() ? 13 : 12;
  if (at.x + 40 < 0 || at.y + 40 < 0 || at.x - 40 > width || at.y - 40 > height) return;
  const light = starlight(), strength = Math.min(1, string.mass / .06), half = Math.PI * string.mass;
  for (const [radius, alpha] of [[30, .025], [22, .035], [15, .05], [9, .09]]) {
    context.beginPath();
    context.arc(at.x, at.y, radius, 0, Math.PI * 2);
    context.fillStyle = `rgba(${light},${alpha * strength})`;
    context.fill();
  }
  context.beginPath();
  context.arc(at.x, at.y, size, half, 2 * Math.PI - half);
  context.lineWidth = isManim() ? 2.4 : 1.6;
  context.strokeStyle = `rgba(${light},${.85 * strength})`;
  context.stroke();
  // The two edges that are one.
  context.beginPath();
  for (const side of [-half, half]) { context.moveTo(at.x + 5 * Math.cos(side), at.y + 5 * Math.sin(side)); context.lineTo(at.x + size * Math.cos(side), at.y + size * Math.sin(side)); }
  context.lineWidth = 1;
  context.strokeStyle = `rgba(${light},${.5 * strength})`;
  context.stroke();
}

interface SceneMaps { positions: PointPositions; straights: StraightGeometries; circles: CircleGeometries; }

/**
 * The sides of an octagon whose opposite sides are glued, as runs with NaN between them: dashed, for they are crossed, with one to
 * four arrowheads, as many on a side as on the one that it is glued to.
 */
export function drawSides(context: CanvasRenderingContext2D, runs: ArrayLike<number>, screen: (at: Vec2) => Vec2): void {
  const sides: Vec2[][] = [[]];
  for (let i = 0; i + 1 < runs.length; i += 2) {
    if (Number.isFinite(runs[i])) sides[sides.length - 1].push(screen({ x: runs[i], y: runs[i + 1] }));
    else if (sides[sides.length - 1].length) sides.push([]);
  }
  const all = sides.filter((side) => side.length > 1);
  context.save();
  context.lineCap = context.lineJoin = 'round';
  for (const [k, side] of all.entries()) {
    context.beginPath();
    for (const at of side) context.lineTo(at.x, at.y);
    context.setLineDash([7, 6]);
    context.lineWidth = 1.2;
    context.strokeStyle = `rgba(${inkRgb()},.38)`;
    context.stroke();
    context.setLineDash([]);
    context.lineWidth = 1.8;
    context.strokeStyle = `rgba(${AMBER},.85)`;
    const from = side[Math.floor((side.length - 1) / 2)], to = side[Math.floor((side.length - 1) / 2) + 1], long = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    const [dx, dy] = [(to.x - from.x) / long, (to.y - from.y) / long], heads = k % 4 + 1, mid = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
    context.beginPath();
    for (let i = 0; i < heads; i++) {
      const off = 7 * (i - (heads - 1) / 2), x = mid.x + dx * off, y = mid.y + dy * off;
      context.moveTo(x - dx * 8 - dy * 5, y - dy * 8 + dx * 5);
      context.lineTo(x, y);
      context.lineTo(x - dx * 8 + dy * 5, y - dy * 8 - dx * 5);
    }
    context.stroke();
  }
  context.restore();
}

/**
 * Where a picture of spacetime ends or changes (see `edges` of `planes::horizon`): a horizon, the middle of a hole and the
 * border of a diagram, each after a mark with its kind, and how strongly it is seen. `cut` leaves of a line what is on the screen.
 */
export function drawEdges(context: CanvasRenderingContext2D, runs: Float64Array, screen: (at: Vec2) => Vec2, cut: (run: Float64Array) => Float64Array): void {
  const looks = [{ ink: inkRgb(), alpha: .6, width: 1.5, dash: [7, 6] }, { ink: legible(isManim() ? '210,75,46' : '240,122,140'), alpha: .9, width: 2.6, dash: [] }, { ink: inkRgb(), alpha: .34, width: 1.2, dash: [] }];
  context.save();
  context.lineCap = context.lineJoin = 'round';
  for (let i = 0; i + 3 < runs.length;) {
    const { ink, alpha, width, dash } = looks[runs[i + 1]], strength = runs[i + 2];
    context.setLineDash(dash);
    context.lineWidth = width;
    context.strokeStyle = `rgba(${ink},${alpha * strength})`;
    const start = i += 4;
    while (i + 1 < runs.length && Number.isFinite(runs[i])) i += 2;
    // A line goes on far beyond the screen, with thousands of dashes; those that are left stay where they are on it.
    const run = cut(runs.slice(start, i)), begins = screen({ x: runs[start], y: runs[start + 1] }), enters = screen({ x: run[0], y: run[1] });
    context.lineDashOffset = Math.hypot(enters.x - begins.x, enters.y - begins.y) % 13;
    context.beginPath();
    for (let k = 0, apart = false; k + 1 < run.length; k += 2) {
      const at = screen({ x: run[k], y: run[k + 1] });
      if (apart) context.moveTo(at.x, at.y); else if (Number.isFinite(at.x)) context.lineTo(at.x, at.y);
      apart = !Number.isFinite(at.x);
    }
    context.stroke();
  }
  context.restore();
}

/**
 * The rectangle that is the whole surface: nothing is drawn beyond it, and arrows on its sides say how they are
 * glued (arrows that point the same way meet head to head).
 */
function drawDomain(context: CanvasRenderingContext2D, surface: Omit<GluedView, 'middle'>, height: number, cx: number, cy: number, scale: number, bare = false): void {
  const w = surface.width / 2 * scale, h = surface.height / 2 * scale;
  context.save();
  context.lineWidth = 1.2;
  const side = (x0: number, y0: number, x1: number, y1: number, joined: boolean) => {
    context.beginPath();
    context.moveTo(cx + x0, cy + y0);
    context.lineTo(cx + x1, cy + y1);
    // A side that is glued is crossed, one that is not ends the surface.
    context.setLineDash(joined ? [7, 6] : []);
    context.strokeStyle = `rgba(${inkRgb()},${joined ? .3 : .55})`;
    context.stroke();
  };
  side(-w, -h, w, -h, !surface.strip);
  side(-w, h, w, h, !surface.strip);
  side(-w, -h, -w, h, true);
  side(w, -h, w, h, true);
  context.setLineDash([]);
  context.strokeStyle = `rgba(${AMBER},.85)`;
  context.lineWidth = 1.8;
  context.lineCap = 'round';
  context.lineJoin = 'round';
  const head = (x: number, y: number, dx: number, dy: number) => {
    context.beginPath();
    context.moveTo(cx + x - dx * 9 - dy * 5, cy + y - dy * 9 + dx * 5);
    context.lineTo(cx + x, cy + y);
    context.lineTo(cx + x - dx * 9 + dy * 5, cy + y - dy * 9 - dx * 5);
    context.stroke();
  };
  if (!surface.strip) { head(5, -h, 1, 0); head(5, h, 1, 0); }
  // Up the screen is negative. The twisted surfaces join the left side to the right one upside down.
  for (const [x, way] of [[-w, -1], [w, surface.twisted ? 1 : -1]]) {
    head(x, way * 4, 0, way);
    head(x, way * 14, 0, way);
  }
  const words = surface.strip ? 'the left and right sides are one, turned over · the other two are the edge'
    : surface.twisted ? 'top and bottom are one · left and right are one, turned over'
    : 'opposite sides are one';
  if (!bare && cy + h < height - 30) {
    context.fillStyle = `rgba(${inkRgb()},.45)`;
    context.font = uiFont(11);
    context.textAlign = 'center';
    context.fillText(words, cx, cy + h + 17);
  }
  context.restore();
}

/** The net of a solid: its faces, dashed where it is folded, and the edges it is cut along. The two copies of a cut edge that is pointed at
 * light up, with arrows that meet when the solid is folded. */
function drawNet(context: CanvasRenderingContext2D, { faces, folds, cuts }: PolyhedronNet, width: number, height: number, view: CanvasView): void {
  const now = performance.now(), blend = 1 - Math.exp(-Math.min(64, now - cutLightAt) / 70);
  cutLightAt = now;
  cutLight = cuts.map((_, i) => { const from = cutLight[i] ?? 0, to = i === pointedCut ? 1 : 0; return Math.abs(to - from) < .01 ? to : from + (to - from) * blend; });
  const place = (p: Vec2) => screenPoint(p, width, height, view), ink = inkRgb();
  const strokes = (edges: readonly (readonly Vec2[])[], closed = false) => {
    context.beginPath();
    for (const edge of edges) {
      edge.map(place).forEach((p, i) => (i ? context.lineTo(p.x, p.y) : context.moveTo(p.x, p.y)));
      if (closed) context.closePath();
    }
  };
  context.save();
  strokes(faces, true);
  context.fillStyle = `rgba(${ink},${isManim() ? .06 : .045})`;
  context.fill();
  context.lineCap = context.lineJoin = 'round';
  context.setLineDash([6, 6]);
  context.lineWidth = 1.1;
  context.strokeStyle = `rgba(${ink},.32)`;
  strokes(folds);
  context.stroke();
  context.setLineDash([]);
  context.lineWidth = 1.4;
  context.strokeStyle = `rgba(${ink},.6)`;
  strokes(cuts.flatMap(({ first, second }) => [first, second]));
  context.stroke();
  cuts.forEach(({ first, second }, i) => {
    const light = cutLight[i];
    if (light <= 0) return;
    context.strokeStyle = `rgba(${AMBER},${.9 * light})`;
    context.lineWidth = 1.4 + 1.6 * light;
    strokes([first, second]);
    for (const edge of [first, second]) {
      const [a, b] = edge.map(place), length = Math.hypot(b.x - a.x, b.y - a.y), dx = (b.x - a.x) / length, dy = (b.y - a.y) / length;
      const x = (a.x + b.x) / 2 + 5 * dx, y = (a.y + b.y) / 2 + 5 * dy;
      context.moveTo(x - dx * 10 - dy * 6, y - dy * 10 + dx * 6);
      context.lineTo(x, y);
      context.lineTo(x - dx * 10 + dy * 6, y - dy * 10 - dx * 6);
    }
    context.stroke();
  });
  context.restore();
}

/** The sheet of paper, over the grid, with the part that is folded over throwing a shadow on the other; then what is painted on it, and faintly what lies
 * under the part on top. */
function drawPaper(context: CanvasRenderingContext2D, { faces, ink, folded, share, all, two, tint, shown }: PaperNow, construction: Construction, extras: Extras, lit: (id: number) => boolean, width: number, height: number, view: CanvasView): void {
  const trace = (run: ArrayLike<number>, dx = 0, dy = 0) => {
    context.beginPath();
    let down = false;
    for (let i = 0; i + 1 < run.length; i += 2) {
      if (!Number.isFinite(run[i])) { down = false; continue; }
      const { x, y } = screenPoint({ x: run[i], y: run[i + 1] }, width, height, view);
      if (down) context.lineTo(x + dx, y + dy); else context.moveTo(x + dx, y + dy);
      down = true;
    }
  };
  const fill = (rgb: string, alpha: number) => { context.closePath(); context.fillStyle = `rgba(${rgb},${alpha})`; context.fill(); };
  context.save();
  context.lineCap = context.lineJoin = 'round';
  const objects = new Map(construction.objects.map((object) => [object.id, object]));
  // A sheet that is folded at many creases at once is many faces from the start, which part only as they come apart.
  const apart = all ? Math.min(1, 4 * share) : 1;
  faces.forEach(({ ring, back, other, shade }, i) => {
    if (ring.length < 6) return;
    if (i) {
      context.save();
      if (!all) { trace(faces[0].ring); context.clip(); }
      trace(ring, 2 * apart, 5 * apart);
      fill('0,0,0', (isManim() ? .18 : .3) * apart);
      context.restore();
    }
    trace(ring);
    fill(shaded(blended(ink[back ? 1 : 0], ink[other ? 1 : 0], all ? two : 0), shade), .92);
    if (i || all) { context.lineWidth = 1; context.strokeStyle = `rgba(${inkRgb()},${.4 * apart})`; context.stroke(); }
    for (const { id, under, face, ring } of folded?.fills ?? []) {
      if (face !== i) continue;
      const object = objects.get(id), alpha = object ? visibility(object, extras, lit(id)) : 0;
      if (alpha <= .003) continue;
      context.globalAlpha = Math.min(1, alpha) * (under ? .25 : 1);
      trace(ring);
      fill(inkOf(toned(object!, lit(id)), lit(id)), fillAlpha(lit(id)));
      context.globalAlpha = 1;
    }
  });
  if (two > 0) for (const ring of tint) { trace(ring); fill(ink[1], .92 * two); }
  if (folded) {
    for (const [id, run] of folded.under) {
      const object = objects.get(id), alpha = object ? Math.min(1, visibility(object, extras, lit(id))) * shown : 0;
      if (alpha <= .003) continue;
      const { rgb, core, dash } = strokeOf(false, toned(object!));
      context.globalAlpha = alpha * .22;
      context.setLineDash([...(dash ?? [])]);
      trace(run);
      context.lineWidth = Math.min(core, 1.7);
      context.strokeStyle = `rgb(${rgb})`;
      context.stroke();
    }
  }
  context.restore();
  const now = performance.now(), blend = 1 - Math.exp(-Math.min(64, now - coversAt) / 80);
  coversAt = now;
  for (const id of new Set([...covers.keys(), ...(folded?.covered ?? [])])) {
    const from = covers.get(id) ?? 1, to = folded?.covered.has(id) ? .2 * shown : 1, next = Math.abs(to - from) < .01 ? to : from + (to - from) * blend;
    if (next === 1) covers.delete(id); else covers.set(id, next);
    if (next !== to) covering = true;
  }
}

/** Paper that is turned away from the light is darker. */
const shaded = (rgb: string, shade: number): string => (Math.abs(shade) < .01 ? rgb : rgb.split(',').map((v) => Math.round(Math.min(255, Number(v) * (1 + .45 * shade)))).join(','));

/** An object as a part of it is drawn that is folded: a dash and a dot for a mountain, dashes for a valley. */
const foldedWay = (object: GeometryObject, way: number): GeometryObject =>
  ({ ...object, style: { ...object.style, color: object.style?.color ?? wayColor(way), dash: WAY_DASH[way], width: Math.max(object.style?.width ?? 0, isManim() ? 3 : 2.1) } });

/** How wrong each corner that is checked is, 0 to 1: it turns red, or back, over a moment. */
const judged = new Map<number, number>();
/** Where the words about each corner stand on the screen. */
const cornerWords = new Map<number, { x: number; y: number; half: number; tall: number }>();
let judgedAt = 0, judging = false;
const CORNER_PX = 34;
/** The angles round every corner that is checked, every other one in one tone, with their sum and how many more mountains there are than valleys. */
function drawChecks(context: CanvasRenderingContext2D, checks: readonly CornerCheck[], construction: Construction, extras: Extras, width: number, height: number, view: CanvasView, lit: (id: number) => boolean): void {
  const now = performance.now(), blend = 1 - Math.exp(-Math.min(64, now - judgedAt) / 90), manim = isManim();
  judgedAt = now;
  judging = false;
  cornerWords.clear();
  for (const id of judged.keys()) if (!checks.some((c) => c.id === id)) judged.delete(id);
  context.save();
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  context.lineJoin = 'round';
  for (const check of checks) {
    const object = construction.objects.find((o) => o.id === check.id);
    if (!object) continue;
    const alpha = Math.min(1, visibility(object, extras, lit(check.id))) * calm(), on = lit(check.id);
    if (alpha <= .003) continue;
    const goal = foldsFlat(check.verdict) || check.verdict === 'border' ? 0 : 1, from = judged.get(check.id) ?? goal;
    const bad = Math.abs(goal - from) < .01 ? goal : from + (goal - from) * blend;
    if (bad !== goal) judging = true;
    judged.set(check.id, bad);
    const at = screenPoint(check, width, height, view), grown = easeOut(revealProgress(extras, check.id)), radius = CORNER_PX * grown;
    const { rays } = check, round = check.verdict !== 'border' && rays.length > 1, red = manim ? '252,98,85' : '255,110,110';
    // The widest angle has the most room for the words.
    let widest = 0, away = -Math.PI / 2;
    if (rays.length) rays.forEach(([angle], i) => {
      const next = rays[(i + 1) % rays.length][0], open = i + 1 < rays.length ? next - angle : next + 2 * Math.PI - angle;
      if (open > widest) { widest = open; away = angle + open / 2; }
      if (!round) return;
      context.beginPath();
      context.moveTo(at.x, at.y);
      context.arc(at.x, at.y, radius, -angle, -(angle + open), true);
      context.closePath();
      const tone = i % 2 ? (manim ? '88,196,221' : '124,196,255') : manim ? '255,204,92' : '255,206,120';
      context.globalAlpha = alpha * ((manim ? .5 : .3) + (on ? .14 : 0));
      context.fillStyle = `rgb(${blended(tone, red, bad * .55)})`;
      context.fill();
    });
    context.beginPath();
    context.arc(at.x, at.y, radius, 0, Math.PI * 2);
    context.globalAlpha = alpha * (round ? .9 : .4);
    context.lineWidth = 1.2 + (on ? .6 : 0);
    context.strokeStyle = `rgb(${on ? accent() : blended(inkRgb(), red, bad)})`;
    context.stroke();
    const words = cornerText(check), size = measureSize(object.style), row = size + 4;
    context.font = uiFont(size);
    const half = Math.max(...words.map((line) => context.measureText(line).width)) / 2 + 8, tall = words.length * row + 7;
    const reach = CORNER_PX + 8 + Math.abs(Math.cos(away)) * half + Math.abs(Math.sin(away)) * tall / 2;
    const x = at.x + Math.cos(away) * reach, y = at.y - Math.sin(away) * reach;
    cornerWords.set(check.id, { x, y, half, tall });
    context.globalAlpha = alpha * grown;
    context.beginPath();
    context.roundRect(x - half, y - tall / 2, 2 * half, tall, 7);
    context.fillStyle = on ? `rgba(${behind('20,40,60')},.86)` : `rgba(${behind('8,12,20')},.72)`;
    context.fill();
    context.lineWidth = 1;
    context.strokeStyle = `rgba(${on ? accent() : blended(inkRgb(), red, bad)},${on ? .9 : .5})`;
    context.stroke();
    words.forEach((line, i) => {
      context.fillStyle = `rgb(${blended(inkRgb(), red, bad)})`;
      context.fillText(line, x, y + (i - (words.length - 1) / 2) * row + .5);
    });
  }
  context.restore();
}

/** Rings where the paper cannot fold flat. */
function drawStiff(context: CanvasRenderingContext2D, { stiff, share }: PaperNow, width: number, height: number, view: CanvasView): void {
  context.save();
  context.strokeStyle = `rgb(${isManim() ? '252,98,85' : '255,110,110'})`;
  context.lineWidth = 1.8;
  context.globalAlpha = Math.min(1, 6 * share);
  for (const place of stiff) {
    const at = screenPoint(place, width, height, view);
    context.beginPath();
    context.arc(at.x, at.y, 13, 0, Math.PI * 2);
    context.stroke();
  }
  context.restore();
}

/** Traces thin lines given as `[count, strength, x, y, ...]`. */
function traceRuns(pen: GridPen, runs: ArrayLike<number>, cx: number, cy: number, scale: number): void {
  for (let i = 0; i < runs.length; ) {
    const count = runs[i++], strength = runs[i++], line = pen.at(2 * Math.max(1, Math.min(GRID_LEVELS, Math.ceil(strength * GRID_LEVELS))) - 1);
    let down = false;
    for (let k = 0; k < count; k++, i += 2) {
      const x = runs[i], y = runs[i + 1];
      if (!Number.isFinite(x)) { down = false; continue; }
      if (down) line.lineTo(cx + x * scale, cy - y * scale);
      else line.moveTo(cx + x * scale, cy - y * scale);
      down = true;
    }
  }
}

/** Draws one curve or polygon with its own style, opacity and (for new objects) draw-in progress. */
/** The fill of a polygon or sector, drawn before any stroke. It blooms in once the outline has been drawn. */
/** How strongly the copies of a kaleidoscope are drawn against the figure itself. */
const COPY_ALPHA = .8;
/** What of the figure is repeated, and how strongly: its objects, and those that were just deleted and fade away. */
function repeated(construction: Construction, extras: Extras, lit: (id: number) => boolean): { object: GeometryObject; on: boolean; alpha: number; ghost?: Ghost }[] {
  const there = construction.objects.map((object) => ({ object, on: lit(object.id), alpha: visibility(object, extras, lit(object.id)) }));
  const gone = (extras.ghosts ?? []).flatMap((ghost) => (ghost.figure ? ghost.objects.map((object) => ({ object, on: false, alpha: 1 - smoothStep(Math.min(1, (extras.now - ghost.t0) / GHOST_MS)), ghost })) : []));
  return [...gone, ...there];
}
/** The copies a kaleidoscope makes of the figure, under the figure itself. Names and measurements stay with the figure.
 *  False where the graphics card cannot draw them. */
function drawCopies(layer: CurveLayer, now: Kaleidoscope, construction: Construction, extras: Extras, lit: (id: number) => boolean, cx: number, cy: number, scale: number): boolean {
  const ghosts = (extras.ghosts ?? []).flatMap((ghost) => (ghost.figure ? [ghost.figure] : []));
  if (ghosts.length) {
    const all = (maps: ReadonlyMap<number, Float64Array>[]) => new Map(maps.flatMap((map) => [...map]));
    now = { ...now, runs: all([...ghosts.map((g) => g.runs), now.runs]), fills: [all([...ghosts.map((g) => g.fills[0]), now.fills[0]]), all([...ghosts.map((g) => g.fills[1]), now.fills[1]])] };
  }
  if (!layer.beginCopies(now, cx, cy, scale)) return false;
  layer.tileCopies(inkRgb(), accent(), isManim() ? { tint: .1, line: .42, first: .1 } : { tint: .05, line: .2, first: .07 });
  const strokes = new Map<string, { of: { id: number; part: number }[]; style: CurveStroke; alpha: number }>();
  const dots = new Map<string, { id: number; radius: number; alpha: number }[]>();
  for (const { object, on, alpha } of repeated(construction, extras, lit)) {
    const id = object.id;
    if (alpha <= .003 || !now.runs.has(id)) continue;
    const part = revealProgress(extras, id), style = toned(object, on);
    if (isPointObject(object)) {
      const ink = inkOf(style, on), of = dots.get(ink) ?? [];
      of.push({ id, radius: (object.style?.point_size ?? pointSize(object)) * part, alpha: alpha * COPY_ALPHA });
      dots.set(ink, of);
      continue;
    }
    if (now.fills[0].has(id)) layer.fillCopies(id, inkOf(style, on), fillAlpha(on) * Math.min(1, alpha) * Math.max(0, (part - .55) / .45));
    const key = JSON.stringify([style, on, alpha]), group = strokes.get(key);
    if (group) group.of.push({ id, part });
    else strokes.set(key, { of: [{ id, part }], style: strokeOf(on, style), alpha: Math.min(1, alpha) * COPY_ALPHA });
  }
  for (const { of, style, alpha } of strokes.values()) layer.strokeCopies(of, style, alpha);
  for (const [ink, of] of dots) layer.dotCopies(of, ink, .28 * glow());
  return true;
}
/** The same with Canvas 2D: fewer copies, and only the lines of the tiles. */
function drawCopiesPlainly(context: CanvasRenderingContext2D, now: Kaleidoscope, construction: Construction, extras: Extras, lit: (id: number) => boolean, cx: number, cy: number, scale: number): void {
  const curves = now.plainly(150), at = (run: Float64Array, i: number): [number, number] => [cx + run[i] * scale, cy - run[i + 1] * scale];
  const trace = (run: Float64Array) => {
    context.beginPath();
    for (let i = 0, start = true; i < run.length; i += 2) {
      if (Number.isNaN(run[i])) { start = true; continue; }
      if (start) context.moveTo(...at(run, i)); else context.lineTo(...at(run, i));
      start = false;
    }
  };
  const pen = canvasPen(context), mirrors = curves.get(0);
  if (mirrors) { trace(mirrors); pen.stroke(plainStroke(inkRgb(), 1, .25 * now.tiles)); }
  for (const { object, on, alpha } of repeated(construction, extras, lit)) {
    const run = curves.get(object.id), style = toned(object, on);
    if (!run || alpha <= .003) continue;
    if (!isPointObject(object)) { trace(run); pen.stroke(strokeOf(on, style), Math.min(1, alpha) * COPY_ALPHA); continue; }
    const radius = .6 * (object.style?.point_size ?? pointSize(object));
    context.beginPath();
    for (let i = 0; i < run.length; i += 4) { const [x, y] = at(run, i); context.moveTo(x + radius, y); context.arc(x, y, radius, 0, Math.PI * 2); }
    context.fillStyle = `rgba(${inkOf(style, on)},${Math.min(1, alpha) * COPY_ALPHA})`;
    context.fill();
  }
}

// Manim fills its shapes far more strongly than the faint glass of Space.
// The Manim stage fills its shapes almost solid, in a darker shade of their colour.
const fillAlpha = (emphasised: boolean) => (isManim() ? (emphasised ? .62 : .52) : (emphasised ? .1 : .07));
/** The radius of a point without one of its own. Manim's Dot is a plain filled disc, larger than a star. */
const pointSize = (object: GeometryObject) => (isManim() ? (object.kind.type !== 'point' ? 5 : 5.5) : object.kind.type !== 'point' ? 2.8 : 3.6);

/** How far apart the strokes on a common region are, in pixels, and how far a cross reaches. */
const HATCH_GAP = 10, CROSS_REACH = HATCH_GAP / 3;
/** The colour of the crosses on what is left out. */
const LEFT_OUT = legible('252,98,85');
/** How strongly the region of one inequality, the hatching and the crosses show. */
const REGION = { own: .05, hatch: .42, cross: .5 }, REGION_MANIM = { own: .08, hatch: .55, cross: .6 };

/**
 * The regions of the inequalities that show: each is faintly filled, what they have in common is hatched and the rest is
 * crossed out. While some come or go, the texture with them crosses over into the one without them.
 */
function drawRegions(below: () => CanvasRenderingContext2D, construction: Construction, extras: Extras, width: number, height: number, view: CanvasView): void {
  const present = [...construction.objects.map((object) => ({ object, level: 1 })), ...(extras.ghosts ?? []).flatMap((ghost) => ghost.objects.map((object) => ({ object, level: 1 - smoothStep(Math.min(1, (extras.now - ghost.t0) / GHOST_MS)) })))]
    .filter(({ object }) => isInequality(object) && (!silentCurves.has(object.id) || extras.fades?.has(object.id)))
    .map(({ object, level }) => ({ object, level: level * Math.min(1, revealProgress(extras, object.id)) * visibility({ ...object, style: undefined }, extras, false) }))
    .filter(({ level }) => level > .003);
  if (!present.length) { regionCache.clear(); textureCache.clear(); return; }
  const context = below();
  const used = new Set<string>();
  const strength = isManim() ? REGION_MANIM : REGION;
  for (const { object, level } of present) {
    used.add(String(object.id));
    context.beginPath();
    for (const ring of regionRings(object.id, width, height, view)) {
      ring.forEach((p, i) => (i ? context.lineTo(p.x, p.y) : context.moveTo(p.x, p.y)));
      context.closePath();
    }
    context.fillStyle = `rgba(${rgbOf(toned(object))},${strength.own * level * (object.style?.opacity ?? 1)})`;
    context.fill('evenodd');
  }
  const colors = new Set(present.map(({ object }) => rgbOf(toned(object))));
  const ink = colors.size === 1 ? [...colors][0] : inkRgb();
  const texture = (list: typeof present, level: number) => {
    if (!list.length) return;
    const ids = list.map(({ object }) => object.id).sort((a, b) => a - b);
    used.add(ids.join());
    if (level <= .003) return;
    const [crosses = [], ...hatching] = regionTexture(ids, width, height, view);
    context.lineWidth = 1.2;
    context.lineCap = 'round';
    context.beginPath();
    for (const [a, b] of hatching) { context.moveTo(a.x, a.y); context.lineTo(b.x, b.y); }
    context.strokeStyle = `rgba(${ink},${strength.hatch * level})`;
    context.stroke();
    context.beginPath();
    for (const { x, y } of crosses) {
      if (x < -CROSS_REACH || y < -CROSS_REACH || x > width + CROSS_REACH || y > height + CROSS_REACH) continue;
      context.moveTo(x - CROSS_REACH, y - CROSS_REACH); context.lineTo(x + CROSS_REACH, y + CROSS_REACH);
      context.moveTo(x - CROSS_REACH, y + CROSS_REACH); context.lineTo(x + CROSS_REACH, y - CROSS_REACH);
    }
    context.strokeStyle = `rgba(${LEFT_OUT},${strength.cross * level})`;
    context.stroke();
  };
  context.save();
  const changing = present.filter(({ level }) => level < .999);
  const level = changing.length ? Math.min(...changing.map((o) => o.level)) : 1;
  texture(present, level);
  if (changing.length) texture(present.filter((o) => !changing.includes(o)), 1 - level);
  context.restore();
  for (const cache of [regionCache, textureCache]) for (const key of cache.keys()) if (!used.has(key)) cache.delete(key);
}

/** The runs of a region on the screen, each with what it is. */
function areaRuns(flat: Float64Array, width: number, height: number, view: CanvasView): { what: number; run: Vec2[] }[] {
  const runs: { what: number; run: Vec2[] }[] = [];
  let run: Vec2[] = [];
  for (let i = 0; i < flat.length; i += 2) {
    if (Number.isFinite(flat[i])) run.push(screenPoint({ x: flat[i], y: flat[i + 1] }, width, height, view));
    else { runs.push({ what: flat[i + 1], run }); run = []; }
  }
  return runs;
}

/** What lies under graphs: above the axis in the colour of the region and below it in another one. A new region opens from left to right, and the strips of a sum cross over into those of the next. */
function drawAreas(back: () => CanvasRenderingContext2D, construction: Construction, extras: Extras, width: number, height: number, view: CanvasView, lit: (id: number) => boolean): void {
  const present = [...construction.objects.map((object) => ({ object, level: 1 })), ...(extras.ghosts ?? []).flatMap((ghost) => ghost.objects.map((object) => ({ object, level: 1 - smoothStep(Math.min(1, (extras.now - ghost.t0) / GHOST_MS)) })))]
    .filter(({ object }) => object.kind.type === 'graph_area' && (!silentCurves.has(object.id) || extras.fades?.has(object.id)));
  const used = new Set<number>();
  chosenDots.length = 0;
  for (const { object, level } of present) {
    used.add(object.id);
    const on = lit(object.id), alpha = level * visibility(object, extras, on), opened = revealProgress(extras, object.id);
    if (alpha <= .003 || opened <= 0) continue;
    const shape = areaShape(object, width, height, view, extras.now);
    if (!shape) continue;
    const context = back();
    const plain = toned(object), above = rgbOf(plain), below = rgbOf({ color: belowColor(plain?.color) });
    const fill = isManim() ? (on ? .62 : .5) : on ? .26 : .18;
    const paint = (flat: Float64Array, share: number) => {
      const runs = areaRuns(flat, width, height, view), xs = runs.flatMap(({ run }) => run.map((p) => p.x));
      if (!runs.length || share <= .003) return;
      context.save();
      if (opened < 1) {
        const left = xs.reduce((a, b) => Math.min(a, b)), right = xs.reduce((a, b) => Math.max(a, b));
        context.beginPath();
        context.rect(left - 2, 0, (right - left + 4) * opened, height);
        context.clip();
      }
      context.globalAlpha = Math.min(1, alpha * share);
      for (const [low, ink] of [[0, above], [1, below]] as const) {
        const pieces = runs.filter(({ what }) => what < 4 && what % 2 === low);
        if (!pieces.length) continue;
        context.beginPath();
        for (const { run } of pieces) { run.forEach((p, i) => (i ? context.lineTo(p.x, p.y) : context.moveTo(p.x, p.y))); context.closePath(); }
        context.fillStyle = `rgba(${ink},${fill})`;
        context.fill();
        // Strips that are only a few pixels wide become a region again: their outlines would fill it.
        const across = pieces[0].run.map((p) => p.x), strip = Math.max(...across) - Math.min(...across), edge = pieces[0].what > 1 ? Math.min(1, Math.max(0, (strip - NARROW) / 5)) : 0;
        if (edge > 0) {
          context.lineWidth = object.style?.width ?? (on ? 1.4 : 1);
          context.lineJoin = 'round';
          context.strokeStyle = `rgba(${ink},${.85 * edge})`;
          context.stroke();
        }
      }
      const dots = runs.find(({ what }) => what === 5)?.run ?? [], beside = dots.length > 1 ? Math.abs(dots.at(-1)!.x - dots[0].x) / (dots.length - 1) : Infinity;
      chosenDots.push({ dots, ink: above, alpha: Math.min(1, alpha * share) * opened * Math.min(1, Math.max(0, (beside - NARROW) / 5)) });
      context.beginPath();
      for (const { what, run } of runs) if (what === 4) { context.moveTo(run[0].x, run[0].y); context.lineTo(run[1].x, run[1].y); }
      context.lineWidth = object.style?.width ?? (on ? 1.8 : 1.2);
      context.setLineDash(DASH_PATTERNS[object.style?.dash ?? 'solid']);
      context.strokeStyle = `rgba(${above},.9)`;
      context.stroke();
      context.restore();
    };
    const turned = shape.old ? smoothStep(Math.min(1, (extras.now - shape.t0) / AREA_MS)) : 1;
    if (shape.old && turned < 1) paint(shape.old, 1 - turned); else shape.old = null;
    paint(shape.flat, turned);
  }
  for (const id of areaCache.keys()) if (!used.has(id)) areaCache.delete(id);
}

/** The points on the graphs whose heights the strips of the sums have, as `drawAreas` left them: they lie on the curves, which are drawn after the strips. */
const chosenDots: { dots: Vec2[]; ink: string; alpha: number }[] = [];
function drawChosen(context: CanvasRenderingContext2D): void {
  context.save();
  for (const { dots, ink, alpha } of chosenDots) {
    if (alpha <= .003 || !dots.length) continue;
    context.globalAlpha = alpha;
    context.fillStyle = `rgba(${ink},1)`;
    context.beginPath();
    for (const p of dots) { context.moveTo(p.x + DOT, p.y); context.arc(p.x, p.y, DOT, 0, 2 * Math.PI); }
    context.fill();
  }
  context.restore();
}

/** The topmost region under a graph that the screen point `(x, y)` lies in. */
export function hitTestArea(construction: Construction, x: number, y: number, width: number, height: number, view: CanvasView): number | null {
  for (let i = construction.objects.length - 1; i >= 0; i--) {
    const { id, hidden } = construction.objects[i], shape = hidden || silentCurves.has(id) ? undefined : areaCache.get(id);
    if (shape && areaRuns(shape.flat, width, height, view).some(({ what, run }) => what < 4 && run.reduce((within, p, k) => {
      const q = run[(k + run.length - 1) % run.length];
      return (p.y > y) !== (q.y > y) && x < p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y) ? !within : within;
    }, false))) return id;
  }
  return null;
}

function drawFill(context: CanvasRenderingContext2D, maps: SceneMaps, object: GeometryObject, width: number, height: number, view: CanvasView, progress: number, emphasised: boolean, alpha: number): void {
  const bloom = progress >= 1 ? 1 : Math.max(0, (progress - .55) / .45);
  if (alpha <= .003 || bloom <= 0 || !isFilled(object)) return;
  context.save();
  context.globalAlpha = Math.min(1, alpha);
  context.beginPath();
  traceCurve(context, maps, object, width, height, view, 1, null, true);
  context.fillStyle = `rgba(${inkOf(toned(object, emphasised), emphasised)},${fillAlpha(emphasised) * bloom})`;
  // What is in reach of a car can have holes.
  if (object.kind.type === 'built') context.fill('evenodd');
  else context.fill();
  context.restore();
}

function drawCurve(pen: Pen, maps: SceneMaps, object: GeometryObject, width: number, height: number, view: CanvasView, progress: number, emphasised: boolean, alpha: number, sweep = 1, pulse = 0, level?: number, run?: Float64Array): void {
  if (alpha <= .003) return;
  const tips: number[] = [];
  const faded = Math.min(1, alpha);
  const trace = (part: number, ends: number[]) => (run ? traceParts(pen, run, part, ends, width, height, view) : traceCurve(pen, maps, object, width, height, view, part, ends));
  pen.beginPath();
  trace(progress, tips);
  // In the Manim theme a picked or hovered object turns yellow and thickens over a moment, and turns back the same way,
  // instead of a light running along it.
  const turning = isManim() && level !== undefined;
  const plain = toned(object);
  pen.stroke(strokeOf(turning ? false : emphasised, turning
    ? { ...plain, color: object.style?.color ?? mixed(rgbOf(plain), accent(), level), width: object.style?.width ?? 3 + .6 * level }
    : toned(object, emphasised)), faded);
  // Manim's Indicate: the object swells in yellow and settles back.
  if (pulse > 0 && isManim()) {
    pen.stroke(plainStroke(accent(), (object.style?.width ?? 3) + 3 * pulse, pulse), faded);
  }
  // Indicated by the presentation: a wide soft stroke of accent light swells and settles.
  const light = glow();
  if (pulse > 0 && light > .01) {
    pen.stroke(plainStroke(accent(), (object.style?.width ?? 2.4) + 10 * pulse, .4 * pulse * light), faded);
  }
  // A picked object: the same path drawn again from its start to its end in white-hot light with an accent glow at the head, then gone.
  if (sweep < 1 && progress >= 1 && light > .01) {
    const head: number[] = [];
    pen.beginPath();
    trace(easeOut(sweep), head);
    pen.stroke(plainStroke(legible('235,250,255'), (object.style?.width ?? 2.4) + 1.6, .95 * (1 - sweep * sweep) * light), faded);
    for (let i = 0; i < head.length; i += 2) pen.glow(head[i], head[i + 1], 22, (1 - sweep) * light * faded, ACCENT);
  }
  if (light > .01) for (let i = 0; i < tips.length; i += 2) pen.glow(tips[i], tips[i + 1], 16, light * faded, WHITE);
}

/** Strokes with NaN between them; each grows out of its middle. */
function traceParts(pen: PathSink, run: Float64Array, progress: number, tips: number[], width: number, height: number, view: CanvasView): void {
  for (let start = 0; start < run.length;) {
    let end = start;
    while (end < run.length && Number.isFinite(run[end])) end += 2;
    const at = (i: number) => screenPoint({ x: run[i], y: run[i + 1] }, width, height, view);
    if (progress < 1 && end - start === 4) {
      const a = at(start), b = at(start + 2), half = progress / 2, x = (a.x + b.x) / 2, y = (a.y + b.y) / 2;
      pen.moveTo(x - (b.x - a.x) * half, y - (b.y - a.y) * half);
      pen.lineTo(x + (b.x - a.x) * half, y + (b.y - a.y) * half);
      tips.push(x - (b.x - a.x) * half, y - (b.y - a.y) * half, x + (b.x - a.x) * half, y + (b.y - a.y) * half);
    } else for (let i = start; i < end; i += 2) { const p = at(i); if (i > start) pen.lineTo(p.x, p.y); else pen.moveTo(p.x, p.y); }
    start = end + 2;
  }
}

/** How much of a point is there: the square takes it in as it grows over it. */
const takenIn = (x: number, y: number) => Math.min(1, 2 * ((lattice?.side ?? Infinity) - Math.max(Math.abs(x), Math.abs(y))));

/** A finite plane: every point there is, faint, and on them the figure. */
function drawLattice(pen: Pen, dot: (dot: Dot) => void, { side, curves, aim }: Lattice, objects: readonly GeometryObject[], extras: Extras, width: number, height: number, view: CanvasView, lit: (id: number) => boolean): void {
  const manim = isManim(), rgb = inkRgb(), most = Math.ceil(side);
  for (let x = -most; x <= most; x++) for (let y = -most; y <= most; y++) {
    const there = takenIn(x, y);
    if (there > 0) dot({ ...screenPoint({ x, y }, width, height, view), ...PLAIN_DOT, size: manim ? 2.2 : 1.7, rgb, alpha: there * (manim ? .45 : .36) });
  }
  // The wider dots of circles and conics lie under those of lines, so that both are seen where they share a point.
  const wide = (object: GeometryObject) => object.kind.type === 'circle' || object.kind.type === 'conic_five';
  for (const object of [...objects.filter(wide), ...objects.filter((object) => !wide(object))]) {
    const curve = curves.get(object.id), on = lit(object.id);
    if (curve) drawFiniteCurve(pen, dot, curve, object, width, height, view, revealProgress(extras, object.id), on, visibility(object, extras, on), sweepProgress(extras, object.id), extras.indicate?.get(object.id) ?? 0, extras.levels?.get(object.id));
  }
  const choosing = curves.get(CHOOSING);
  if (choosing) drawFiniteCurve(pen, dot, choosing, { id: CHOOSING, kind: { type: choosing.strokes.size ? 'line' : 'circle' } } as GeometryObject, width, height, view, 1, false, .5);
  if (aim) {
    const at = screenPoint(aim, width, height, view);
    pen.beginPath();
    pen.arc(at.x, at.y, 8.5, 0, Math.PI * 2);
    pen.stroke(plainStroke(accent(), manim ? 2 : 1.4, .85), aim.level);
  }
}
const PLAIN_DOT = { glow: 0, glowAlpha: 0, ring: 0, ringRgb: WHITE, ringAlpha: 0, hollow: null };

/** A curve of a finite plane: its points, and for a line the thin strokes that lead from one to the next. */
function drawFiniteCurve(pen: Pen, dot: (dot: Dot) => void, curve: LatticeCurve, object: GeometryObject, width: number, height: number, view: CanvasView, progress: number, emphasised: boolean, alpha: number, sweep = 1, pulse = 0, level?: number): void {
  if (alpha <= .003) return;
  const manim = isManim(), light = glow(), faded = Math.min(1, alpha), style = strokeOf(emphasised, toned(object, emphasised));
  const on = manim && level !== undefined ? level : emphasised ? 1 : 0;
  const turned = manim && (level !== undefined || pulse > 0) ? rgbOf({ color: mixed(rgbOf(toned(object)), object.style?.color && !pulse ? rgbOf(object.style) : accent(), Math.max(on, pulse)) }) : style.rgb;
  // A width chosen for the curve is that of its dots too.
  const thick = (object.style?.width ?? 0) / (manim ? 3 : 1.7) || 1;
  for (const { run, level: there } of curve.strokes.values()) {
    pen.beginPath();
    traceStrokes(pen, run, progress, width, height, view);
    pen.stroke({ ...style, rgb: turned, core: thick * ((manim ? 1.8 : 1.1) + .5 * on), coreAlpha: (manim ? .55 : .38) + .35 * on, haloAlpha: 0 }, faded * there);
  }
  // Open rings, dark at rest, for the points a curve is made of: filled and bright are the points of the figure. That of a circle goes round that of a line.
  const size = thick * (curve.strokes.size ? (manim ? 2.7 : 2.2) : (manim ? 4.8 : 4)) + .5 * on, count = curve.dots.size, head = easeOut(sweep) * count, hole = `${behind(manim ? '17,17,17' : '6,9,15')},1`;
  let i = 0;
  for (const { x, y, level: own } of curve.dots.values()) {
    // Each comes as the drawing reaches it, and flares as the light of a picked curve goes by.
    const come = easeOut(Math.min(1, Math.max(0, progress * count - i))), flare = sweep < 1 && progress >= 1 ? Math.max(0, 1 - Math.abs(i - head) / 1.6) * (1 - sweep * sweep) * light : 0;
    const there = own * takenIn(x, y);
    i++;
    if (come * there <= .003) continue;
    const r = size * come * (1 + .5 * flare + (manim ? .25 : .7) * pulse);
    dot({ ...PLAIN_DOT, ...screenPoint({ x, y }, width, height, view), size: r, rgb: flare > .25 ? legible('235,250,255') : turned, alpha: faded * there,
      hollow: hole, glow: 22 * thick + 12 * flare + 26 * pulse, glowAlpha: light > .01 ? Math.min(1, (emphasised ? .7 : 0) + .5 * flare + .4 * pulse) * light * come : 0 });
  }
}
/** The strokes of a line of a finite plane, each from side to side of the square, as far as `part` of them all together. */
function traceStrokes(pen: Pen, run: Float64Array, part: number, width: number, height: number, view: CanvasView): void {
  // Four numbers each, and two between them.
  const long = (i: number) => Math.hypot(run[i + 2] - run[i], run[i + 3] - run[i + 1]);
  const side = lattice?.side ?? Infinity;
  let left = 0;
  for (let i = 0; i < run.length; i += 6) left += part * long(i);
  for (let i = 0; i < run.length && left > 0; i += 6) {
    // While the square grows it ends where the square does.
    let start = 0, end = Math.min(1, left / long(i));
    left -= long(i);
    for (const k of [i, i + 1]) {
      const way = run[k + 2] - run[k], one = (-side - run[k]) / way, other = (side - run[k]) / way;
      start = Math.max(start, Math.min(one, other));
      end = Math.min(end, Math.max(one, other));
    }
    if (!(start < end)) continue;
    const from = screenPoint({ x: run[i], y: run[i + 1] }, width, height, view), to = screenPoint({ x: run[i + 2], y: run[i + 3] }, width, height, view);
    pen.moveTo(from.x + (to.x - from.x) * start, from.y + (to.y - from.y) * start);
    pen.lineTo(from.x + (to.x - from.x) * end, from.y + (to.y - from.y) * end);
  }
}

/** The dual of a projective figure lies under it, thinner and in a colour of its own: a line for each point, a point for each line, and a conic
 * for a conic. What is picked or hovered takes its dual along. */
function drawDual(pen: Pen, dot: (dot: Dot) => void, objects: readonly GeometryObject[], extras: Extras, width: number, height: number, view: CanvasView, lit: (id: number) => boolean, strength = 1): void {
  if (!dual || dualProgress <= 0) return;
  const { points, straights, curves } = dual, maps: SceneMaps = { positions: points, straights, circles: new Map() };
  const trace = (object: GeometryObject, progress: number) => {
    const run = curves.get(object.id);
    if (run) traceConic(pen, run.map((p) => (Number.isFinite(p.x) ? screenPoint(p, width, height, view) : p)), width, height, progress, null);
    else traceCurve(pen, maps, object, width, height, view, progress, null);
  };
  // The still ones share one stroke.
  const still: GeometryObject[] = [];
  for (const object of objects) {
    const at = points.get(object.id);
    if (!at && !straights.has(object.id) && !curves.has(object.id)) continue;
    const on = lit(object.id), alpha = visibility(object, extras, on) * strength, progress = Math.min(dualProgress, revealProgress(extras, object.id));
    if (alpha <= .003 || progress <= 0) continue;
    if (at) for (const spot of dotsOf(points, { id: object.id, kind: { type: 'point', data: { position: at } }, style: { color: DUAL, point_size: on ? 3.6 : 2.8 } }, width, height, on, view, 40, alpha, 0, progress)) dot(spot);
    else if (alpha === 1 && progress === 1 && !on) still.push(object);
    else {
      pen.beginPath();
      trace(object, progress);
      pen.stroke(strokeOf(on, { color: DUAL, width: on ? 2.2 : 1.2 }), alpha);
    }
  }
  if (!still.length) return;
  pen.beginPath();
  for (const object of still) trace(object, 1);
  pen.stroke(strokeOf(false, { color: DUAL, width: 1.2 }));
}

/** A vector whose ends stand in one place has no direction: a small ring shows that it is there. */
const ZERO_RING = 7;
const isZeroVector = (p: Vec2, q: Vec2) => Math.hypot(q.x - p.x, q.y - p.y) < .01;
function drawZeroVector(pen: Pen, object: GeometryObject, at: Vec2, progress: number, alpha: number): void {
  pen.beginPath();
  pen.arc(at.x, at.y, ZERO_RING * easeOut(Math.min(1, progress)), 0, Math.PI * 2);
  pen.stroke(plainStroke(rgbOf(toned(object)), object.style?.width ?? 1.5, 1), alpha);
}

/** The head of a vector: a filled triangle at the segment's end. While the vector is drawn in, the head rides the growing tip and swells to full size. */
function drawArrowhead(pen: Pen, maps: SceneMaps, object: GeometryObject, width: number, height: number, view: CanvasView, alpha: number, progress = 1): void {
  const data = object.kind.data as { start: number; end: number };
  const a = maps.positions.get(data.start), b = maps.positions.get(data.end);
  if (!a || !b) return;
  const p = screenPoint(a, width, height, view);
  let q = screenPoint(b, width, height, view);
  if (isZeroVector(p, q)) { drawZeroVector(pen, object, p, progress, alpha); return; }
  let angle = Math.atan2(q.y - p.y, q.x - p.x);
  if (progress < 1) q = { x: p.x + (q.x - p.x) * progress, y: p.y + (q.y - p.y) * progress };
  // In the disk the segment is a curve: the head points along it where it ends, so it is read off the last stretch of the outline.
  const run = hyperbolicShapes?.get(object.id);
  if (run && run.length >= 4) {
    q = screenPoint({ x: run[run.length - 2], y: run[run.length - 1] }, width, height, view);
    const before = screenPoint({ x: run[run.length - 4], y: run[run.length - 3] }, width, height, view);
    angle = Math.atan2(q.y - before.y, q.x - before.x);
  }
  // A curved vector has no straight tip to follow, so its head swells in over the last stretch instead.
  const swell = run ? Math.max(0, (progress - .6) / .4) : Math.min(1, progress * 4);
  if (swell <= 0) return;
  const size = (11 + (object.style?.width ?? 1.5) * 1.5) * easeOut(swell);
  const back = (turn: number): Vec2 => ({ x: q.x - size * Math.cos(angle + turn), y: q.y - size * Math.sin(angle + turn) });
  pen.triangle([q, back(-.38), back(.38)], rgbOf(toned(object)), alpha);
}

/** The arcs of an angle and the side of the square of a right one, as parts of the first arc's radius; the engine has the same for exports. */
const ARC_GAP = .2, SQUARE = .7;
/** How an object is marked when nothing moves. An angle: how many arcs, whether it is a square, and whether its size is written. A
 *  line: how many ticks and arrows. */
const marksOf = (object: GeometryObject, right = false, { style } = object): number[] => (isAngle(object) ? [style?.arcs || 1, style?.square && right ? 1 : 0, style?.size_hidden ? 0 : 1] : [style?.ticks ?? 0, style?.parallel ?? 0]);
const TURN = 3;
/** The parts of marks that were drawn, each on its way to where it is now or there. */
const markMoves = new Map<number, { t0: number; from: number; to: number }>();
/** What is drawn now of a part of a mark that goes gently to `to`. The first time it is there at once. */
function eased(id: number, part: number, to: number): number {
  const key = id * 4 + part, move = markMoves.get(key), now = performance.now();
  if (!move) { markMoves.set(key, { t0: -Infinity, from: to, to }); return to; }
  const at = move.from + (move.to - move.from) * smoothStep(Math.min(1, (now - move.t0) / NAME_MS));
  if (move.to !== to) markMoves.set(key, { t0: now, from: at, to });
  return at;
}

/** The marks at the middle of a line: their strokes, and which way its arrows are to point (1 forth, -1 back). */
interface LineMarks { turn: number; strokes: Vec2[][]; }
let lineMarks: ReadonlyMap<number, LineMarks> = new Map();
/** The lines whose marks are drawn now, as `curve_marks` of the engine takes them. */
export function marksToPlace(construction: Construction): number[] {
  const out: number[] = [];
  for (const object of construction.objects) {
    if (!isStraight(object) || !(object.style?.ticks || object.style?.parallel || markMoves.has(object.id * 4) || markMoves.has(object.id * 4 + 1))) continue;
    const [ticks, arrows] = marksOf(object).map((to, i) => eased(object.id, i, to)), last = lineMarks.get(object.id);
    if (ticks || arrows) out.push(object.id, ticks, arrows, last ? eased(object.id, TURN, last.turn) : NaN);
  }
  return out;
}

/** Takes the strokes the engine made of them. */
export function setLineMarks(flat: ArrayLike<number>): void {
  if (!flat.length && !lineMarks.size) return;
  const next = new Map<number, LineMarks>();
  for (let i = 0; i < flat.length; i += 3 + 2 * flat[i + 2]) {
    const run: Vec2[] = [];
    for (let k = 0; k < flat[i + 2]; k++) run.push({ x: flat[i + 3 + 2 * k], y: flat[i + 4 + 2 * k] });
    next.set(flat[i], { turn: flat[i + 1], strokes: conicPieces(run) });
  }
  lineMarks = next;
}

function drawLineMarks(context: CanvasRenderingContext2D, object: GeometryObject, alpha: number, on: boolean, width: number, height: number, view: CanvasView): void {
  const marks = lineMarks.get(object.id);
  if (!marks || alpha <= .003) return;
  const { core, rgb } = strokeOf(on, toned(object, on));
  context.save();
  context.globalAlpha = Math.min(1, alpha);
  context.beginPath();
  for (const stroke of marks.strokes) stroke.forEach((p, i) => {
    const at = screenPoint(p, width, height, view);
    if (i) context.lineTo(at.x, at.y); else context.moveTo(at.x, at.y);
  });
  context.strokeStyle = `rgb(${rgb})`;
  context.lineWidth = Math.min(core, isManim() ? 2.4 : 1.8);
  context.lineCap = context.lineJoin = 'round';
  context.stroke();
  context.restore();
}

/** Angles that open or close to their other form, and the shape each had. */
const angleMoves = new Map<number, { t0: number; from: AngleShape }>();

/** An angle as it is drawn now: on its way when it was made the inner one, or the one all the way round. */
function angleNow(id: number): AngleShape | undefined {
  const shape = (spacetime ?? hyperbolicAngleShapes).get(id), move = angleMoves.get(id);
  if (!shape || !move) return shape;
  const t = smoothStep(Math.min(1, (performance.now() - move.t0) / NAME_MS)), of = (a: number, b: number) => a + (b - a) * t;
  // Both forms have an arm in common, so the arc turns by the shorter way.
  const turn = (shape.first - move.from.first) % (Math.PI * 2), first = turn > Math.PI ? turn - Math.PI * 2 : turn < -Math.PI ? turn + Math.PI * 2 : turn;
  return { vertex: shape.vertex, first: move.from.first + first * t, sweep: of(move.from.sweep, shape.sweep), size: of(move.from.size, shape.size), right: shape.right };
}

/** Angles: an arc at the vertex that opens anticlockwise, with its size in degrees. */
function drawAngles(context: CanvasRenderingContext2D, construction: Construction, width: number, height: number, view: CanvasView, lit: (id: number) => boolean): void {
  for (const object of construction.objects) {
    if (object.hidden) continue;
    // The engine reads the arms, and says what the angle measures: in a model that keeps angles that is what is seen.
    const shape = angleNow(object.id);
    if (!shape) continue;
    const { vertex, first, sweep, size } = shape;
    const v = screenPoint(vertex, width, height, view);
    const manim = isManim();
    const [arcs, square, written] = marksOf(object, shape.right).map((to, i) => eased(object.id, i, to));
    /** Goes along the arc of that number, or the first along the square as far as it is one. */
    const trace = (k: number) => {
      const reach = radius * (1 + ARC_GAP * k), at = (part: number, distance: number) => context.lineTo(v.x + distance * Math.cos(first + part * sweep), v.y - distance * Math.sin(first + part * sweep));
      if (!square || k) context.arc(v.x, v.y, reach, -first, -(first + sweep), true);
      else for (let i = 0; i <= 48; i++) {
        const side = radius * SQUARE * Math.sin(sweep) / Math.max(Math.sin(i / 48 * sweep), Math.sin((1 - i / 48) * sweep));
        at(i / 48, reach + (side - reach) * square);
      }
    };
    /** The arcs beside the first, the last one as far as it is there; a square has none. */
    const others = (lineWidth: number) => {
      context.lineWidth = lineWidth;
      for (let k = 1; k < arcs && square < 1; k++) {
        context.globalAlpha = Math.min(1, arcs - k) * (1 - square) * calm();
        context.beginPath();
        trace(k);
        context.stroke();
      }
      context.globalAlpha = calm();
    };
    // The Manim stage marks an angle as a filled jade wedge with a thin edge of the stage's colour, its name inside.
    const radius = manim ? 36 : 26;
    context.save();
    context.globalAlpha = calm();
    if (manim) {
      context.beginPath();
      context.moveTo(v.x, v.y);
      trace(0);
      context.closePath();
      const own = object.style?.color ? rgbOf(object.style) : MANIM_JADE;
      context.fillStyle = `rgba(${lit(object.id) ? accent() : own},.85)`;
      context.fill();
      context.strokeStyle = `rgba(${behind('17,17,17')},.9)`;
      context.lineWidth = 1.5;
      context.stroke();
      context.strokeStyle = `rgb(${lit(object.id) ? accent() : own})`;
      others(2.2);
      context.globalAlpha = written * calm();
      if (object.kind.type !== 'measure' && written) {
        const mid = first + sweep / 2;
        const text = object.label ?? `${(size * 180 / Math.PI).toFixed(0)}°`;
        context.fillStyle = `rgb(${behind('17,17,17')})`;
        context.textBaseline = 'middle';
        const px = object.label ? 17 : 12;
        context.font = `${px}px KaTeX_Main, serif`;
        const w = context.measureText(text).width;
        // In the middle of the wedge, or of the square.
        const out = radius * (.62 - .12 * square);
        drawTexName(context, text, v.x + out * Math.cos(mid) - w / 2, v.y - out * Math.sin(mid), px);
      }
      context.restore();
      continue;
    }
    context.beginPath();
    trace(0);
    context.strokeStyle = `rgba(${inkOf(toned(object, lit(object.id)), lit(object.id))},${lit(object.id) ? 1 : .85})`;
    context.lineWidth = lit(object.id) ? 2 : 1.4;
    context.stroke();
    others(context.lineWidth);
    const mid = first + sweep / 2, out = radius * (1 + ARC_GAP * (arcs - 1) * (1 - square)) + 18;
    // The angle of parallelism is a measurement and writes its own number.
    if (object.kind.type === 'measure' || !written) { context.restore(); continue; }
    context.globalAlpha = written * calm();
    context.fillStyle = `rgba(${inkRgb()},.75)`;
    context.font = uiFont(11);
    context.textAlign = 'center';
    context.textBaseline = 'middle';
    context.fillText(spacetime ? `φ = ${measureNumber(size)}` : `${(size * 180 / Math.PI).toFixed(1)}°`, v.x + out * Math.cos(mid), v.y - out * Math.sin(mid));
    context.restore();
  }
}

/**
 * A dimension line as in a technical drawing: a faint line standing off the measured segment, a gauge line
 * from each end of the segment up to it, small arrowheads, and the number written under the line, turned to
 * run along it. The engine decides the shape, so in a curved space it comes out curved.
 *
 * An end with no gauge line is open: the segment goes on to infinity there. The line dissolves towards that
 * end instead of stopping, and an infinite length is written as a larger ∞.
 */
/** Size in pixels of a measurement's number (its style's text size, 12 by default). */
const measureSize = (style: ObjectStyle | undefined): number => style?.text_size ?? 12;

function toScreenRun(flat: Float64Array, width: number, height: number, view: CanvasView): Vec2[] {
  const out: Vec2[] = [];
  for (let i = 0; i < flat.length; i += 2) out.push(screenPoint({ x: flat[i], y: flat[i + 1] }, width, height, view));
  return out;
}

/** The direction of a dimension line on screen where its number stands (at the point of the line nearest `at`). */
function dimensionAngle(path: Vec2[], at: Vec2): number {
  let nearest = 0;
  for (let i = 1; i < path.length; i++) if (Math.hypot(path[i].x - at.x, path[i].y - at.y) < Math.hypot(path[nearest].x - at.x, path[nearest].y - at.y)) nearest = i;
  const beside = (i: number) => (Number.isFinite(path[i].x) ? path[i] : path[nearest]);
  const before = beside(Math.max(0, nearest - 1)), after = beside(Math.min(path.length - 1, nearest + 1));
  return Math.atan2(after.y - before.y, after.x - before.x);
}

function drawDimension(context: CanvasRenderingContext2D, measured: MeasureValue, quantity: Quantity, at: Vec2, width: number, height: number, view: CanvasView, on: boolean, ink: string, size = 12, oneWay = false): void {
  const toScreen = (flat: Float64Array): Vec2[] => toScreenRun(flat, width, height, view);
  const { line, feet } = measured.dimension!;
  const path = toScreen(line);
  if (path.length < 2) return;
  const open = [feet[0].length === 0, feet[1].length === 0];
  const alpha = on ? .85 : .4;
  context.save();
  context.lineWidth = 1;
  let stroke: string | CanvasGradient = `rgba(${ink},${alpha})`;
  const [first, last] = [path[0], path[path.length - 1]];
  if ((open[0] || open[1]) && Math.hypot(last.x - first.x, last.y - first.y) > 1) {
    // Along the chord from one end to the other: clear at an open end, solid after a short fade.
    const fade = open[0] && open[1] ? .3 : .55;
    const gradient = context.createLinearGradient(first.x, first.y, last.x, last.y);
    gradient.addColorStop(0, `rgba(${ink},${open[0] ? 0 : alpha})`);
    if (open[0]) gradient.addColorStop(fade, `rgba(${ink},${alpha})`);
    if (open[1]) gradient.addColorStop(1 - fade, `rgba(${ink},${alpha})`);
    gradient.addColorStop(1, `rgba(${ink},${open[1] ? 0 : alpha})`);
    stroke = gradient;
  }
  context.strokeStyle = stroke;
  // A NaN point stands where the line goes over the rim of the elliptic disk and comes in opposite.
  const trace = (points: Vec2[]) => {
    let lifted = true;
    for (const p of points) {
      if (!Number.isFinite(p.x)) { lifted = true; continue; }
      if (lifted) context.moveTo(p.x, p.y);
      else context.lineTo(p.x, p.y);
      lifted = false;
    }
  };
  context.beginPath();
  trace(path);
  context.stroke();
  context.strokeStyle = `rgba(${ink},${alpha})`;
  context.beginPath();
  for (const foot of feet) trace(toScreen(foot));
  context.stroke();
  // Arrowheads at the closed ends, pointing outwards along the line.
  const arrow = (tip: Vec2, from: Vec2) => {
    const angle = Math.atan2(tip.y - from.y, tip.x - from.x);
    context.beginPath();
    context.moveTo(tip.x, tip.y);
    context.lineTo(tip.x - 7 * Math.cos(angle - .3), tip.y - 7 * Math.sin(angle - .3));
    context.lineTo(tip.x - 7 * Math.cos(angle + .3), tip.y - 7 * Math.sin(angle + .3));
    context.closePath();
    context.fillStyle = `rgba(${ink},${on ? .85 : .5})`;
    context.fill();
  };
  // Where the way back takes another time, in a wind or by Funk's distance, only the way there has an arrow.
  if (!open[0] && !oneWay) arrow(path[0], path[Math.min(2, path.length - 1)]);
  if (!open[1]) arrow(path[path.length - 1], path[Math.max(0, path.length - 3)]);
  // The number sits where the engine put it, upright, just below the line and turned to run along it there.
  const along = dimensionAngle(path, at);
  const infinite = measured.value === Infinity;
  context.lineJoin = 'round';
  context.lineWidth = 3;
  context.strokeStyle = `rgba(${behind('5,8,14')},.75)`;
  context.textAlign = 'center';
  if (infinite) {
    // ∞ is a sign, not a number: it stays upright (turned along a steep line it would read as an 8) and stands
    // off the line on its lower side.
    let nx = -Math.sin(along), ny = Math.cos(along);
    if (ny < -1e-6 || (Math.abs(ny) <= 1e-6 && nx < 0)) { nx = -nx; ny = -ny; }
    context.font = uiFont(22);
    context.textBaseline = 'middle';
    context.strokeText('∞', at.x + nx * 14, at.y + ny * 14);
    context.fillStyle = `rgba(${inkRgb()},${on ? 1 : .9})`;
    context.fillText('∞', at.x + nx * 14, at.y + ny * 14);
    context.restore();
    return;
  }
  // The number is turned to run along the line, and kept the right way up.
  const angle = along > Math.PI / 2 || along < -Math.PI / 2 ? along + Math.PI : along;
  context.translate(at.x, at.y);
  context.rotate(angle);
  context.font = uiFont(size);
  context.textBaseline = 'top';
  const text = spacetime ? measureText(quantity, measured.value, true) : measureNumber(measured.value);
  context.strokeText(text, 0, 6);
  context.fillStyle = Number.isFinite(measured.value) ? `rgba(${inkRgb()},${on ? 1 : .88})` : `rgba(${inkRgb()},.45)`;
  context.fillText(text, 0, 6);
  context.restore();
}

/** The lower left corner of each text object, in world units. Set by the app. */
let textPositions = new Map<number, Vec2>();
export function setTextPositions(at: Map<number, Vec2>): void { textPositions = at; }
/** What the texts with values in them say now. Those that are gone stay, for the time they take to fade out. */
const liveTexts = new Map<number, string>();
export function setLiveText(id: number, shown: string | null): void { if (shown === null) liveTexts.delete(id); else liveTexts.set(id, shown); }
const wordsOf = (id: number, content: string) => liveTexts.get(id) ?? content;
export function textPosition(id: number): Vec2 | undefined { return textPositions.get(id); }
const TEXT_LINE = 18;
const textFont = () => uiFont(14);
let textWidths: CanvasRenderingContext2D | null = null;

/** The text laid out, if it has formulas. */
function laidOf(id: number, content: string): Laid | null {
  const px = isManim() ? 17 : 14;
  return laidText(id, wordsOf(id, content), textFont(), px, TEXT_LINE, isManim() ? px : px * BESIDE_SANS);
}
/** Why a formula in a text cannot be read. */
export const formulaProblem = (id: number, content: string): string | null => laidOf(id, content)?.wrong ?? null;
/** Whether every formula can be drawn. */
export const formulasDrawn = (construction: Construction): boolean => construction.objects.every((o) => o.hidden || o.kind.type !== 'text' || (laidOf(o.id, o.kind.data.content)?.ready ?? true));
/** Texts whose formulas were not there yet, and when those that were came. */
const awaited = new Set<number>(), arrivals = new Map<number, number>();
const ARRIVE_MS = 220;

/** The box a text covers on screen. */
function textBox(id: number, content: string, at: Vec2): { x: number; y: number; w: number; h: number; lines: string[]; laid: Laid | null } {
  const laid = laidOf(id, content);
  if (laid) return { x: at.x, y: at.y - laid.h - 6, w: laid.w + 12, h: laid.h + 6, lines: [], laid };
  content = wordsOf(id, content);
  textWidths ??= document.createElement('canvas').getContext('2d');
  const lines = content.split('\n');
  if (textWidths) textWidths.font = textFont();
  const w = Math.max(...lines.map((line) => textWidths?.measureText(line).width ?? line.length * 7)) + 12;
  const h = lines.length * TEXT_LINE + 6;
  return { x: at.x, y: at.y - h, w, h, lines, laid };
}

/** The texts that show: where each begins in the world, and the size of it on the screen, above and to the right of there. */
export function textFrames(construction: Construction): { at: Vec2; w: number; h: number }[] {
  return construction.objects.flatMap((object) => {
    const at = textPositions.get(object.id);
    if (object.hidden || object.kind.type !== 'text' || !at) return [];
    const { w, h } = textBox(object.id, object.kind.data.content, at);
    return [{ at, w, h }];
  });
}

/** The topmost text under the screen point `(x, y)`. */
export function hitTestText(construction: Construction, x: number, y: number, width: number, height: number, view: CanvasView): number | null {
  for (let i = construction.objects.length - 1; i >= 0; i--) {
    const object = construction.objects[i];
    if (object.hidden || object.kind.type !== 'text') continue;
    const world = textPositions.get(object.id);
    if (!world) continue;
    const box = textBox(object.id, object.kind.data.content, screenPoint(world, width, height, view));
    if (x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h) return object.id;
  }
  return null;
}

/** `write` (0..1) is how far Manim's Write has gone: the outline of the letters is drawn from left to right, and the
 *  fill follows half a step behind. */
function drawText(context: CanvasRenderingContext2D, object: GeometryObject, at: Vec2, on: boolean, alpha: number, write = 1): void {
  if (object.kind.type !== 'text' || alpha <= .003) return;
  const box = textBox(object.id, object.kind.data.content, at), { laid } = box;
  if (laid && !laid.ready) { awaited.add(object.id); return; }
  if (awaited.delete(object.id)) arrivals.set(object.id, performance.now());
  const arrival = arrivals.get(object.id);
  context.save();
  context.globalAlpha = arrival === undefined ? alpha : alpha * Math.min(1, (performance.now() - arrival) / ARRIVE_MS);
  context.font = textFont();
  context.textAlign = 'left';
  context.textBaseline = 'middle';
  if (on) {
    context.beginPath();
    context.roundRect(box.x, box.y, box.w, box.h, 7);
    context.fillStyle = `rgba(${behind('20,40,60')},.82)`;
    context.fill();
    context.strokeStyle = `rgba(${accent()},.6)`;
    context.lineWidth = 1;
    context.stroke();
  }
  const ink = inkOf(object.style, false);
  const each = (draw: (line: string, x: number, y: number) => void) =>
    box.lines.forEach((line, row) => draw(line, box.x + 6, box.y + 3 + TEXT_LINE * (row + .5)));
  if (write < 1) {
    const outline = Math.min(1, write * 1.6), fill = Math.max(0, (write - .4) / .6);
    context.save();
    context.beginPath();
    context.rect(box.x, box.y - 4, box.w * outline, box.h + 8);
    context.clip();
    context.strokeStyle = `rgba(${ink},${1 - fill * .6})`;
    context.lineWidth = .8;
    if (laid) paint(context, laid, box.x + 6, box.y + 3, textFont(), true);
    each((line, x, y) => context.strokeText(line, x, y));
    context.restore();
    context.fillStyle = `rgba(${ink},${fill})`;
  } else {
    context.fillStyle = `rgba(${ink},${on ? 1 : .92})`;
  }
  if (laid) paint(context, laid, box.x + 6, box.y + 3, textFont());
  each((line, x, y) => context.fillText(line, x, y));
  context.restore();
}

/** What the number written at an object that shows is: a region under a graph has one unless it is hidden, and says itself which. */
const writtenQuantity = (object: GeometryObject): Quantity | null =>
  object.hidden ? null : object.kind.type === 'measure' ? object.kind.data.quantity : object.kind.type === 'graph_area' && !object.style?.size_hidden ? 'area' : null;

/** The topmost measurement whose number is under the screen point `(x, y)`. */
export function hitTestMeasure(construction: Construction, x: number, y: number, width: number, height: number, view: CanvasView): number | null {
  if (!measureValues.size) return null;
  textWidths ??= document.createElement('canvas').getContext('2d');
  for (let i = construction.objects.length - 1; i >= 0; i--) {
    const object = construction.objects[i];
    const quantity = writtenQuantity(object);
    if (!quantity) continue;
    const words = quantity === 'corner' ? cornerWords.get(object.id) : undefined;
    if (words && Math.abs(x - words.x) <= words.half && Math.abs(y - words.y) <= words.tall / 2) return object.id;
    if (quantity === 'corner') continue;
    const measured = measureValues.get(object.id);
    if (!measured || !Number.isFinite(measured.x) || !Number.isFinite(measured.y)) continue;
    const at = screenPoint({ x: measured.x, y: measured.y }, width, height, view);
    const size = measureSize(object.style);
    if (textWidths) textWidths.font = uiFont(size);
    if (measured.dimension) {
      // The number stands just below its line, turned to run along it: test in the frame of the number.
      const path = toScreenRun(measured.dimension.line, width, height, view);
      if (path.length < 2) continue;
      const text = spacetime ? measureText(quantity, measured.value, true) : measureNumber(measured.value);
      let angle = dimensionAngle(path, at);
      if (angle > Math.PI / 2 || angle < -Math.PI / 2) angle += Math.PI;
      const dx = x - at.x, dy = y - at.y;
      const u = dx * Math.cos(angle) + dy * Math.sin(angle), v = -dx * Math.sin(angle) + dy * Math.cos(angle);
      const half = (textWidths?.measureText(text).width ?? text.length * 7) / 2 + 3;
      if (Math.abs(u) <= half && v >= 3 && v <= size + 9) return object.id;
      continue;
    }
    const text = measureText(quantity, measured.value, !!spacetime, measured.imaginary, measured.name);
    const half = (textWidths?.measureText(text).width ?? text.length * 7) / 2 + 7;
    if (Math.abs(x - at.x) <= half && Math.abs(y - at.y) <= (size + 8) / 2) return object.id;
  }
  return null;
}

/** Each visible measurement as a small label at the place the engine chose for it. */
function drawMeasures(context: CanvasRenderingContext2D, construction: Construction, width: number, height: number, view: CanvasView, lit: (id: number) => boolean): void {
  if (!measureValues.size) return;
  context.save();
  context.globalAlpha = calm();
  context.font = uiFont(12);
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  for (const object of construction.objects) {
    const quantity = writtenQuantity(object);
    // What is said of a corner has a figure of its own.
    if (!quantity || quantity === 'corner') continue;
    const measured = measureValues.get(object.id);
    if (!measured) continue;
    const at = screenPoint({ x: measured.x, y: measured.y }, width, height, view);
    if (at.x < -80 || at.y < -20 || at.x > width + 80 || at.y > height + 20) continue;
    const on = lit(object.id);
    const size = measureSize(object.style);
    if (measured.dimension) {
      drawDimension(context, measured, quantity, at, width, height, view, on, inkOf(object.style, on), size, !!(construction.geometry?.gauge?.wind || construction.geometry?.domain?.funk));
      continue;
    }
    context.font = uiFont(size);
    const text = measureText(quantity, measured.value, !!spacetime, measured.imaginary, measured.name);
    const half = context.measureText(text).width / 2 + 7;
    const tall = size + 8;
    context.beginPath();
    context.roundRect(at.x - half, at.y - tall / 2, half * 2, tall, 6);
    context.fillStyle = on ? `rgba(${behind('20,40,60')},.82)` : `rgba(${behind('8,12,20')},.62)`;
    context.fill();
    context.lineWidth = 1;
    context.strokeStyle = `rgba(${inkOf(object.style, on)},${on ? .9 : .45})`;
    context.stroke();
    context.fillStyle = Number.isFinite(measured.value) ? `rgba(${inkRgb()},${on ? 1 : .88})` : `rgba(${inkRgb()},.45)`;
    context.fillText(text, at.x, at.y + .5);
  }
  context.restore();
}

/** The regions of places nearest to some points, each in a colour, and the lines between them or between neighbours. New regions
 *  grow out of their points until they meet, and the line between neighbours out of its middle. */
function drawNearest(context: CanvasRenderingContext2D, object: GeometryObject, emphasised: boolean, alpha: number, shown: number, width: number, height: number, view: CanvasView): void {
  const diagram = diagrams.get(object.id);
  if (!diagram || alpha <= .003) return;
  const manim = isManim(), grown = smoothStep(shown), links = !diagram.cells.length;
  const trace = (run: Float64Array, x: number, y: number, share: number) => {
    for (let i = 0; i < run.length; i += 2) {
      const p = screenPoint({ x: x + (run[i] - x) * share, y: y + (run[i + 1] - y) * share }, width, height, view);
      if (i) context.lineTo(p.x, p.y); else context.moveTo(p.x, p.y);
    }
  };
  context.save();
  context.globalAlpha = alpha * (manim ? .34 : .13) * Math.min(1, shown * 4);
  diagram.cells.forEach((cell, k) => {
    context.fillStyle = regionTone(k);
    context.beginPath();
    trace(cell.ring, cell.x, cell.y, grown);
    context.closePath();
    context.fill();
  });
  context.beginPath();
  for (const run of diagram.runs) {
    const last = run.length - 2, half = 2 * Math.floor(last / 4);
    trace(run, last > 2 ? run[half] : (run[0] + run[last]) / 2, last > 2 ? run[half + 1] : (run[1] + run[last + 1]) / 2, links ? grown : 1);
  }
  context.lineCap = context.lineJoin = 'round';
  const style = toned(object, emphasised), line = style?.width ?? (manim ? 2.6 : 1.5), strength = alpha * (links ? Math.min(1, shown * 4) : grown * grown);
  context.strokeStyle = `rgb(${inkOf(style, emphasised)})`;
  context.setLineDash(DASH_PATTERNS[style?.dash ?? 'solid'].map((v) => v * Math.max(line, 1.2)));
  if (!manim) {
    context.globalAlpha = strength * (emphasised ? .26 : .12);
    context.lineWidth = line + 5;
    context.stroke();
  }
  context.globalAlpha = strength;
  context.lineWidth = line + (emphasised ? .8 : 0);
  context.stroke();
  context.restore();
}

/** How many of the arrows along the way round are drawn, and the most room one takes on the screen. */
const CARRIED = 24, CARRIED_PX = 30;
/** An arrow carried round a polygon: where it was on its way, faintly, and at the corner it comes back to how far it has
 *  turned. While `round` goes from 0 to 1 it is on its way. */
function drawCarried(context: CanvasRenderingContext2D, object: GeometryObject, alpha: number, round: number, shown: number, width: number, height: number, view: CanvasView): void {
  const arrows = carried.get(object.id), n = arrows ? arrows.length / 4 : 0;
  if (!arrows || n < 2 || alpha <= .003) return;
  const place = (k: number) => screenPoint({ x: arrows[4 * k], y: arrows[4 * k + 1] }, width, height, view);
  let length = 0;
  for (let k = 1, a = place(0); k < n; k++) { const b = place(k); length += Math.hypot(b.x - a.x, b.y - a.y); a = b; }
  const size = Math.min(CARRIED_PX, length / CARRIED * 1.1), manim = isManim(), ink = inkOf(object.style, false), bright = object.style?.color ? ink : accent();
  const draw = (x: number, y: number, dx: number, dy: number, color: string, strength: number, line: number, long = size) => {
    if (strength <= .003) return;
    const head = Math.min(long * .42, 4 + line * 2), tip = { x: x + dx * long, y: y - dy * long };
    context.globalAlpha = alpha * strength;
    context.strokeStyle = context.fillStyle = `rgb(${color})`;
    context.lineWidth = line;
    context.beginPath();
    context.moveTo(x, y);
    context.lineTo(tip.x - dx * head * .8, tip.y + dy * head * .8);
    context.stroke();
    context.beginPath();
    context.moveTo(tip.x, tip.y);
    context.lineTo(tip.x - dx * head - dy * head * .45, tip.y + dy * head - dx * head * .45);
    context.lineTo(tip.x - dx * head + dy * head * .45, tip.y + dy * head + dx * head * .45);
    context.fill();
  };
  context.save();
  context.lineCap = 'round';
  alpha *= Math.min(1, shown * 5);
  // One that is sent round again lets go of how it stood before it sets out.
  const before = shown < 1 ? 0 : Math.max(0, 1 - round / .08), gone = smoothStep(round) * (n - 1), there = Math.max(before, Math.min(1, Math.max(0, (round - .9) / .1)));
  for (let i = 1; i < CARRIED; i++) {
    const k = Math.round(i * (n - 1) / CARRIED), p = place(k);
    // Those it has passed stand out; on a new one the others come as it gets to them.
    const passed = Math.max(before, Math.min(1, Math.max(0, (gone - k) / 3 + 1))), least = .35 * shown;
    draw(p.x, p.y, arrows[4 * k + 2], arrows[4 * k + 3], ink, .42 * (least + (1 - least) * passed), manim ? 1.8 : 1.3);
  }
  const home = place(0), end = 4 * (n - 1), long = Math.min(CARRIED_PX, size * 1.5);
  // By how much it has turned, as a wedge between how it left and how it is back.
  const from = Math.atan2(arrows[3], arrows[2]), turn = (measureValues.get(object.id)?.value ?? 0) * Math.PI / 180;
  const open = Math.sign(turn) * Math.min(Math.PI * 2, Math.abs(turn)) * there;
  if (Math.abs(open) > 1e-3) {
    context.globalAlpha = alpha * (manim ? .55 : .28);
    context.fillStyle = `rgb(${manim ? MANIM_JADE : bright})`;
    context.beginPath();
    context.moveTo(home.x, home.y);
    context.arc(home.x, home.y, long * .72, -from, -(from + open), open > 0);
    context.closePath();
    context.fill();
  }
  draw(home.x, home.y, arrows[2], arrows[3], ink, .95, manim ? 2.4 : 1.8, long);
  const k = Math.min(n - 2, Math.floor(gone)), part = gone - k, a = place(k), b = place(k + 1);
  const dx = arrows[4 * k + 2] * (1 - part) + arrows[4 * k + 6] * part, dy = arrows[4 * k + 3] * (1 - part) + arrows[4 * k + 7] * part, whole = Math.hypot(dx, dy) || 1;
  const main = (x: number, y: number, dx: number, dy: number, strength: number) => {
    // In Space it goes in a soft light of its own.
    if (!manim) draw(x, y, dx, dy, bright, .22 * strength, 7, long);
    draw(x, y, dx, dy, bright, strength, manim ? 3 : 2.2, long);
  };
  main(home.x, home.y, arrows[end + 2], arrows[end + 3], round < 1 ? before : 1);
  if (round < 1) main(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part, dx / whole, dy / whole, 1 - before);
  context.restore();
}

const SHADOW = legible('160,200,255');
/** Where the 3D points stand over the Oxy plane: a dim ring, with the height when it is not on the plane. */
function drawShadows(context: CanvasRenderingContext2D, extras: Extras, width: number, height: number, view: CanvasView): void {
  for (const s of extras.shadows ?? []) {
    const p = screenPoint({ x: s.x, y: s.y }, width, height, view);
    if (p.x < -20 || p.y < -20 || p.x > width + 20 || p.y > height + 20) continue;
    context.beginPath();
    context.arc(p.x, p.y, 4, 0, Math.PI * 2);
    context.strokeStyle = `rgba(${SHADOW},.55)`;
    context.setLineDash([2, 2]);
    context.lineWidth = 1;
    context.stroke();
    context.setLineDash([]);
    context.fillStyle = `rgba(${SHADOW},.5)`;
    context.font = uiFont(10);
    const z = Math.abs(s.z) > 1e-6 ? ` z=${Math.round(s.z * 100) / 100}` : '';
    context.fillText(`${s.label ?? ''}${z}`, p.x + 8, p.y - 8);
  }
}

/** A point of a Laguerre plane is a circle of radius 0: when all radii grow it is this thin circle, and the dot its centre. */
function drawGrown(pen: Pen, maps: SceneMaps, object: GeometryObject, width: number, height: number, view: CanvasView, progress: number, on: boolean, alpha: number): void {
  if (!isPointObject(object) || !hyperbolicShapes?.has(object.id) || alpha <= .003) return;
  pen.beginPath();
  traceCurve(pen, maps, object, width, height, view, progress, null);
  pen.stroke(strokeOf(on, { ...toned(object, on), width: isManim() ? 2 : 1.1 }), Math.min(1, alpha) * .6);
}

/** Fades out the objects that were just deleted. */
function drawGhosts(context: CanvasRenderingContext2D, extras: Extras, width: number, height: number, view: CanvasView, margin: number): void {
  const now = curveShapes();
  for (const ghost of extras.ghosts ?? []) {
    const t = Math.min(1, Math.max(0, (extras.now - ghost.t0) / GHOST_MS));
    if (t >= 1) continue;
    useShapes(ghost.shapes ?? now);
    const manim = isManim();
    // Manim's FadeOut on its smooth rate; Space lets points exhale a ring.
    const alpha = manim ? 1 - smooth(t) : 1 - smoothStep(t);
    const maps: SceneMaps = { positions: ghost.positions, straights: ghost.straights, circles: ghost.circles };
    drawDual(canvasPen(context), (dot) => drawDot(context, dot), ghost.objects, extras, width, height, view, () => false, alpha);
    for (const object of ghost.objects) {
      if (isPointObject(object)) {
        // Points exhale a ring as they go.
        const position = ghost.positions.get(object.id);
        if (!position) continue;
        drawGrown(canvasPen(context), maps, object, width, height, view, 1, false, alpha);
        for (const dot of dotsOf(ghost.positions, object, width, height, false, view, margin, alpha)) { drawDot(context, dot); setNameInk(context); drawPointName(context, dot, object, 1); context.globalAlpha = 1; }
        if (manim) continue;
        const p = screenPoint(position, width, height, view);
        context.beginPath();
        context.arc(p.x, p.y, 6 + 26 * easeOut(t), 0, Math.PI * 2);
        context.strokeStyle = `rgba(${inkRgb()},${.5 * (1 - t)})`;
        context.lineWidth = 1;
        context.stroke();
      } else if (object.kind.type === 'text') {
        const world = ghost.texts?.get(object.id);
        if (world) drawText(context, object, screenPoint(world, width, height, view), false, alpha);
      } else {
        drawFill(context, maps, object, width, height, view, 1, false, alpha);
        if (finite) drawFiniteCurve(canvasPen(context), (dot) => drawDot(context, dot), wholeCurve(finite, object.id), object, width, height, view, 1, false, alpha);
        else drawCurve(canvasPen(context), maps, object, width, height, view, 1, false, alpha);
        drawLineMarks(context, object, alpha, false, width, height, view);
        drawCurveName(context, object, alpha, width, height, view);
        drawCarried(context, object, alpha, 1, 1, width, height, view);
        drawNearest(context, object, false, alpha, 1, width, height, view);
        if (object.style?.arrow && object.kind.type === 'segment') drawArrowhead(canvasPen(context), maps, object, width, height, view, Math.min(1, alpha));
      }
    }
  }
  useShapes(now);
}

/** Rings the defining points of a selected line, circle or derived object. */
function drawSelectionHandles(
  context: CanvasRenderingContext2D,
  construction: Construction,
  pointPositions: PointPositions,
  selectedId: number | null,
  width: number,
  height: number,
  view: CanvasView,
): void {
  const selected = construction.objects.find((object) => object.id === selectedId);
  if (!selected || isPointObject(selected)) return;
  const pointIds = new Set(construction.objects.filter(isPointObject).map((object) => object.id));
  context.save();
  context.strokeStyle = `rgba(${accent()},.85)`;
  context.lineWidth = 1.2;
  context.setLineDash([3, 3]);
  for (const [key, value] of Object.entries(selected.kind.data as Record<string, unknown>)) {
    if (key === 'index') continue;
    for (const id of Array.isArray(value) ? value : [value]) {
      if (typeof id !== 'number' || !pointIds.has(id)) continue;
      const position = pointPositions.get(id);
      if (!position) continue;
      const p = screenPoint(position, width, height, view);
      context.beginPath();
      context.arc(p.x, p.y, 10, 0, Math.PI * 2);
      context.stroke();
    }
  }
  context.restore();
}

let layerMade: CurveLayer | null | undefined;
let layerLost = (): void => {};
/** Told when the graphics card has dropped the layer, whose part of the picture is then to be drawn again. */
export function onLayerLost(listener: () => void): void { layerLost = listener; }
/** The WebGL layer of the curves and points; null where Canvas 2D draws them. A lost layer is made anew. */
function curveLayer(): CurveLayer | null {
  if (layerMade === undefined || layerMade?.lost) layerMade = CurveLayer.make(() => layerLost());
  return layerMade;
}
/** Makes ready for a kaleidoscope while there is nothing else to do, so that the first one comes without a halt. */
export function prepareCopies(): void { curveLayer()?.prepareCopies(); }

/** The two passes of a glowing stroke: its colour, and the width and strength of the core and of the halo. */
function strokeOf(emphasised: boolean, style?: ObjectStyle): CurveStroke {
  // Manim's strokes are wider and flat: no halo (glow() is 0 there) and no softening.
  const core = style?.width ?? (isManim() ? (emphasised ? 3.6 : 3) : (emphasised ? 2.4 : 1.7));
  const light = glow();
  return {
    rgb: inkOf(style, emphasised),
    core, coreAlpha: emphasised || isManim() ? 1 : .9,
    // One halo pass instead of two: a wide stroke is the most expensive thing drawn per frame.
    halo: core * (emphasised ? 4.4 : 4.2), haloAlpha: light > .01 ? (emphasised ? .13 : .08) * light : 0,
    // The soft halo only follows solid lines faithfully; dashes keep it, scaled to the stroke.
    dash: DASH_PATTERNS[style?.dash ?? 'solid'].map((v) => v * Math.max(core, 1.2)),
  };
}

const plainStroke = (rgb: string, core: number, coreAlpha: number): CurveStroke => ({ rgb, core, coreAlpha, halo: 0, haloAlpha: 0 });

/** What curves are stroked with: the WebGL layer, or Canvas 2D. */
type Pen = PathSink & Pick<CurveLayer, 'beginPath' | 'stroke' | 'glow' | 'triangle'>;

/** A Canvas 2D pen. A stroke has a soft halo: a wide faint pass under a crisp one. */
function canvasPen(context: CanvasRenderingContext2D): Pen {
  return {
    beginPath: () => context.beginPath(),
    moveTo: (x, y) => context.moveTo(x, y),
    lineTo: (x, y) => context.lineTo(x, y),
    arc: (x, y, radius, start, end, anticlockwise) => context.arc(x, y, radius, start, end, anticlockwise),
    closePath: () => context.closePath(),
    stroke: ({ rgb, core, coreAlpha, halo, haloAlpha, dash }, alpha = 1) => {
      context.lineCap = context.lineJoin = 'round';
      context.globalAlpha = alpha;
      context.setLineDash([...(dash ?? [])]);
      if (haloAlpha > 0) {
        context.strokeStyle = `rgba(${rgb},${haloAlpha})`;
        context.lineWidth = halo;
        context.stroke();
      }
      context.strokeStyle = `rgba(${rgb},${coreAlpha})`;
      context.lineWidth = core;
      context.stroke();
      context.setLineDash([]);
      context.globalAlpha = 1;
    },
    glow: (x, y, radius, alpha, rgb) => stampSprite(context, x, y, radius, alpha, rgb),
    triangle: (corners, rgb, alpha) => {
      context.beginPath();
      for (const { x, y } of corners) context.lineTo(x, y);
      context.closePath();
      context.globalAlpha = alpha;
      context.fillStyle = `rgb(${rgb})`;
      context.fill();
      context.globalAlpha = 1;
    },
  };
}

/** Draw-in progress (0..1, eased) of an object, or 1 when it is not animating. */
function sweepProgress(extras: Extras, id: number): number {
  const start = extras.sweeps?.get(id);
  return start === undefined ? 1 : Math.min(1, Math.max(0, (extras.now - start) / SWEEP_MS));
}

function revealProgress(extras: Extras, id: number): number {
  const drawn = extras.draw?.get(id);
  if (drawn !== undefined) return drawn;
  const start = extras.reveals.get(id);
  if (start === undefined) return 1;
  // Manim's Create: one second, on its `smooth` rate function.
  if (isManim()) return smooth(Math.min(1, Math.max(0, (extras.now - start) / MANIM_RUN_MS)));
  // Eases in and out so the stroke visibly travels instead of snapping across.
  const t = Math.min(1, Math.max(0, (extras.now - start) / REVEAL_MS));
  return t * t * (3 - 2 * t) * .35 + easeOut(t) * .65;
}

/** A colour part of the way from one `r,g,b` to another, as `#rrggbb`. */
function mixed(from: string, to: string, t: number): string {
  const a = from.split(',').map(Number), b = to.split(',').map(Number);
  return `#${a.map((v, i) => Math.round(v + (b[i] - v) * t).toString(16).padStart(2, '0')).join('')}`;
}

/** How a point is drawn, or null when it is off the screen or has not grown yet. */
function dotAt(position: Vec2, object: GeometryObject, width: number, height: number, emphasised: boolean, view: CanvasView, margin: number, alpha: number, pulse: number, grow: number, light: number): Dot | null {
  const p = screenPoint(position, width, height, view);
  if (p.x < -margin || p.y < -margin || p.x > width + margin || p.y > height + margin) return null; // off-screen
  const derived = object.kind.type !== 'point';
  const manim = isManim();
  const base = inkOf(toned(object, emphasised), emphasised);
  const rgb = manim && pulse > 0 ? rgbOf({ color: mixed(base, accent(), pulse) }) : base;
  // Indicated, Manim swells it by a fifth in yellow; Space lets it flare.
  const size = (object.style?.point_size ?? pointSize(object)) * (1 + (manim ? .2 : .7) * pulse) * grow;
  if (size <= .05) return null;
  // A point on the boundary circle of the Poincaré disk, or a projective point at infinity, is not in the plane: drawn hollow.
  const ideal = isAtInfinity(position) || idealPoints.has(object.id);
  return {
    x: p.x, y: p.y, size, rgb, alpha: Math.min(1, alpha),
    glow: ((emphasised ? 26 : 17) + 34 * pulse) * Math.max(.6, size / 3.6), glowAlpha: light > .01 ? Math.min(1, (emphasised ? .85 : .6) + .4 * pulse) * light : 0,
    ring: (derived || emphasised) && !manim ? (emphasised ? 7.5 : 5.5) : 0, ringRgb: emphasised ? rgb : inkRgb(), ringAlpha: emphasised ? .85 : .5,
    hollow: ideal ? (manim ? `${behind('17,17,17')},.95` : `${behind('6,9,15')},.92`) : null,
  };
}

/** A point as it is drawn. On the rim of the projective disk it is also at the opposite place: the same point, drawn again with the same effects. */
function dotsOf(positions: PointPositions, object: GeometryObject, width: number, height: number, emphasised: boolean, view: CanvasView, margin: number, alpha = 1, pulse = 0, grow = 1, light = glow()): Dot[] {
  const position = positions.get(object.id);
  return (position ? spotsOf(object.id, position) : [])
    .map((spot) => dotAt(spot, object, width, height, emphasised, view, margin, alpha, pulse, grow, light)).filter((dot) => dot !== null);
}

function drawDot(context: CanvasRenderingContext2D, dot: Dot): void {
  context.save();
  context.globalAlpha = dot.alpha;
  if (dot.glowAlpha > 0) stampSprite(context, dot.x, dot.y, dot.glow, dot.glowAlpha, dot.rgb);
  context.beginPath();
  context.arc(dot.x, dot.y, dot.size, 0, Math.PI * 2);
  context.fillStyle = dot.hollow ? `rgba(${dot.hollow})` : `rgb(${dot.rgb})`;
  context.fill();
  if (dot.hollow) {
    context.lineWidth = 1.8;
    context.strokeStyle = `rgb(${dot.rgb})`;
    context.stroke();
  }
  if (dot.ring) {
    context.beginPath();
    context.arc(dot.x, dot.y, dot.ring, 0, Math.PI * 2);
    context.strokeStyle = `rgba(${dot.ringRgb},${dot.ringAlpha})`;
    context.lineWidth = 1;
    context.stroke();
  }
  context.restore();
}

/** Names on their way: where each was (right, down) and how strongly it was drawn. */
const nameMoves = new Map<number, { t0: number; from: [number, number, number] }>();
const nameRest = (object: GeometryObject): [number, number, number] => [object.style?.name_offset?.[0] ?? 0, object.style?.name_offset?.[1] ?? 0, (isPointObject(object) ? object.style?.name_hidden : !object.style?.name_shown) ? 0 : 1];

/** Where a name stands from its usual place now (that of a point right and down, that of a curve along it and away from it) and how strongly it is drawn. */
function namePlace(object: GeometryObject): [number, number, number] {
  const rest = nameRest(object), move = nameMoves.get(object.id);
  if (!move) return rest;
  const t = (performance.now() - move.t0) / NAME_MS;
  if (t >= 1) { nameMoves.delete(object.id); return rest; }
  return rest.map((to, i) => move.from[i] + (to - move.from[i]) * smoothStep(Math.max(0, t))) as [number, number, number];
}

/** Starts the names whose place or visibility differs between two states of the document on their way, and the angles of another kind. */
export function followNames(before: readonly GeometryObject[], after: readonly GeometryObject[]): void {
  const inner = new Map(before.flatMap((object) => (object.kind.type === 'angle' ? [[object.id, !!object.kind.data.inner]] : [])));
  for (const object of after) {
    const from = object.kind.type === 'angle' && inner.has(object.id) && inner.get(object.id) !== !!object.kind.data.inner && angleNow(object.id);
    if (from) angleMoves.set(object.id, { t0: performance.now(), from });
  }
  // What an object was marked by is where its marks start from.
  const marked = ({ style }: GeometryObject) => !!style && !!(style.ticks || style.parallel || style.arcs || style.square || style.size_hidden);
  const had = new Map(before.map((object) => [object.id, object]));
  for (const object of after) {
    const old = had.get(object.id);
    if (!old || !(marked(old) || marked(object)) || old.kind.type !== object.kind.type) continue;
    // Whether an angle was a right one is known where it is drawn.
    marksOf(old, hyperbolicAngleShapes.get(object.id)?.right).forEach((from, part) => eased(object.id, part, from));
  }
  const placed = (object: GeometryObject) => object.style?.name_hidden || object.style?.name_offset || object.style?.name_shown;
  if (!before.some(placed) && !after.some(placed)) return;
  const was = new Map(before.map((object) => [object.id, object]));
  for (const object of after) {
    const old = was.get(object.id);
    if (!old || nameRest(old).join() === nameRest(object).join()) continue;
    nameMoves.set(object.id, { t0: performance.now(), from: namePlace(old) });
  }
}

/** Whether a name is still on its way. One that is not drawn any more is let go. */
export function namesMoving(now: number): boolean {
  for (const moves of [nameMoves, angleMoves]) for (const [id, move] of moves) if (now - move.t0 > NAME_MS) moves.delete(id);
  for (const name of curveNames.values()) if (nameGlides(name, now)) return true;
  for (const move of markMoves.values()) if (now - move.t0 < NAME_MS) return true;
  for (const [id, t0] of arrivals) if (now - t0 > ARRIVE_MS) arrivals.delete(id);
  if (arrivals.size) return true;
  for (const area of areaCache.values()) if (area.old) return true;
  return nameMoves.size + angleMoves.size > 0;
}

/** The points that cars stand on. */
let parked: { of: Construction | null; points: ReadonlySet<number> } = { of: null, points: new Set() };
/** Where a name stands from its point, and the size of its letters: clear of a car that stands there. */
const nameSpot = (id = 0) => { const more = parked.points.has(id) ? 7 : 0; return isManim() ? { out: 12 + more, px: 18 } : { out: 10 + more, px: 11 }; };

/** Where the names of curves stand on the figure. */
let curveNames: ReadonlyMap<number, CurveName> = new Map();

/** How wide a name is, in the lettering of the names of points. */
export function nameWidth(name: string, px: number): number {
  textWidths ??= document.createElement('canvas').getContext('2d');
  if (!textWidths) return name.length * px;
  textWidths.font = isManim() ? `${px}px KaTeX_Main, "Latin Modern Roman", serif` : uiFont(px);
  return textWidths.measureText(name).width;
}

/** The names of curves the engine has to place, `[id, half width, half height, along, away, ...]`. */
export function namesToPlace(construction: Construction): number[] {
  const out: number[] = [];
  for (const object of construction.objects) {
    if (!object.label || isPointObject(object) || !(object.style?.name_shown || nameMoves.has(object.id))) continue;
    const [along, away, shown] = namePlace(object);
    if (shown > 0) out.push(object.id, nameWidth(object.label, nameSpot().px) / 2, nameSpot().px / 2, along, away);
  }
  return out;
}

/** Takes the places the engine gave them. */
export function setCurveNames(flat: ArrayLike<number>, scale: number): void {
  if (flat.length || curveNames.size) curveNames = nextNames(curveNames, flat, scale);
}

/** Which way each number of a name's offset moves it on the screen. */
export function nameAxes(object: GeometryObject): [Vec2, Vec2] {
  const name = curveNames.get(object.id);
  return isPointObject(object) || !name ? [{ x: 1, y: 0 }, { x: 0, y: 1 }] : [name.along, name.away];
}

/** The name of a curve, in the lettering of the names of points. */
function drawCurveName(context: CanvasRenderingContext2D, object: GeometryObject, alpha: number, width: number, height: number, view: CanvasView): void {
  const name = curveNames.get(object.id), strength = name && object.label ? alpha * namePlace(object)[2] : 0;
  if (strength <= .003) return;
  const { px } = nameSpot(), at = screenPoint(nameSpotNow(name!), width, height, view);
  setNameInk(context);
  context.globalAlpha = Math.min(1, strength);
  const x = at.x - nameWidth(object.label!, px) / 2, y = at.y + px * .35;
  if (isManim()) drawTexName(context, object.label!, x, y, px);
  else context.fillText(object.label!, x, y);
  context.globalAlpha = 1;
}

/** The object whose name is under the screen point `(x, y)`, of those that `among` allows. */
export function hitTestName(construction: Construction, positions: PointPositions, x: number, y: number, width: number, height: number, view: CanvasView, among: (object: GeometryObject) => boolean = () => true): number | null {
  for (let i = construction.objects.length - 1; i >= 0; i--) {
    const object = construction.objects[i], { out, px } = nameSpot(object.id);
    const written = curveNames.get(object.id);
    if (object.label && object.style?.name_shown && written && !object.hidden && among(object)) {
      const at = screenPoint(written, width, height, view);
      if (Math.abs(x - at.x) <= nameWidth(object.label, px) / 2 + 3 && Math.abs(y - at.y) <= px / 2 + 3) return object.id;
    }
    if (!isPointObject(object) || object.hidden || object.style?.name_hidden || !among(object)) continue;
    const position = positions.get(object.id);
    if (!position) continue;
    const p = screenPoint(position, width, height, view), [right, down] = nameRest(object);
    const left = p.x + out + right, base = p.y - out + down;
    if (x < left - 3 || y < base - px || y > base + 5) continue;
    const name = object.label ?? `P${object.id}`;
    if (x <= left + nameWidth(name, px) + 3) return object.id;
  }
  return null;
}

/** The colour and lettering of point names, set once for all of them: thousands of names are the slowest part of a frame. */
function setNameInk(context: CanvasRenderingContext2D): void {
  // The Manim stage names points in upright Computer Modern, in cream.
  context.fillStyle = `rgba(${inkRgb()},${isManim() ? .95 : .62})`;
  if (!isManim()) context.font = uiFont(11);
}

function drawPointName(context: CanvasRenderingContext2D, dot: Dot, object: GeometryObject, grow: number): void {
  const name = object.label ?? `P${object.id}`;
  const [right, down, shown] = namePlace(object);
  if (shown <= .003) return;
  // The name comes with the growing dot, and goes when paper is over it: another point may have come to the same place.
  context.globalAlpha = dot.alpha * grow * shown * Math.max(0, ((covers.get(object.id) ?? 1) - .2) / .8);
  const { out, px } = nameSpot(object.id), x = dot.x + out + right, y = dot.y - out + down;
  if (isManim()) drawTexName(context, name, x, y, px);
  else context.fillText(name, x, y);
}

/** Names of points that stand still, kept drawn: with thousands of them on the screen they are most of a frame, and
 *  while the pointer only passes over the drawing they are the same in every one. Where lines and points are on the canvas too,
 *  moving names go through the same sheet: letters laid down on those come out a little different at their edges, and would
 *  shimmer as they stop. */
const NAMES_KEPT = 200;
let nameSheet: HTMLCanvasElement | null = null;
let namesDrawn: { places: Float64Array; names: (string | number)[]; ink: string; kept: boolean } | null = null;
if (typeof document !== 'undefined') document.fonts?.addEventListener('loadingdone', () => { namesDrawn = null; });

function drawNames(context: CanvasRenderingContext2D, dots: [Dot, GeometryObject, number][], width: number, height: number, dpr: number, alone: boolean): void {
  const draw = (on: CanvasRenderingContext2D) => {
    if (dots.length) setNameInk(on);
    for (const [dot, object, grow] of dots) drawPointName(on, dot, object, grow);
    on.globalAlpha = 1;
  };
  if (dots.length < NAMES_KEPT) { namesDrawn = null; draw(context); return; }
  // The same names at the same places as in the frame before?
  const ink = `${isManim()}|${width}|${height}|${dpr}`, last = namesDrawn;
  let same = !!last && last.ink === ink && last.names.length === dots.length;
  const places = new Float64Array(dots.length * 3), names: (string | number)[] = new Array(dots.length);
  dots.forEach(([dot, object, grow], i) => {
    const [right, down, shown] = namePlace(object);
    places[3 * i] = dot.x + right; places[3 * i + 1] = dot.y + down; places[3 * i + 2] = dot.alpha * grow * shown; names[i] = object.label ?? object.id;
    if (same && (last!.places[3 * i] !== places[3 * i] || last!.places[3 * i + 1] !== places[3 * i + 1] || last!.places[3 * i + 2] !== places[3 * i + 2] || last!.names[i] !== names[i])) same = false;
  });
  if (!same && alone) { namesDrawn = { places, names, ink, kept: false }; draw(context); return; }
  if (!same || !last!.kept) {
    nameSheet ??= document.createElement('canvas');
    const { width: w, height: h } = context.canvas;
    if (nameSheet.width !== w || nameSheet.height !== h) { nameSheet.width = w; nameSheet.height = h; }
    const on = nameSheet.getContext('2d');
    if (!on) { draw(context); return; }
    on.setTransform(1, 0, 0, 1, 0, 0);
    on.clearRect(0, 0, w, h);
    on.setTransform(dpr, 0, 0, dpr, 0, 0);
    draw(on);
    namesDrawn = { places, names, ink, kept: true };
  }
  context.drawImage(nameSheet!, 0, 0, width, height);
}

const SET_APART = /[\u0370-\u03ff]+|\u2032+/g;
/** A name as TeX sets it: Latin letters and digits upright (KaTeX_Main), Greek letters in math italic (KaTeX_Math), and primes,
 *  which are large in that face, small and raised. */
export function drawTexName(context: CanvasRenderingContext2D, name: string, x: number, y: number, px: number): void {
  const upright = `${px}px KaTeX_Main, "Latin Modern Roman", serif`;
  const italic = `italic ${px}px KaTeX_Math, "Latin Modern Math", serif`;
  let at = x, from = 0;
  const run = (text: string, font: string, last = false, up = 0) => {
    if (!text) return;
    context.font = font;
    context.fillText(text, at, y - up);
    if (!last) at += context.measureText(text).width;
  };
  for (const match of name.matchAll(SET_APART)) {
    run(name.slice(from, match.index), upright);
    if (match[0][0] === '\u2032') run(match[0], `${px * .7}px KaTeX_Main, "Latin Modern Roman", serif`, false, px * .36);
    else run(match[0], italic);
    from = match.index! + match[0].length;
  }
  run(name.slice(from), upright, true);
}

/** Adds a curve to the current path (no stroking). `tips` receives the growing ends of an animating curve. */
/** A new conic grows from the middle of each of its pieces (the vertex) in both directions. */
function traceConic(context: PathSink, whole: Vec2[], width: number, height: number, progress: number, tips: number[] | null): void {
  for (const run of conicPieces(whole)) {
    const n = run.length, mid = Math.floor(n / 2), reach = Math.ceil(mid * Math.min(1, progress));
    const from = Math.max(0, mid - reach), to = Math.min(n - 1, mid + reach);
    let drawing = false;
    for (let i = from; i <= to; i++) {
      const p = run[i];
      const far = Math.abs(p.x - width / 2) > width * 4 || Math.abs(p.y - height / 2) > height * 4; // off in the distance
      if (far) { drawing = false; continue; }
      if (drawing) context.lineTo(p.x, p.y); else { context.moveTo(p.x, p.y); drawing = true; }
    }
    if (progress < 1 && tips) {
      tips.push(run[from].x, run[from].y);
      if (to !== from) tips.push(run[to].x, run[to].y);
    }
  }
}

function traceCurve(
  context: PathSink,
  maps: SceneMaps,
  object: GeometryObject,
  width: number,
  height: number,
  view: CanvasView,
  progress: number,
  tips: number[] | null,
  filling = false,
): void {
  const cx = width / 2 + view.x;
  const cy = height / 2 + view.y;
  const scale = WORLD_SCALE * view.zoom;
  const animating = progress < 1;

  const { positions: pointPositions } = maps;
  const straight = maps.straights.get(object.id);
  if (straight) {
    const dx = straight.direction.x * scale;
    const dy = -straight.direction.y * scale;
    const length = Math.hypot(dx, dy);
    if (length <= Number.EPSILON) return;
    const ax = cx + straight.origin.x * scale;
    const ay = cy - straight.origin.y * scale;
    // Unbounded ends run to just beyond the canvas edge, wherever the origin is.
    const span = clipToCanvas(ax, ay, dx, dy, width, height, 60);
    if (!span) return;
    const t0 = Math.max(straight.min, span[0]);
    const t1 = Math.min(straight.max, span[1]);
    if (t0 > t1) return;
    if (object.kind.type === 'fold' || object.kind.type === 'fold_layer') {
      // A crease goes out from its middle, and so do its dashes: those of two creases in one place lie on each other.
      const mid = (straight.min + straight.max) / 2, half = (straight.max - straight.min) / 2 * progress;
      for (const t of [mid - half, mid + half]) {
        context.moveTo(ax + dx * mid, ay + dy * mid);
        context.lineTo(ax + dx * t, ay + dy * t);
        if (animating && tips) tips.push(ax + dx * t, ay + dy * t);
      }
      return;
    }
    // Segments and rays grow from the first point toward the second; a line grows out of
    // the span between its two points toward both ends.
    const bothWays = !Number.isFinite(straight.min) && !Number.isFinite(straight.max);
    const lo = animating && bothWays ? t0 * progress : t0;
    const hi = animating ? (bothWays ? 1 + (t1 - 1) * progress : t0 + (t1 - t0) * progress) : t1;
    const x0 = ax + dx * lo;
    const y0 = ay + dy * lo;
    const x1 = ax + dx * hi;
    const y1 = ay + dy * hi;
    context.moveTo(x0, y0);
    context.lineTo(x1, y1);
    if (animating && tips) { tips.push(x1, y1); if (bothWays) tips.push(x0, y0); }
  } else if (hyperbolicShapes?.has(object.id)) {
    const run = hyperbolicShapes.get(object.id)!;
    // A curve of a curved space grows from its first end exactly as in the plane (a closed one draws its outline in the first
    // 55% of the time, then the fill blooms). The head sits between two vertices and is interpolated, so the growth is smooth
    // however few vertices the arc has, and the same glow rides it.
    const closed = isFilled(object);
    const segments = run.length / 2 - 1;
    const reach = animating ? Math.max(0, Math.min(1, closed ? progress / .55 : progress)) * segments : segments;
    const whole = Math.min(segments, Math.floor(reach));
    let tip = screenPoint({ x: run[0], y: run[1] }, width, height, view);
    context.moveTo(tip.x, tip.y);
    // Where the model shows only part of the curve, a NaN point stands between two runs: a stroke breaks
    // there and a fill is closed across it. NaN points whose y is 1 and 2 bracket a stretch along the rim of
    // the elliptic disk, which belongs to a region but is not one of its sides, and one whose y is 3 stands
    // between the two rings of such a region, which a fill does not join. One whose y is not above 0 stands before a
    // stretch that is -y strong: an endless line fades out where it is no longer followed.
    let broken = false, rim = false;
    for (let i = 1; i <= whole; i++) {
      if (!Number.isFinite(run[2 * i])) {
        const mark = run[2 * i + 1];
        if (mark <= 0) { if ('strength' in context) context.strength = -mark; broken = true; }
        else if (mark === 1 || mark === 2) rim = !filling && mark === 1;
        else broken = mark === 3 || !filling;
        continue;
      }
      tip = screenPoint({ x: run[2 * i], y: run[2 * i + 1] }, width, height, view);
      if (broken || rim) context.moveTo(tip.x, tip.y);
      else context.lineTo(tip.x, tip.y);
      broken = false;
    }
    if (!rim && whole < segments && Number.isFinite(run[2 * whole]) && Number.isFinite(run[2 * whole + 2])) {
      const f = reach - whole;
      const next = screenPoint({ x: run[2 * whole + 2], y: run[2 * whole + 3] }, width, height, view);
      tip = { x: tip.x + (next.x - tip.x) * f, y: tip.y + (next.y - tip.y) * f };
      context.lineTo(tip.x, tip.y);
    }
    if (animating && tips && (!closed || progress < .55)) tips.push(tip.x, tip.y);
    if (!animating && closed && (filling || !run.some(Number.isNaN))) context.closePath();
    if ('strength' in context) context.strength = 1;
  } else if (object.kind.type === 'polygon') {
    // On a curved surface it can have no sides: the shortest ways between its corners go round the surface.
    if (hyperbolicShapes) return;
    const corners = object.kind.data.vertices.map((id) => pointPositions.get(id));
    if (corners.some((corner) => !corner)) return;
    const screen = corners.map((corner) => screenPoint(corner!, width, height, view));
    if (!animating) {
      screen.forEach((p, index) => { if (index === 0) context.moveTo(p.x, p.y); else context.lineTo(p.x, p.y); });
      context.closePath();
    } else {
      // The outline is drawn edge by edge around the perimeter, ending where it started.
      const ring = [...screen, screen[0]];
      const lengths = ring.slice(1).map((p, i) => Math.hypot(p.x - ring[i].x, p.y - ring[i].y));
      let left = lengths.reduce((a, b) => a + b, 0) * Math.min(1, progress / .55);
      context.moveTo(ring[0].x, ring[0].y);
      let tip = ring[0];
      for (let i = 0; i < lengths.length && left > 0; i++) {
        const k = lengths[i] === 0 ? 1 : Math.min(1, left / lengths[i]);
        tip = { x: ring[i].x + (ring[i + 1].x - ring[i].x) * k, y: ring[i].y + (ring[i + 1].y - ring[i].y) * k };
        context.lineTo(tip.x, tip.y);
        left -= lengths[i];
      }
      if (tips && progress < .55) tips.push(tip.x, tip.y);
    }
  } else if (arcShapes.has(object.id)) {
    const arc = arcShapes.get(object.id)!;
    const c = screenPoint(arc.center, width, height, view);
    const radius = arc.radius * scale;
    if (c.x + radius < 0 || c.y + radius < 0 || c.x - radius > width || c.y - radius > height) return;
    const sweep = arc.sweep * (animating ? progress : 1);
    const sector = object.kind.type === 'sector';
    if (sector) context.moveTo(c.x, c.y);
    else context.moveTo(c.x + Math.cos(arc.start) * radius, c.y - Math.sin(arc.start) * radius);
    // Screen y points down, so world-anticlockwise is canvas-anticlockwise with negated angles.
    context.arc(c.x, c.y, radius, -arc.start, -(arc.start + sweep), true);
    if (sector && !animating) context.closePath();
    if (animating && tips) tips.push(c.x + Math.cos(arc.start + sweep) * radius, c.y - Math.sin(arc.start + sweep) * radius);
  } else if (object.kind.type === 'implicit') {
    if (paper?.folded) return; // all of it lies under paper
    // A new curve spreads outward from the origin of the plane.
    const runs = implicitRuns(object.id, width, height, view);
    const away = (p: Vec2) => Math.hypot(p.x - cx, p.y - cy);
    // A straight border has only two ends: while it spreads it is cut into short steps.
    const steps = (a: Vec2, b: Vec2) => (animating ? Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / 4)) : 1);
    let farthest = 0;
    if (animating) for (const run of runs) for (const p of run) farthest = Math.max(farthest, away(p));
    const reach = animating ? progress * farthest : Infinity;
    for (const run of runs) {
      let drawing = false;
      for (let i = 0; i < run.length; i++) {
        const a = run[Math.max(0, i - 1)], n = steps(a, run[i]);
        for (let k = 1; k <= n; k++) {
          const p = n === 1 ? run[i] : { x: a.x + (run[i].x - a.x) * k / n, y: a.y + (run[i].y - a.y) * k / n };
          if (animating && away(p) > reach) { drawing = false; continue; }
          if (drawing) context.lineTo(p.x, p.y); else { context.moveTo(p.x, p.y); drawing = true; }
        }
      }
    }
  } else if (object.kind.type === 'function') {
    // A new graph grows out of the origin (x = 0) towards both sides.
    const originX = Math.min(width, Math.max(0, cx));
    const reach = Math.max(originX, width - originX) * progress;
    for (const run of functionRuns(object.id, width, height, view)) {
      let drawing = false;
      for (const p of run) {
        const inside = !animating || Math.abs(p.x - originX) <= reach;
        if (!inside) { drawing = false; continue; }
        if (drawing) context.lineTo(p.x, p.y); else { context.moveTo(p.x, p.y); drawing = true; }
      }
    }
    if (animating && tips) {
      for (const run of functionRuns(object.id, width, height, view)) {
        const ends = run.filter((p) => Math.abs(p.x - originX) <= reach);
        if (!ends.length) continue;
        const right = ends.reduce((a, b) => (b.x > a.x ? b : a));
        const left = ends.reduce((a, b) => (b.x < a.x ? b : a));
        tips.push(right.x, right.y);
        if (left !== right) tips.push(left.x, left.y);
      }
    }
  } else if (conicShapes.has(object.id)) {
    traceConic(context, conicRun(object.id, width, height, view), width, height, progress, tips);
  } else if (maps.circles.has(object.id)) {
    const circle = maps.circles.get(object.id)!;
    const c = screenPoint(circle.center, width, height, view);
    const radius = circle.radius * scale;
    // Entirely off-screen circles are skipped.
    if (c.x + radius < 0 || c.y + radius < 0 || c.x - radius > width || c.y - radius > height) return;
    const through = object.kind.type === 'circle' ? pointPositions.get(object.kind.data.through) : undefined;
    const t = through ? screenPoint(through, width, height, view) : { x: c.x + radius, y: c.y };
    const start = Math.atan2(t.y - c.y, t.x - c.x);
    const sweep = Math.PI * 2 * progress;
    context.moveTo(c.x + Math.cos(start) * radius, c.y + Math.sin(start) * radius); // no stray connecting line
    context.arc(c.x, c.y, radius, start, start + (animating ? sweep : Math.PI * 2));
    if (animating && tips) tips.push(c.x + Math.cos(start + sweep) * radius, c.y + Math.sin(start + sweep) * radius);
  }
}

function drawPreview(path: Pen, preview: Preview, width: number, height: number, view: CanvasView): void {
  const dashed = { ...plainStroke(inkRgb(), 1.4, .6), dash: [6, 6] };
  if (preview.geodesic) {
    // Cut to the view: a guide can reach far past the screen, and a dashed stroke costs its whole length.
    const run = clipToView(preview.geodesic, view, width, height);
    if (run.length < 4) return;
    path.beginPath();
    // A NaN point separates two runs: the two branches of a hyperbola.
    let pen = false;
    for (let i = 0; i < run.length; i += 2) {
      if (!Number.isFinite(run[i])) { pen = false; continue; }
      const p = screenPoint({ x: run[i], y: run[i + 1] }, width, height, view);
      if (pen) path.lineTo(p.x, p.y); else path.moveTo(p.x, p.y);
      pen = true;
    }
    path.stroke(dashed);
    return;
  }
  if (preview.ring) {
    const c = screenPoint(preview.ring.center, width, height, view);
    path.beginPath();
    path.arc(c.x, c.y, preview.ring.radius * WORLD_SCALE * view.zoom, 0, Math.PI * 2);
    path.stroke(dashed);
    return;
  }
  const a = screenPoint(preview.from, width, height, view);
  const b = screenPoint(preview.to, width, height, view);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = Math.hypot(dx, dy);
  if (length < 2) return;
  path.beginPath();
  if (preview.kind === 'circle') {
    path.arc(a.x, a.y, length, 0, Math.PI * 2);
  } else {
    const span = clipToCanvas(a.x, a.y, dx, dy, width, height, 60) ?? [0, 0];
    const t0 = preview.kind === 'line' ? span[0] : 0;
    const t1 = preview.kind === 'segment' ? 1 : Math.max(0, span[1]);
    path.moveTo(a.x + dx * t0, a.y + dy * t0);
    path.lineTo(a.x + dx * t1, a.y + dy * t1);
  }
  path.stroke(dashed);
}

/** The parameter range over which the line `(x + dx·t, y + dy·t)` lies inside the canvas grown by `margin`; null if it misses it. */
function clipToCanvas(x: number, y: number, dx: number, dy: number, width: number, height: number, margin: number): [number, number] | null {
  let t0 = -Infinity;
  let t1 = Infinity;
  for (const [p, q] of [[-dx, x + margin], [dx, width + margin - x], [-dy, y + margin], [dy, height + margin - y]]) {
    if (Math.abs(p) < 1e-12) { if (q < 0) return null; continue; }
    const r = q / p;
    if (p < 0) t0 = Math.max(t0, r); else t1 = Math.min(t1, r);
  }
  return t0 <= t1 ? [t0, t1] : null;
}

/** Expanding rings that mark where something was just created. */
function drawPulses(context: CanvasRenderingContext2D, pulses: readonly Pulse[], now: number, width: number, height: number, view: CanvasView): void {
  if (!pulses.length) return;
  context.save();
  for (const pulse of pulses) {
    const p = screenPoint(pulse, width, height, view);
    for (const delay of [0, .18]) {
      const age = (now - pulse.t0) / 1000 - delay;
      if (age <= 0 || age >= .9) continue;
      const t = age / .9;
      const eased = 1 - Math.pow(1 - t, 4);
      context.beginPath();
      context.arc(p.x, p.y, 5 + 46 * eased, 0, Math.PI * 2);
      context.strokeStyle = `rgba(${accent()},${.75 * (1 - t)})`;
      context.lineWidth = 0.6 + 1.6 * (1 - t);
      context.stroke();
    }
  }
  context.restore();
}

/** A pushpin stuck in each pinned point, leaning away from the label. */
function drawPins(context: CanvasRenderingContext2D, construction: Construction, positions: PointPositions, extras: Extras, width: number, height: number, view: CanvasView): void {
  const gone = new Set(construction.objects.filter((o) => o.hidden || (((construction.hidden_layers ?? 0) >> (o.layer ?? 0)) & 1)).map((o) => o.id));
  for (const [id, pin] of extras.pins ?? []) {
    const at = positions.get(id);
    if (!at || gone.has(id) || pin.alpha <= 0) continue;
    const p = screenPoint(at, width, height, view);
    const alpha = pin.alpha * (extras.timeline?.get(id) ?? 1);
    context.save();
    context.translate(p.x, p.y);
    if (pin.ring > 0 && pin.ring < 1) {
      context.beginPath();
      context.arc(0, 0, 4 + pin.ring * 14, 0, Math.PI * 2);
      context.strokeStyle = legibleHex(TONES.fixed);
      context.lineWidth = 1.5;
      context.globalAlpha = alpha * (1 - pin.ring);
      context.stroke();
    }
    context.globalAlpha = alpha;
    context.rotate(-0.62);
    context.translate(0, -pin.lift * 22);
    context.lineCap = 'round';
    context.beginPath();
    context.moveTo(0, -1);
    context.lineTo(0, -9);
    context.strokeStyle = `rgb(${inkRgb()})`;
    context.lineWidth = 1.5;
    context.stroke();
    context.beginPath();
    context.roundRect(-6, -12, 12, 3.5, 1.75); // the rim against the paper
    context.moveTo(-2.6, -12); context.lineTo(-2.2, -17); context.lineTo(2.2, -17); context.lineTo(2.6, -12); context.closePath();
    context.roundRect(-5, -21, 10, 4.5, 2.25); // where the thumb goes
    context.shadowColor = legibleHex(TONES.fixed);
    context.shadowBlur = 9 * glow();
    context.fillStyle = legibleHex(TONES.fixed);
    context.fill();
    context.restore();
  }
}

/** Small badges that show where a constraint acts: plumb, parallel, perpendicular, equal, or a fixed distance. Pins are `drawPins`. */
function drawConstraintMarks(context: CanvasRenderingContext2D, construction: Construction, positions: PointPositions, width: number, height: number, view: CanvasView): void {
  const list = construction.constraints;
  if (!list?.length) return;
  context.save();
  context.font = '600 10.5px ui-monospace, SFMono-Regular, Consolas, monospace';
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  const badge = (at: Vec2, text: string, dx = 0, dy = -16) => {
    const p = screenPoint(at, width, height, view);
    const w = Math.max(16, context.measureText(text).width + 10);
    const x = p.x + dx, y = p.y + dy;
    context.beginPath();
    context.roundRect(x - w / 2, y - 8, w, 16, 8);
    context.fillStyle = `rgba(${behind('8,10,14')},.82)`;
    context.fill();
    context.strokeStyle = `rgba(${inkRgb()},.45)`;
    context.lineWidth = 1;
    context.stroke();
    context.fillStyle = `rgba(${inkRgb()},.9)`;
    context.fillText(text, x, y + .5);
  };
  const mid = (a: number, b: number): Vec2 | null => {
    const pa = positions.get(a), pb = positions.get(b);
    if (!pa || !pb) return null;
    return glued ? glued.middle(pa, pb) : { x: (pa.x + pb.x) / 2, y: (pa.y + pb.y) / 2 };
  };
  for (const constraint of list) {
    const d = constraint.data as Record<string, number>;
    switch (constraint.type) {
      case 'horizontal': { const m = mid(d.a, d.b); if (m) badge(m, 'H'); break; }
      case 'vertical': { const m = mid(d.a, d.b); if (m) badge(m, 'V', 16, 0); break; }
      case 'distance': { const m = mid(d.a, d.b); if (m) badge(m, `${Math.round(d.value * 1000) / 1000}`); break; }
      case 'on_ellipse': case 'on_hyperbola': case 'on_parabola': case 'on_conic5': { const q = positions.get(d.point); if (q) badge(q, '∈', 14, -14); break; }
      case 'parallel': case 'perpendicular': case 'equal_length': {
        const text = constraint.type === 'parallel' ? '∥' : constraint.type === 'perpendicular' ? '⊥' : '=';
        const first = mid(d.a, d.b), second = mid(d.c, d.d);
        if (first) badge(first, text);
        if (second) badge(second, text);
        break;
      }
    }
  }
  context.restore();
}
