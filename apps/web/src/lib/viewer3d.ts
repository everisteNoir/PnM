import { BESIDE_SANS, formulaSource, laidText, paint } from './formula';
import type { FormulaText } from './outlines';
import { arrowOnWhite, curvatureInk, isTone, MANIM_GOLD, MANIM_INK } from './palette';
import { behind, legible, legibleHex, onLight } from './ground';
import { NAME_MS, nameGlides, nameSpotNow, nextNames, type CurveName, type SpaceName } from './curveNames';
import { accent, AXIS_ALPHA, drawTexName, GRID_MS, nameWidth } from './renderer';
import { KeyRing } from './keyMoves';
import { EDGE as DISSOLVE } from './edgeFade';
import { Stack } from './layers';
import { CurveLayer } from './glLayer';
import { hiddenInTriangle, pieces, type Cover } from './hiddenLines';
import { glow, glowMoving, lowQuality, noteFrame, onLag } from './quality';
import { runsOf, type CopyGroup, type SpaceCopies } from './spaceCopies';
import { embedded, pixelRatio, scrollsPage } from './embed';
import { isManim, smooth as manimSmooth } from './theme';

/** An orbit viewer for the 3D objects of a document (Canvas 2D, no extra dependencies). */

export interface Vec3 { x: number; y: number; z: number; }
export type SpaceItem = {
  /** Live 3D object this was drawn from; imported static geometry has none. */
  id?: number;
  label?: string;
  hidden?: boolean;
  color?: string;
  /** What body this piece belongs to, for the Manim stage's plain grey solids: a ball, a solid with flat faces, an
   *  image of a solid (a ball if it has many facets), or nothing (a figure, or anything on the globe). A cone is
   *  seen through on both stages, with what is inside it. A `hull` is a solid of a curved space, its bent faces in
   *  many pieces that go the same way round seen from outside, and `turned` a cylinder, cone, frustum or solid of
   *  revolution, whose faces go round like that too and whose lines depend on where it is seen from (`roundEdges`). */
  body?: 'round' | 'flat' | 'image' | 'cone' | 'hull' | 'turned';
  opacity: number;
  /** 0 is always drawn; a finer layer (1, 2) only when the object is large on screen. */
  detail?: number;
  /** How large its strokes and points are beside the usual ones: a small copy in a kaleidoscope has fine ones. */
  size?: number;
  /** A crease of a sheet of paper, and its dashes when they are not the usual ones. */
  dashed?: boolean;
  dashes?: number[];
  /** How much is seen of what is only shown at times, such as a crease; all of it while it is chosen. */
  share?: number;
  /** A part of a sheet of paper: its front and its back, as `r,g,b`, the same in pictures on white, and how much of a stroke is seen through it. */
  paper?: [string, string];
  pale?: [string, string];
  shows?: number;
  kind:
    | { type: 'point'; data: { position: Vec3 } }
    | { type: 'label'; data: { position: Vec3 } }
    | { type: 'cone'; data: { tip: Vec3; direction: Vec3 } }
    | { type: 'polyline'; data: { runs: Vec3[][] } }
    | { type: 'polygon'; data: { ring: Vec3[] } }
    /** The many faces of one body: of each in turn, how many corners it has and their x, y, z. */
    | { type: 'faces'; data: { faces: Float64Array } };
};
/** Goes over the corners of the faces of a body; `face` is called with how many corners the next one has. */
export function eachCorner(faces: Float64Array, corner: (x: number, y: number, z: number) => void, face?: (corners: number) => void): void {
  for (let i = 0; i < faces.length;) {
    const n = faces[i++];
    face?.(n);
    for (const end = i + 3 * n; i < end; i += 3) corner(faces[i], faces[i + 1], faces[i + 2]);
  }
}
/** The faces of a body as items of their own, for whatever looks at each of them. */
const singly = new WeakMap<SpaceItem, SpaceItem[]>();
function facesOf(item: SpaceItem): SpaceItem[] {
  if (item.kind.type !== 'faces') return [item];
  let out = singly.get(item);
  if (!out) {
    const rings: Vec3[][] = [];
    eachCorner(item.kind.data.faces, (x, y, z) => rings[rings.length - 1].push({ x, y, z }), () => rings.push([]));
    singly.set(item, out = rings.map((ring) => ({ ...item, kind: { type: 'polygon', data: { ring } } })));
  }
  return out;
}
/** Faces on the screen: x, y, depth and how much there is of each corner, how many corners each face has, and for a
 *  shaded body how bright it is at each corner. */
interface Mesh { at: ArrayLike<number>; sizes: number[]; tones?: number[] }
export interface SpaceData { items: SpaceItem[]; /** What a kaleidoscope makes of them. */ copies?: SpaceCopies; }

/** How the plane is seen in its own view: where its origin is on the screen, and how large its unit. It lies on the ground,
 *  or stands `upright` and is looked at from the x-axis (1), as a rectangle that is rolled up, or from the y-axis (2), where it
 *  turns in its own plane before the eye leaves it. With `flat` the bodies rise out
 *  of it; without, the surface is bent by the engine. */
export interface TableView { x: number; y: number; unit: number; upright?: number; flat?: boolean; /** It grows to a ball out of the plane it is projected to. */ round?: boolean }
/** How far a plane has bent at a `time` of the way between its flat picture (1) and space (0): it lies still while the one picture takes over from the other. */
export const risen = (time: number): number => smooth(Math.max(0, RISES - time) / RISES);
/** How long the exchange of the pictures and the way of the eye take together, and at which times of it these change over: above
 * `EXCHANGE` the eye stands straight above the plane, and the bodies begin to rise at `RISES`. */
const TILT_MS = 1260;
export const EXCHANGE = .84;
const RISES = .78;
/** When the eye leaves a picture that first turns in its own plane, and how much longer that takes. */
const TURNED = .59, TURN_MS = 300;
/** How far the axes go, as a part of the room. */
const AXES = 1.1;
interface Camera { yaw: number; pitch: number; zoom: number; perspective: boolean; }
/** As in the engine: numbers from here on are of what only comes along with an object, and cannot be picked on a globe. */
export const FADING_SOLIDS = 2 ** 30;
/** What is under the pointer on the globe: screen position, the direction from its centre, the nearest point and curve of the figure, and the plane position of the spot. */
export interface GlobeHit { x: number; y: number; at?: number[] | null; point: number | null; curve: number | null; world: { x: number; y: number } | null }
interface Screen { x: number; y: number; depth: number; }
/** The part of a facet on the near half of a ball about the origin, so that a filled figure ends where the ball does. */
const nearPart = (pts: Screen[]): Screen[] => (pts.every((p) => p.depth <= 0) ? pts : pts.flatMap((p, i) => {
  const q = pts[(i + 1) % pts.length], own = p.depth <= 0 ? [p] : [];
  if (p.depth <= 0 === q.depth <= 0) return own;
  const t = p.depth / (p.depth - q.depth);
  return [...own, { ...p, x: p.x + (q.x - p.x) * t, y: p.y + (q.y - p.y) * t, depth: 0 }];
}));
interface Drawable { kind: 'point' | 'line' | 'polygon'; pts: Screen[]; /** A point of a curve of a finite plane. */ hollow?: boolean; /** How large its stroke or dot is beside the usual one. */ size?: number; /** Lines drawn in one stroke with this one, itself included, each with its own strength. */ strands?: { pts: Screen[]; dim: number; phase?: number }[]; depth: number; fade: number; open?: [boolean, boolean]; id?: number; color?: string; opacity: number; label?: string; textOnly?: boolean; dashed?: boolean; dashes?: number[]; bare?: boolean; own?: Drawable; dashPhase?: number; thin?: boolean; head?: boolean; dim?: number; ball?: { x: number; y: number; r: number }; unseen?: boolean; /** A piece of a cone, which is seen through. */ clear?: boolean; /** A face of a round solid. */ turned?: boolean; /** A line of the round solid of this number: its own faces do not hide it. */ self?: number; rings?: Screen[][]; skin?: boolean; shades?: number[]; fades?: number[]; /** The faces of a body that are laid down together. */ mesh?: Mesh; /** A part of a sheet of paper, which nothing is seen through. */ paper?: boolean; /** Its colour in pictures on white. */ pale?: string; shows?: number; /** That part is a fan of triangles about its first corner. */ fan?: boolean; }

const DASHES = [6, 5];
/** How much of a stroke is seen through a sheet of paper. */
export const PAPER_SHOWS = .16;
/** How solid the ball of hyperbolic space is on the Space stage. */
const BALL_GLASS = 0.21;
/** A skin less solid than this is glass: seen through, it hides only its own grid, and it is lit like glass. */
const GLASS = 0.7;

/** Newell's normal of a face in space: its direction is the side the corners go round counterclockwise. */
function newell(ring: Vec3[]): Vec3 {
  let x = 0, y = 0, z = 0;
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i], b = ring[(i + 1) % ring.length];
    x += (a.y - b.y) * (a.z + b.z); y += (a.z - b.z) * (a.x + b.x); z += (a.x - b.x) * (a.y + b.y);
  }
  return { x, y, z };
}

/** Whether a convex outline on the screen covers a place. */
function covers(pts: Screen[], x: number, y: number): boolean {
  let side = 0;
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i], b = pts[(i + 1) % pts.length], cross = (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
    if (cross && side && Math.sign(cross) !== side) return false;
    side ||= Math.sign(cross);
  }
  return true;
}

/** The outline of a cone on the screen besides its two rims: from the apex, which is midway between them, the lines that
 *  touch each rim. None where the eye looks into the cone. */
function outlineOfCone(rims: Vec3[][], place: (v: Vec3) => Screen | null): Screen[][] {
  const all = rims.flatMap((rim) => rim.slice(1)), n = all.length;
  const apex = place(all.reduce((sum, v) => ({ x: sum.x + v.x / n, y: sum.y + v.y / n, z: sum.z + v.z / n }), { x: 0, y: 0, z: 0 }));
  if (!apex) return [];
  return rims.flatMap((rim) => {
    const pts = rim.map(place);
    if (pts.some((p) => !p)) return [];
    const cross = (a: Screen, b: Screen) => (a.x - apex.x) * (b.y - apex.y) - (a.y - apex.y) * (b.x - apex.x);
    return [1, -1].flatMap((side) => {
      const last = (pts as Screen[]).reduce((best, p) => (side * cross(best, p) > 0 ? p : best));
      return (pts as Screen[]).every((p) => side * cross(last, p) <= 1e-6) ? [[apex, last]] : [];
    });
  });
}

/**
 * Draws the skin of a surface (the Manim stage's shaded hyperbolic surfaces) with WebGL into a canvas of its own, which
 * lies under the canvas of the view (see `Stack`): the GPU shades a thousand small faces smoothly between their corners and keeps only
 * the nearest at each pixel, which Canvas 2D can only do slowly with a gradient per triangle. Every corner comes already
 * on the screen, with its shade and alpha worked out by the viewer; this only fills triangles.
 */
class SkinLayer {
  readonly canvas = document.createElement('canvas');
  private gl: WebGLRenderingContext;
  private buffer: WebGLBuffer;
  private data = new Float32Array(0);

  private constructor(gl: WebGLRenderingContext, buffer: WebGLBuffer) { this.gl = gl; this.buffer = buffer; }

  /** A layer, or null where WebGL is not to be had (the skin is then drawn on the 2D canvas). */
  static make(): SkinLayer | null {
    const canvas = document.createElement('canvas');
    const gl = canvas.getContext('webgl', { antialias: true, depth: true, premultipliedAlpha: true, alpha: true, preserveDrawingBuffer: true });
    if (!gl) return null;
    const shader = (type: number, source: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, source);
      gl.compileShader(s);
      return s;
    };
    const program = gl.createProgram()!;
    // Each corner: position on the screen in clip space, depth, colour and alpha.
    gl.attachShader(program, shader(gl.VERTEX_SHADER, 'attribute vec3 p; attribute vec4 c; varying vec4 v; void main() { v = c; gl_Position = vec4(p, 1.0); }'));
    gl.attachShader(program, shader(gl.FRAGMENT_SHADER, 'precision mediump float; varying vec4 v; void main() { gl_FragColor = vec4(v.rgb * v.a, v.a); }'));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
    gl.useProgram(program);
    const buffer = gl.createBuffer();
    if (!buffer) return null;
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    const p = gl.getAttribLocation(program, 'p'), c = gl.getAttribLocation(program, 'c');
    gl.enableVertexAttribArray(p);
    gl.enableVertexAttribArray(c);
    gl.vertexAttribPointer(p, 3, gl.FLOAT, false, 28, 0);
    gl.vertexAttribPointer(c, 4, gl.FLOAT, false, 28, 12);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LESS);
    const layer = new SkinLayer(gl, buffer);
    (layer as { canvas: HTMLCanvasElement }).canvas = canvas;
    return layer;
  }

  /** Clears the canvas, of the size given. */
  private clear(width: number, height: number, scale: number): void {
    const gl = this.gl;
    const w = Math.round(width * scale), h = Math.round(height * scale);
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clearDepth(1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  /** Fills triangles, three `faces` each, between corners already in clip space: x, y, depth, red, green, blue, alpha.
   *  They are glass, each laid over the ones before it, and with `more` over what is there. */
  fill(corners: Float32Array, faces: Uint16Array, width: number, height: number, scale: number, more = false): void {
    if (!more) this.clear(width, height, scale);
    const gl = this.gl;
    gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STREAM_DRAW);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, faces, gl.STREAM_DRAW);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.drawElements(gl.TRIANGLES, faces.length, gl.UNSIGNED_SHORT, 0);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
  }

  /** Fills the faces (screen corners, a shade 0..1 at each, and the alpha of each face) on a canvas of the size given,
   *  `nearness` telling which corner is nearer the camera (larger is nearer). */
  render(faces: { pts: Screen[]; shades: number[]; alpha: number; fades?: number[] }[], width: number, height: number, scale: number, nearness: (p: Screen) => number): void {
    const gl = this.gl;
    this.clear(width, height, scale);
    let lo = Infinity, hi = -Infinity, count = 0;
    for (const f of faces) {
      count += 3 * Math.max(0, f.pts.length - 2);
      for (const p of f.pts) { const n = nearness(p); if (n < lo) lo = n; if (n > hi) hi = n; }
    }
    if (!count) return;
    if (this.data.length < count * 7) this.data = new Float32Array(count * 7 * 2);
    const out = this.data, span = hi - lo || 1;
    let k = 0;
    const put = (p: Screen, shade: number, alpha: number) => {
      out[k++] = p.x / width * 2 - 1;
      out[k++] = 1 - p.y / height * 2;
      out[k++] = .98 - 1.96 * (nearness(p) - lo) / span; // the nearest is the smallest
      out[k++] = out[k++] = out[k++] = bodyGrey(27 + 120 * shade) / 255; // from the edge of the globe's ball (#1b1b1b) past its highlight
      out[k++] = alpha;
    };
    for (const f of faces) {
      for (let i = 1; i + 1 < f.pts.length; i++) {
        const a = (j: number) => f.alpha * (f.fades ? f.fades[j] : 1);
        put(f.pts[0], f.shades[0], a(0));
        put(f.pts[i], f.shades[i], a(i));
        put(f.pts[i + 1], f.shades[i + 1], a(i + 1));
      }
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, out.subarray(0, k), gl.STREAM_DRAW);
    gl.drawArrays(gl.TRIANGLES, 0, count);
  }

  /** Dissolves what reaches the borders, as `fadeEdges` does on a 2D canvas: `width` and `height` are in CSS pixels. */
  fadeEdges(width: number, height: number): void {
    const gl = this.gl, corners: number[] = [];
    // Along each border, two bands between places as far from it as `from` and `to`, where `was` and `is` is left of what is there.
    for (const across of [true, false]) for (const side of [1, -1]) for (const [from, to, was, is] of [[0, .35, 0, .4], [.35, 1, .4, 1]]) {
      const d = Math.min(DISSOLVE, width / 8, height / 8) * 2 / (across ? width : height);
      for (const [far, along] of [[from, -1], [to, -1], [from, 1], [from, 1], [to, -1], [to, 1]]) {
        const at = side * (far * d - 1);
        corners.push(across ? at : along, across ? along : at, 0, 0, 0, 0, far === from ? was : is);
      }
    }
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(corners), gl.STREAM_DRAW);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ZERO, gl.SRC_ALPHA);
    gl.drawArrays(gl.TRIANGLES, 0, corners.length / 7);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
  }
}

/** What was drawn of the view, for a picture on paper; places are in pixels from its upper left corner (`Picture` of the engine). */
type Place = [number, number];
export interface Flat {
  width: number; height: number;
  faces: { rings: Place[][]; color: string; strength: number }[];
  lines: { points: Place[]; color: string; strength: number; dashed: boolean; dashes?: number[] }[];
  dots: { at: Place; color: string; label: string }[];
  /** Lines of words, centred on their place or beginning there; `of` is the text with formulas one belongs to, and its corner. */
  words: { of: [number, Place] | null; text: string; at: Place; from_left: boolean; size: number; color: string; strength: number }[];
}
type CornerWords = { id?: number; text: string; color?: string }[];
export type Laid = Map<number, { w: number; h: number; svg: (x: number, y: number, px: number, ink: string) => string }>;

/** Lets a tool take over pointer input; return true from `down` to keep the viewer from orbiting. */
export interface PointerHandler {
  down?(event: PointerEvent, x: number, y: number): boolean;
  move?(event: PointerEvent, x: number, y: number): void;
  up?(event: PointerEvent, x: number, y: number): void;
}

/** The grid on a surface that goes on forever. */
const NET_INK = legibleHex('#8aa0b8'), NET_ALPHA = .2;
/** The ink of points, lines, names and axes without a colour of their own. */
const WHITE = legible('255,255,255');
/** Manim: a grey of a shaded body, and of the rims and edges on it. On a light ground bodies are light, so that names are read on them. */
const bodyGrey = (v: number): number => (onLight ? Math.min(255, Math.round(145 + .75 * v)) : v);
const greyHex = (v: number): string => `#${bodyGrey(v).toString(16).padStart(2, '0').repeat(3)}`;
/** Manim: how bright a ball is, beside its brightest, where the light has spread the part `t` of the way from its highlight
 *  to its outline; and that part where the way out of the ball goes so far to the right and up on the screen. */
const HIGHLIGHT = { x: -.38, y: .42, size: .05, grey: 0x85 };
const ballTone = (t: number): number => bodyGrey(t < .55 ? 0x85 + (0x44 - 0x85) * t / .55 : 0x44 + (0x1b - 0x44) * (t - .55) / .45) / bodyGrey(HIGHLIGHT.grey);
function litPart(right: number, up: number): number {
  // The circles of equal light shrink evenly from the outline to the highlight; `t` is the one through this place.
  const { x, y, size } = HIGHLIGHT, ex = right - x, ey = up - y, grow = 1 - size;
  const a = x * x + y * y - grow * grow, b = 2 * (ex * x + ey * y - size * grow), c = ex * ex + ey * ey - size * size;
  return Math.max(0, Math.min(1, (-b - Math.sqrt(Math.max(0, b * b - 4 * a * c))) / (2 * a)));
}
const BODY = [0, 0, 0].fill(bodyGrey(HIGHLIGHT.grey)).join();
/** Manim: how solid each of the two walls of a plane of the closed space is, which is a sphere to the eye. */
const PLANE_WALL = .24;
const RIM = onLight ? '#5a5a5a' : '#c4c4c4', EDGE = onLight ? '#6c6c6c' : '#8c8c8c';
const BORN_MS = 750;
/** On-screen radius (px) from which each finer grid layer of a sphere fades in; it is fully in 30% further. */
const DETAIL_FROM = [0, 110, 240];
const DIE_MS = 480;
/** How long the grid on a model takes to draw itself in, as Manim's Create, or to fade out. */
const MESH_MS = 1000;
const smooth = (t: number) => t * t * (3 - 2 * t);
/** How strong a grid is at `d` (0 in its middle, 1 at its end) while it comes as a wave with a soft edge and a brighter crest, as in the plane. */
function swell(come: number, d: number): number {
  const EDGE = .3, CREST_END = 1.7, behind = (smooth(Math.max(0, Math.min(1, come))) * (1 + CREST_END * EDGE) - d) / EDGE;
  return smooth(Math.max(0, Math.min(1, behind))) + (behind > 0 && behind < CREST_END ? .55 * Math.sin(Math.PI * behind / CREST_END) ** 2 : 0);
}
/** How objects come and go: Manim's Create (one second) and FadeOut on its own rate in the Manim theme. */
const rate = (t: number) => (isManim() ? manimSmooth(t) : smooth(t));
const bornMs = () => (isManim() ? 1000 : BORN_MS);

export class Viewer3D {
  private ctx: CanvasRenderingContext2D;
  /** Where the eye is at first. */
  private home = { yaw: 0.9, pitch: 0.45 };
  private camera: Camera = { ...this.home, zoom: 1, perspective: true };
  private data: SpaceData = { items: [] };
  private extent = 5;
  /** That size as it is shown, on its way there. */
  private room = 5;
  private dragging: { x: number; y: number } | null = null;
  private frame = 0;
  private showHidden = false;
  /** Technical drawing: what is hidden behind a face is dashed, what shows is solid. */
  private technical = false;
  setTechnical(on: boolean): void { this.technical = on; this.kick(); }
  private spin = true;
  private last = 0;
  private selected: number | null = null;
  private marked: ReadonlySet<number> = new Set();
  private hover: number | null = null;
  private known = new Set<number>();
  private born = new Map<number, number>();
  /** Deleted objects that are still fading out. */
  private dying = new Map<number, { items: SpaceItem[]; t0: number }>();
  private gridP = 1;
  private axesP = 1;
  private readonly disposers: Array<() => void> = [];
  handler: PointerHandler | null = null;
  /** What draws over the finished picture; true while it moves. */
  over: ((ctx: CanvasRenderingContext2D, dt: number) => boolean) | null = null;
  private overAt = 0;
  /** On-screen cue for point dragging: the horizontal plane it slides in, or the vertical axis it moves along. */
  private guide: { kind: 'plane' | 'axis'; at: Vec3 } | null = null;

  constructor(private canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D is not available');
    this.ctx = ctx;
    this.disposers.push(onLag(() => this.kick()));
    const local = (e: PointerEvent | WheelEvent) => {
      const r = canvas.getBoundingClientRect();
      return { x: e.clientX - r.left, y: e.clientY - r.top };
    };
    let tool = false;
    // Fingers on the canvas: a second one turns the press into pinch-zoom plus orbit about their midpoint.
    const fingers = new Map<number, { x: number; y: number }>();
    let pinch: { dist: number; x: number; y: number } | null = null;
    const pair = () => {
      const [a, b] = [...fingers.values()];
      return { dist: Math.hypot(a.x - b.x, a.y - b.y) || 1, x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    };
    const down = (e: PointerEvent) => {
      const { x, y } = local(e);
      this.spin = false;
      canvas.setPointerCapture(e.pointerId);
      if (e.pointerType === 'touch') {
        fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
        if (fingers.size >= 2) {
          if (tool) this.handler?.up?.(e, x, y);
          tool = false;
          this.dragging = null;
          pinch = pair();
          return;
        }
      }
      tool = e.button === 0 && !!this.handler?.down?.(e, x, y);
      if (!tool) this.dragging = { x: e.clientX, y: e.clientY };
    };
    const move = (e: PointerEvent) => {
      const { x, y } = local(e);
      const held = fingers.get(e.pointerId);
      if (held && pinch && fingers.size >= 2) {
        held.x = e.clientX;
        held.y = e.clientY;
        const now = pair();
        this.zoomBy(now.dist / pinch.dist);
        this.camera.yaw -= (now.x - pinch.x) * 0.008;
        this.camera.pitch = Math.max(-1.5, Math.min(1.5, this.camera.pitch + (now.y - pinch.y) * 0.008));
        pinch = now;
        this.kick();
        return;
      }
      if (tool) { this.handler?.move?.(e, x, y); return; }
      if (!this.dragging) { this.handler?.move?.(e, x, y); return; }
      this.camera.yaw -= (e.clientX - this.dragging.x) * 0.008;
      this.camera.pitch = Math.max(-1.5, Math.min(1.5, this.camera.pitch + (e.clientY - this.dragging.y) * 0.008));
      this.dragging = { x: e.clientX, y: e.clientY };
      this.kick();
    };
    const up = (e: PointerEvent) => {
      const { x, y } = local(e);
      fingers.delete(e.pointerId);
      if (pinch) { if (fingers.size < 2) pinch = null; return; }
      if (tool) this.handler?.up?.(e, x, y);
      tool = false;
      this.dragging = null;
    };
    const wheel = (e: WheelEvent) => {
      if (scrollsPage(e)) return;
      e.preventDefault();
      this.zoomBy(Math.exp(-e.deltaY * 0.0012));
    };
    canvas.addEventListener('pointerdown', down);
    canvas.addEventListener('pointermove', move);
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('pointercancel', up);
    canvas.addEventListener('wheel', wheel, { passive: false });
    // Embedded, a finger going up or down scrolls the page, unless it holds a point or a second one is down.
    const touch = (e: TouchEvent) => { if (tool || fingers.size >= 2) e.preventDefault(); };
    if (embedded) canvas.addEventListener('touchstart', touch, { passive: false });
    this.disposers.push(
      () => canvas.removeEventListener('pointerdown', down),
      () => canvas.removeEventListener('pointermove', move),
      () => canvas.removeEventListener('pointerup', up),
      () => canvas.removeEventListener('pointercancel', up),
      () => canvas.removeEventListener('wheel', wheel),
      () => canvas.removeEventListener('touchstart', touch),
    );
  }

  /** Whether a cone is shown: a large thing that is looked into. */
  private cone = false;
  /** Whether a round solid is shown. */
  private turned = false;
  /** Asks the engine for the lines of the round solids seen from a place (`space_edges`). */
  roundEdges: (x: number, y: number, z: number) => ArrayLike<number> = () => [];
  /** Those lines as they were last asked for, and for which data and eye; the ones of a solid that goes are kept. */
  private edges: { of: string; lines: Map<number, { hidden: boolean; points: Vec3[] }[]> } = { of: '', lines: new Map() };
  private version = 0;
  private roundLines(): Map<number, { hidden: boolean; points: Vec3[] }[]> {
    const c = this.pc, of = `${this.version},${c.cy},${c.sy},${c.cp},${c.sp},${c.perspective ? c.distance : 0}`;
    if (!this.turned || of === this.edges.of) return this.edges.lines;
    // In an orthographic view the eye is as good as infinitely far.
    const far = c.perspective ? c.distance : 1e6 * this.room;
    const numbers = this.roundEdges(far * c.cp * c.sy, -far * c.cp * c.cy, far * c.sp);
    const lines: typeof this.edges.lines = new Map();
    for (let i = 0; i < numbers.length;) {
      const id = numbers[i], hidden = numbers[i + 1] === 1, points: Vec3[] = [], end = i + 3 + 3 * numbers[i + 2];
      for (i += 3; i < end; i += 3) points.push({ x: numbers[i], y: numbers[i + 1], z: numbers[i + 2] });
      const of = lines.get(id);
      if (of) of.push({ hidden, points }); else lines.set(id, [{ hidden, points }]);
    }
    for (const [id, old] of this.edges.lines) if (!lines.has(id) && this.dying.has(id)) lines.set(id, old);
    this.edges = { of, lines };
    return lines;
  }

  /** `animate` false (a freshly opened document) shows everything at once; otherwise new objects draw themselves in.
   *  `still` keeps the size of the scene, whatever is shown now. */
  /** Whether a sheet of paper is shown: its lines are parted where a layer hides them, so all of them can lie over its faces. */
  private onPaper = false;
  setData(data: SpaceData, animate = true, still = false): void {
    const before = this.data;
    this.data = data;
    this.dense = data.items.reduce((runs, { kind }) => runs + (kind.type === 'polyline' ? kind.data.runs.length : 0), 0) > 48;
    this.cone = data.items.some((item) => item.body === 'cone');
    this.turned = data.items.some((item) => item.body === 'turned');
    this.onPaper = data.items.some((item) => item.paper);
    this.version++;
    const now = performance.now();
    this.takeCopies(data, now);
    const live = new Set<number>();
    let far = 1;
    // What has mostly faded past the horizon runs on out of the view and is not fitted; nor is what dissolves far out.
    const veil = this.veil;
    if (veil) far = veil.from;
    const see = (p: Vec3) => { if (!veil && this.seen(p) >= 0.5) far = Math.max(far, Math.hypot(p.x, p.y, p.z)); };
    for (const item of data.items) {
      if (item.id !== undefined) {
        live.add(item.id);
        if (animate && !this.known.has(item.id)) this.born.set(item.id, now);
      }
      if (item.hidden) continue;
      // Lines and planes reach far beyond the points; fit to the points and finite shapes only.
      if (item.kind.type === 'point' || item.kind.type === 'label') see(item.kind.data.position);
      else if (item.kind.type === 'polygon') item.kind.data.ring.forEach(see);
      else if (item.kind.type === 'faces') eachCorner(item.kind.data.faces, (x, y, z) => see({ x, y, z }));
      else if (item.kind.type === 'cone') see(item.kind.data.tip);
      else if (item.id === undefined) item.kind.data.runs.forEach((run) => run.forEach(see));
    }
    if (animate) {
      for (const old of before.items) {
        if (old.id === undefined || live.has(old.id) || old.hidden) continue;
        const gone = this.dying.get(old.id);
        if (gone) { if (gone.t0 === now) gone.items.push(old); } // a solid is several pieces under one id
        else this.dying.set(old.id, { items: [old], t0: now });
      }
      for (const id of live) this.dying.delete(id);
    } else this.dying.clear();
    this.known = live;
    if (live.size) this.spin = false; // never orbit by itself while someone is building
    if (this.held !== null) this.extent = this.held;
    // On the way between the plane and space things are where they are for a moment only: a figure on the flat globe reaches far out.
    else if (still || this.table.time !== this.table.to) { /* as it was */ }
    else if (this.snug || (this.sheet && veil)) this.extent = Math.max(far, this.minExtent);
    else if (this.extent < far * 0.99 || this.extent > far * 2.5 || !animate) this.extent = Math.max(far, this.minExtent);
    // A scene of another size is reached step by step; one that is folded, held or opened has its size at once.
    if (!animate || this.held !== null || this.snug || (this.sheet && veil) || !this.shown) this.room = this.extent;
    this.kick();
  }

  /** The names beside lines: when each came or, if it is `gone`, began to go; and where they stand, y up. */
  private names = new Map<number, SpaceName & { t0: number; gone: boolean }>();
  private nameSpots = new Map<number, CurveName>();
  /** Asks the engine for the places of names beside lines seen on a screen of that size (`names_beside`). */
  placeNames: (width: number, height: number, lines: Float64Array) => ArrayLike<number> = () => [];

  setNames(names: SpaceName[]): void {
    const now = performance.now(), next: typeof this.names = new Map();
    for (const name of names) {
      const old = this.names.get(name.id), spot = this.nameSpots.get(name.id);
      if (old && spot && old.moved.join() !== name.moved.join()) spot.glide = true;
      next.set(name.id, { ...name, t0: old && !old.gone ? old.t0 : now, gone: false });
    }
    for (const [id, old] of this.names) if (!next.has(id) && (!old.gone || now - old.t0 < NAME_MS)) next.set(id, old.gone ? old : { ...old, gone: true, t0: now });
    this.names = next;
  }

  private readonly namePx = () => (isManim() ? 17 : 11);

  /** Finds where the names stand in the view as it is now. */
  private spotNames(): void {
    if (!this.names.size) { if (this.nameSpots.size) this.nameSpots = new Map(); return; }
    const { width, height } = this.size(), px = this.namePx(), lines: number[] = [];
    const shows = (v: Vec3) => { const p = this.project(v); return p && this.seen(v) * this.through(p) > .3 ? p : null; };
    for (const { id, name, moved, middle, inside } of this.names.values()) {
      const line = this.data.items.find((item) => item.id === id && item.kind.type === 'polyline' && (!item.hidden || this.showHidden));
      if (line?.kind.type !== 'polyline') continue;
      // The longest stretch of it that is seen.
      let run: Screen[] = [];
      for (const all of line.kind.data.runs) {
        const pieces = all.length === 2 ? [this.visibleSegment(all[0], all[1], 0)?.pts ?? []] : all.reduce<Screen[][]>((out, v) => { const p = shows(v); if (p) out[out.length - 1].push(p); else out.push([]); return out; }, [[]]);
        for (const piece of pieces) if (piece.length > Math.max(1, run.length)) run = piece;
      }
      if (!run.length) continue;
      const corner = inside === null ? undefined : this.data.items.find((item) => item.id === inside && item.kind.type === 'point');
      const within = corner?.kind.type === 'point' ? this.project(corner.kind.data.position) : null;
      lines.push(id, nameWidth(name, px) / 2, px / 2, ...moved, middle ? 1 : 0, within ? within.x : NaN, within ? height - within.y : NaN, run.length);
      for (const p of run) lines.push(p.x, height - p.y);
    }
    const spots = nextNames(this.nameSpots, lines.length ? this.placeNames(width, height, Float64Array.from(lines)) : [], 1);
    // The name of what was deleted goes where it was.
    for (const [id, name] of this.names) if (name.gone && !spots.has(id) && this.nameSpots.has(id)) spots.set(id, this.nameSpots.get(id)!);
    this.nameSpots = spots;
  }

  /** The names as they are seen now: the middle of each, and how strong it is. */
  private *namesNow(now: number): Generator<{ id: number; text: string; x: number; y: number; strength: number }> {
    const { height } = this.size();
    for (const [id, spot] of this.nameSpots) {
      const name = this.names.get(id);
      if (!name) continue;
      const t = smooth(Math.min(1, (now - name.t0) / NAME_MS)), at = nameSpotNow(spot);
      yield { id, text: name.name, x: at.x, y: height - at.y, strength: name.gone ? 1 - t : t };
    }
  }

  private drawNames(ctx: CanvasRenderingContext2D, now: number): boolean {
    this.spotNames();
    const manim = isManim(), px = this.namePx();
    ctx.fillStyle = manim ? `rgba(${MANIM_INK},.95)` : `rgba(${WHITE},.7)`;
    for (const { text, x, y, strength } of this.namesNow(now)) {
      ctx.globalAlpha = strength;
      const left = x - nameWidth(text, px) / 2, base = y + px * .35;
      if (manim) drawTexName(ctx, text, left, base, px);
      else ctx.fillText(text, left, base);
    }
    ctx.globalAlpha = 1;
    return [...this.names.values()].some((name) => now - name.t0 < NAME_MS) || [...this.nameSpots.values()].some((spot) => nameGlides(spot, now));
  }

  /** The line whose name is at a place of the screen. */
  nameAt(x: number, y: number): number | null {
    const px = this.namePx();
    for (const name of this.namesNow(performance.now())) if (Math.abs(x - name.x) <= nameWidth(name.text, px) / 2 + 3 && Math.abs(y - name.y) <= px / 2 + 3 && !this.names.get(name.id)!.gone) return name.id;
    return null;
  }

  /** Which way each number of a name's offset moves it, right and down, and that offset. */
  nameHold(id: number): { moved: [number, number]; along: { x: number; y: number }; away: { x: number; y: number } } | null {
    const name = this.names.get(id), spot = this.nameSpots.get(id);
    return name && spot ? { moved: name.moved, along: spot.along, away: spot.away } : null;
  }

  /** A name follows the pointer that has hold of it. */
  moveName(id: number, moved: [number, number]): void {
    const name = this.names.get(id);
    if (name) { name.moved = moved; this.kick(); }
  }

  /** The copies of a kaleidoscope: the groups of `copies` that are there, come (`t0` is when) or go. */
  private copies: { copies: SpaceCopies; groups: CopyGroup[]; t0: number; gone: boolean }[] = [];
  /** The colours of what they repeat. */
  private copyInk = new Map<number, string>();
  /** Copies of what was not there before come up, and those of what has gone fade away. */
  private takeCopies(data: SpaceData, now: number): void {
    const { copies } = data, had = new Map<number, number>(), here = new Set(copies?.groups.map((group) => group.id));
    const next: Viewer3D['copies'] = [];
    for (const set of this.copies) {
      if (now - set.t0 >= DIE_MS && set.gone) continue;
      if (set.gone) { next.push(set); continue; }
      for (const group of set.groups) had.set(group.id, set.t0);
      const gone = set.groups.filter((group) => !here.has(group.id));
      if (gone.length) next.push({ copies: set.copies, groups: gone, t0: now, gone: true });
    }
    const come = new Map<number, CopyGroup[]>();
    for (const group of copies?.groups ?? []) {
      const t0 = had.get(group.id) ?? now, since = now - t0 < DIE_MS ? t0 : 0, of = come.get(since);
      if (of) of.push(group); else come.set(since, [group]);
    }
    for (const [t0, groups] of come) next.push({ copies: copies!, groups, t0, gone: false });
    this.copies = next;
    if (next.length) for (const { id, color } of data.items) if (id !== undefined && color) this.copyInk.set(id, color);
    this.copyInk.set(0, NET_INK);
  }
  /** Lays the copies down on the layer; false where the graphics card cannot, and they are drawn like all the rest. */
  private drawCopies(layer: CurveLayer, now: number, width: (thin: boolean, lit: boolean) => number): boolean {
    const sets = this.copies.filter((set) => !set.gone || now - set.t0 < DIE_MS).map((set) => {
      const t = smooth(Math.min(1, (now - set.t0) / DIE_MS));
      if (t < 1) this.kick();
      return { ...set, strength: set.gone ? 1 - t : t };
    });
    const lit = (id: number) => id > 0 && (id === this.selected || id === this.hover || this.marked.has(id));
    const manim = isManim(), light = glow(), c = this.pc, fade = this.veil ?? this.horizon;
    return layer.drawSpace(sets, {
      turn: [c.sy, c.cy, c.sp, c.cp], view: [c.centre, c.middle, c.unit, c.perspective ? c.distance : 0],
      fade: fade ? [fade.from, fade.to, this.veil ? 1 : 2] : [0, 0, 0], front: this.sheet && this.front.columns ? this.front : null, sphere: this.globe, behind: .38,
    }, ({ id }) => ({
      rgb: manim && lit(id) ? MANIM_GOLD : hexToRgb(this.copyInk.get(id)) ?? (manim ? MANIM_INK : WHITE),
      core: width(id === 0, lit(id)), coreAlpha: 1, halo: lit(id) ? 9 : 6, haloAlpha: id === 0 || light <= .01 ? 0 : (lit(id) ? .3 : .12) * light,
    }), manim ? [5.5, 5.5, 0] : [3.1, 13, .45 * light]);
  }
  /** Whether the copies are drawn piece by piece with everything else: on paper, or without a graphics card that can. */
  private spelled = false;
  private spelledCopies(): SpaceItem[] {
    const { copies } = this.data;
    return (copies?.groups ?? []).map((group) => ({ color: this.copyInk.get(group.id), opacity: group.strength, size: Math.sqrt(group.size), kind: { type: 'polyline', data: { runs: runsOf(copies!, group) } } }));
  }

  /** Tells it several things at once, without assigning to the viewer itself. */
  set(what: Partial<Pick<Viewer3D, 'horizon' | 'held' | 'snug' | 'foot' | 'head' | 'aside' | 'minExtent' | 'globe' | 'surface' | 'nearOnly' | 'mesh' | 'tint' | 'pickFaces' | 'bent' | 'finite'>>): void { Object.assign(this, what); }

  /** On a surface that goes on forever, the heights between which it fades out; `null` when all of it is there. */
  horizon: { from: number; to: number } | null = null;
  /** On a surface that goes on forever every way, the distances from the centre between which it dissolves. */
  private veil: { from: number; to: number } | null = null;
  /** How strongly something at this place shows. */
  private seen(p: Vec3): number {
    const h = this.veil ?? this.horizon;
    if (!h) return 1;
    const far = this.veil ? Math.sqrt(p.x * p.x + p.y * p.y + p.z * p.z) : p.z;
    return far <= h.from ? 1 : far >= h.to ? 0 : smooth((h.to - far) / (h.to - h.from));
  }
  /** Words on a quadric stand at both of the opposite places that are one point: the ones nearer the eye show, and give
   *  way to the others as the view turns. */
  private nearer(p: Vec3): number {
    const c = this.pc, len = Math.sqrt(p.x * p.x + p.y * p.y + p.z * p.z);
    if (!this.veil || this.sheet || !this.surface || len === 0) return 1;
    const toward = -((-p.x * c.sy + p.y * c.cy) * c.cp - p.z * c.sp) / len;
    return smooth(Math.max(0, Math.min(1, .5 + toward / .24)));
  }
  /** The grid of such a surface, by how strongly it shows: for each level the lines as x, y, z triples, NaN between
   *  two. Kept from frame to frame, and each level is one stroke. */
  private net: { dim: number; points: Float32Array }[] = [];
  /** How near to the axis of the surface its grid comes and how far from it, and how far it has spread from there. */
  private netRing: [number, number] = [0, 1];
  private netP = 1;
  /** Lets the grid of a surface that is new to the eye come along it, from the middle or the waist outwards. */
  spreadNet(): void { this.netP = 0; this.kick(); }
  /** The grid as the engine gives it (x, y, z triples, NaN between two lines) and the reach of the surface; both empty
   *  where there is none. */
  setNet(grid: Float64Array, reach: Float64Array): void {
    this.veil = reach.length === 2 ? { from: reach[0], to: reach[1] } : null;
    const levels = new Map<number, number[]>();
    let run: Vec3[] = [];
    for (let i = 0; i + 2 < grid.length; i += 3) {
      if (!Number.isNaN(grid[i])) { run.push({ x: grid[i], y: grid[i + 1], z: grid[i + 2] }); continue; }
      for (const { points, dim } of this.stretches(run)) {
        let into = levels.get(dim);
        if (!into) levels.set(dim, into = []);
        for (const p of points) into.push(p.x, p.y, p.z);
        into.push(NaN, NaN, NaN);
      }
      run = [];
    }
    this.net = [...levels].map(([dim, points]) => ({ dim, points: Float32Array.from(points) }));
    let [near, far] = [Infinity, 0];
    for (const { points } of this.net) for (let i = 0; i < points.length; i += 3) if (!Number.isNaN(points[i])) { const r = Math.hypot(points[i], points[i + 1]); near = Math.min(near, r); far = Math.max(far, r); }
    this.netRing = [near, far];
  }
  /** A curved surface under its net: the corners of a grid in space, the normal and the curvature (-1 to 1) at each, and
   *  the triangles between them. */
  private sheet: { at: Float32Array; normal: Float32Array; tone: Float32Array; faces: Uint16Array } | null = null;
  private sheetData = new Float32Array(0);
  /** The surface as the engine gives it: how many places are in a row and in a turn, then x, y, z and the curvature of
   *  each, turn by turn; empty where there is none. */
  setSheet(mesh: Float64Array): void {
    if (mesh.length < 2) { this.sheet = null; return; }
    const columns = mesh[0], count = mesh[1], rows = count / columns, total = (mesh.length - 2) / 4;
    const at = new Float32Array(3 * total), normal = new Float32Array(3 * total), tone = new Float32Array(total);
    for (let i = 0; i < total; i++) {
      at.set(mesh.subarray(2 + 4 * i, 5 + 4 * i), 3 * i);
      tone[i] = mesh[5 + 4 * i];
    }
    const faces = new Uint16Array(total / count * (rows - 1) * (columns - 1) * 6);
    let n = 0;
    for (let first = 0; first < total; first += count) for (let row = 0; row < rows; row++) for (let column = 0; column < columns; column++) {
      const corner = (r: number, c: number) => first + Math.max(0, Math.min(rows - 1, r)) * columns + Math.max(0, Math.min(columns - 1, c));
      const [e, w, s, t] = [corner(row, column + 1), corner(row, column - 1), corner(row + 1, column), corner(row - 1, column)].map((k) => 3 * k);
      const u = [0, 1, 2].map((k) => at[e + k] - at[w + k]), v = [0, 1, 2].map((k) => at[s + k] - at[t + k]), k = corner(row, column);
      normal.set([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]], 3 * k);
      if (row + 1 < rows && column + 1 < columns) { faces.set([k, k + 1, k + columns + 1, k, k + columns + 1, k + columns], n); n += 6; }
    }
    this.sheet = { at, normal, tone, faces };
  }
  /** The triangles of that surface from the farthest to the nearest, as glass is laid over what is behind it. */
  private farToNear(corners: Float32Array, faces: Uint16Array, own: number): Uint16Array {
    // What fills a polygon lies on the surface, and is laid over the glass there: its corners come after the `own` ones.
    const INSIDE = .06;
    const BINS = 1024, count = faces.length / 3, bin = new Uint16Array(count), start = new Uint32Array(BINS + 1);
    for (let i = 0; i < count; i++) {
      // The nearest corners are at -1 and the farthest at 1.
      const depth = (corners[7 * faces[3 * i] + 2] + corners[7 * faces[3 * i + 1] + 2] + corners[7 * faces[3 * i + 2] + 2]) / 3 - (faces[3 * i] < own ? 0 : INSIDE);
      bin[i] = Math.max(0, Math.min(BINS - 1, Math.floor((1 - depth) / 2 * BINS)));
      start[bin[i] + 1]++;
    }
    for (let b = 0; b < BINS; b++) start[b + 1] += start[b];
    const out = new Uint16Array(faces.length);
    for (let i = 0; i < count; i++) out.set(faces.subarray(3 * i, 3 * i + 3), 3 * start[bin[i]]++);
    return out;
  }
  /** Whether that surface is coloured by its curvature, and how far the colours have come. */
  tint = true;
  private tintP = 1;
  /** How deep the surface is where it is nearest the eye, for each small square of the screen; empty without one. */
  private front = { columns: 0, rows: 0, depth: new Float32Array(0) };
  /** Finds that from the triangles of the surface: `faces` between corners of 7 numbers, on the screen in clip space, and
   *  the depth of each corner. What has mostly dissolved hides nothing. */
  private findFront(corners: Float32Array, depths: Float32Array, faces: Uint16Array, width: number, height: number): void {
    const SIDE = 5, columns = Math.ceil(width / SIDE), rows = Math.ceil(height / SIDE);
    if (this.front.columns !== columns || this.front.rows !== rows) this.front = { columns, rows, depth: new Float32Array(columns * rows) };
    const front = this.front.depth.fill(Infinity);
    const x = (k: number) => (corners[7 * k] + 1) / 2 * width / SIDE - .5, y = (k: number) => (1 - corners[7 * k + 1]) / 2 * height / SIDE - .5;
    for (let i = 0; i < faces.length; i += 3) {
      const a = faces[i], b = faces[i + 1], c = faces[i + 2];
      if (Number.isNaN(depths[a] + depths[b] + depths[c])) continue;
      const ax = x(a), ay = y(a), bx = x(b) - ax, by = y(b) - ay, cx = x(c) - ax, cy = y(c) - ay, whole = bx * cy - by * cx;
      if (!whole) continue;
      const x1 = Math.min(columns - 1, Math.floor(ax + Math.max(0, bx, cx))), y1 = Math.min(rows - 1, Math.floor(ay + Math.max(0, by, cy)));
      for (let row = Math.max(0, Math.ceil(ay + Math.min(0, by, cy))); row <= y1; row++) for (let column = Math.max(0, Math.ceil(ax + Math.min(0, bx, cx))); column <= x1; column++) {
        const px = column - ax, py = row - ay, u = (px * cy - py * cx) / whole, v = (bx * py - by * px) / whole;
        if (u < 0 || v < 0 || u + v > 1) continue;
        const depth = depths[a] + (depths[b] - depths[a]) * u + (depths[c] - depths[a]) * v, at = row * columns + column;
        if (depth < front[at]) front[at] = depth;
      }
    }
  }
  /** How strongly something shows that is behind the surface, or on its far side: glass dims what is seen through it. */
  private through(p: Screen): number {
    const { columns, rows, depth } = this.front;
    if (!this.sheet || !columns) return 1;
    const column = Math.floor(p.x / this.pc.width * columns), row = Math.floor(p.y / this.pc.height * rows);
    if (column < 0 || row < 0 || column >= columns || row >= rows) return 1;
    const behind = p.depth - depth[row * columns + column];
    return behind > .06 ? 1 - .62 * smooth(Math.min(1, (behind - .06) / .16)) : 1;
  }
  /** A line on the screen cut where it goes behind the surface, each piece with its strength. */
  private dimmed(pts: Screen[], dim = 1): { pts: Screen[]; dim: number }[] {
    if (!this.sheet) return [{ pts, dim }];
    const STEPS = 8, out: { pts: Screen[]; dim: number }[] = [];
    let level = 0;
    for (let i = 1; i < pts.length; i++) {
      const a = pts[i - 1], b = pts[i];
      const now = Math.round(this.through({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, depth: (a.depth + b.depth) / 2 }) * STEPS) / STEPS;
      if (now === level) out[out.length - 1].pts.push(b);
      else { level = now; out.push({ pts: [a, b], dim: dim * now }); }
    }
    return out;
  }
  /** Draws the surface as glass: clear where it faces the eye and pale where it turns away from it. The insides of
   *  polygons lie on it. */
  private drawSheet(width: number, height: number, dpr: number): void {
    const s = this.sheet;
    if (!s) return;
    if (this.skinLayer === undefined) this.skinLayer = SkinLayer.make();
    if (!this.skinLayer) return;
    const c = this.pc, own = s.tone.length, veil = this.veil, tint = smooth(this.tintP);
    // The triangles of the insides go on after the corners of the surface; there are as many as short numbers can name.
    const now = performance.now(), fills: { runs: Vec3[][]; rgb: number[]; alpha: number }[] = [];
    let total = own;
    for (const item of [...this.data.items, ...[...this.dying.values()].flatMap((d) => d.items)]) {
      if (item.label !== 'fill' || item.kind.type !== 'polyline' || item.hidden) continue;
      const runs = item.kind.data.runs;
      if (total + 3 * runs.length > 0xffff) break;
      total += 3 * runs.length;
      const born = this.born.get(item.id ?? -1), gone = this.dying.get(item.id ?? -1);
      const lit = item.id === this.selected || item.id === this.hover || this.marked.has(item.id ?? -1);
      const alpha = item.opacity * (lit ? 1.6 : 1) * (born === undefined ? 1 : rate(Math.min(1, (now - born) / bornMs()))) * (gone ? 1 - rate(Math.min(1, (now - gone.t0) / DIE_MS)) : 1);
      fills.push({ runs, alpha, rgb: (hexToRgb(item.color) ?? WHITE).split(',').map((v) => Number(v) / 255) });
    }
    if (this.sheetData.length !== 7 * total) this.sheetData = new Float32Array(7 * total);
    const depths = new Float32Array(total);
    const out = this.sheetData, plain = isManim() ? [150, 150, 150] : [150, 172, 210], cool = curvatureInk(-1), warm = curvatureInk(1);
    let lo = Infinity, hi = -Infinity;
    /** Puts a corner on the screen and says how much of the surface there is at that place. */
    const put = (i: number, x: number, y: number, z: number): number => {
      const k = 7 * i, y1 = -x * c.sy + y * c.cy, toward = c.distance + y1 * c.cp - z * c.sp;
      const unit = !c.perspective ? c.unit : c.unit * c.distance / Math.max(toward, c.distance * .01);
      // The middle of the picture is higher than that of the screen while a panel is open.
      out[k] = (x * c.cy + y * c.sy) * unit / width * 2 + 2 * c.centre / width - 1;
      out[k + 1] = (y1 * c.sp + z * c.cp) * unit / height * 2 + 1 - 2 * c.middle / height;
      const near = out[k + 2] = c.perspective ? unit : -toward;
      if (near < lo) lo = near;
      if (near > hi) hi = near;
      const far = veil ? Math.sqrt(x * x + y * y + z * z) : 0;
      const seen = !veil || far <= veil.from ? 1 : far >= veil.to ? 0 : smooth((veil.to - far) / (veil.to - veil.from));
      depths[i] = seen < .3 ? NaN : toward - c.distance;
      return seen;
    };
    for (let i = 0, k = 0; i < own; i++, k += 7) {
      const seen = put(i, s.at[3 * i], s.at[3 * i + 1], s.at[3 * i + 2]);
      const nx = s.normal[3 * i], ny = s.normal[3 * i + 1], nz = s.normal[3 * i + 2];
      const n1 = -nx * c.sy + ny * c.cy, right = nx * c.cy + ny * c.sy, up = n1 * c.sp + nz * c.cp, facing = -(n1 * c.cp - nz * c.sp);
      const len = Math.hypot(right, up, facing) || 1, edge = 1 - Math.abs(facing) / len;
      const light = .62 + .38 * Math.max(0, (-.45 * right + .65 * up + .61 * facing) * Math.sign(facing) / len);
      const tone = s.tone[i], hue = Math.abs(tone) ** .6 * tint, ink = tone < 0 ? cool : warm;
      for (let j = 0; j < 3; j++) out[k + 3 + j] = Math.min(1, (plain[j] + (ink[j] - plain[j]) * hue) / 255 * light);
      out[k + 6] = seen * Math.min(.85, .07 + .4 * edge * edge + .42 * hue);
    }
    let faces = s.faces;
    if (total > own) {
      faces = new Uint16Array(s.faces.length + total - own);
      faces.set(s.faces);
      let i = own;
      for (const { runs, rgb, alpha } of fills) for (const run of runs) for (const p of run) {
        const seen = put(i, p.x, p.y, p.z);
        out.set(rgb, 7 * i + 3);
        out[7 * i + 6] = alpha * seen;
        faces[s.faces.length + i - own] = i++;
      }
    }
    for (let k = 2; k < out.length; k += 7) out[k] = .98 - 1.96 * (out[k] - lo) / (hi - lo || 1);
    this.findFront(out, depths, s.faces, width, height);
    this.skinLayer.fill(out, this.farToNear(out, faces, own), width, height, dpr);
  }
  /** The lines of the grid on the screen, one list of points (x, y, NaN between two lines) for each strength. */
  private netOnScreen(come = 1): { dim: number; pts: ArrayLike<number> }[] {
    const c = this.pc;
    const shown = this.net.map(({ dim, points }) => {
      const pts = new Float32Array(points.length / 3 * 2);
      for (let i = 0, k = 0; i < points.length; i += 3, k += 2) {
        const x = points[i], y = points[i + 1], z = points[i + 2];
        const y1 = -x * c.sy + y * c.cy;
        const toward = c.distance + y1 * c.cp - z * c.sp;
        // Too near the eye is no place on the screen, like the gap between two lines.
        const unit = !c.perspective ? c.unit : toward < c.distance * 0.01 ? NaN : c.unit * c.distance / toward;
        pts[k] = c.centre + (x * c.cy + y * c.sy) * unit;
        pts[k + 1] = c.middle - (y1 * c.sp + z * c.cp) * unit;
      }
      return { dim, pts };
    });
    if (come >= 1) return shown;
    // On its way each piece of a line is as strong as the wave is there.
    const [near, far] = this.netRing, parts = new Map<number, number[]>(), manim = isManim();
    shown.forEach(({ dim, pts }, n) => {
      const { points } = this.net[n];
      let last = 0, into: number[] | null = null;
      for (let i = 3, k = 2; i < points.length; i += 3, k += 2) {
        if (Number.isNaN(points[i]) || Number.isNaN(points[i - 3])) { into = null; continue; }
        const d = (Math.hypot(points[i] + points[i - 3], points[i + 1] + points[i - 2]) / 2 - near) / (far - near || 1);
        const level = Math.round(dim * (manim ? smooth(Math.max(0, Math.min(1, (come - .7 * d) / .3))) : swell(come, d)) * 24);
        if (!level) { into = null; continue; }
        if (!into || level !== last) {
          into = parts.get(level) ?? [];
          parts.set(last = level, into);
          into.push(NaN, NaN, pts[k - 2], pts[k - 1]);
        }
        into.push(pts[k], pts[k + 1]);
      }
    });
    return [...parts].map(([level, pts]) => ({ dim: level / 24, pts }));
  }
  /** A line that runs past the horizon, cut into stretches of one strength each, finest where it fades. */
  private stretches(run: Vec3[], fraction = 1): { points: Vec3[]; dim: number }[] {
    if (run.length < 2) return [];
    // What is clear all along is one stretch.
    if (fraction >= 1 && run.every((p) => this.seen(p) === 1)) return [{ points: run, dim: 1 }];
    const STEPS = 12;
    const points: Vec3[] = [run[0]];
    const levels: number[] = [], veil = this.veil;
    for (let i = 1, from = 0, to = this.seen(run[0]); i < run.length; i++) {
      const a = run[i - 1], b = run[i];
      from = to;
      to = this.seen(b);
      // What is clear at both ends is clear between them, too.
      if (from === 1 && to === 1) { levels.push(1); points.push(b); continue; }
      // A straight piece can cross the middle and be equally faint at both ends, so past the clear ball its length counts.
      const n = veil && (from < 1 || to < 1)
        ? Math.ceil(Math.hypot(b.x - a.x, b.y - a.y, b.z - a.z) / (veil.to - veil.from) * STEPS)
        : Math.max(1, Math.ceil(Math.abs(from - to) * STEPS));
      for (let k = 1; k <= n; k++) {
        const at = { x: a.x + (b.x - a.x) * k / n, y: a.y + (b.y - a.y) * k / n, z: a.z + (b.z - a.z) * k / n };
        const from = points[points.length - 1];
        levels.push(Math.round(this.seen({ x: (from.x + at.x) / 2, y: (from.y + at.y) / 2, z: (from.z + at.z) / 2 }) * STEPS) / STEPS);
        points.push(at);
      }
    }
    const out: { points: Vec3[]; dim: number }[] = [];
    const upto = Math.ceil(levels.length * fraction);
    for (let start = 0, i = 1; i <= upto; i++) {
      if (i < upto && levels[i] === levels[start]) continue;
      if (levels[start] > 0) out.push({ points: points.slice(start, i + 1), dim: levels[start] });
      start = i;
    }
    return out;
  }
  /** The stretches of whole lines, kept while the line and the surface stay as they are. */
  private kept = new WeakMap<Vec3[], { points: Vec3[]; dim: number }[]>();
  /** Those stretches on the screen, each with its mean depth; the ones out of sight of an endless surface are left out. */
  private faded(run: Vec3[], place: (v: Vec3) => Screen | null, fraction: number): { pts: Screen[]; dim: number; depth: number }[] {
    let parts = fraction < 1 || !this.veil ? undefined : this.kept.get(run);
    if (!parts) {
      parts = this.stretches(run, fraction);
      if (fraction >= 1 && this.veil) this.kept.set(run, parts);
    }
    const out: { pts: Screen[]; dim: number; depth: number }[] = [];
    const { width, height } = this.pc, margin = 40;
    for (const { points, dim } of parts) {
      const pts: Screen[] = [];
      let depth = 0, left = true, right = true, above = true, below = true;
      for (const v of points) {
        const p = place(v);
        if (!p) break;
        pts.push(p);
        depth += p.depth;
        if (p.x > -margin) left = false;
        if (p.x < width + margin) right = false;
        if (p.y > -margin) above = false;
        if (p.y < height + margin) below = false;
      }
      if (pts.length < points.length || (this.veil && (left || right || above || below))) continue;
      out.push({ pts, dim, depth: depth / pts.length });
    }
    return out;
  }

  /** The scene size to fit whatever is shown, while one surface turns into another; `null` fits the scene. */
  held: number | null = null;
  /** Keeps the size of the scene while something on a sheet is dragged, or the place under the pointer would run away from it. */
  keepSize(on: boolean): void { this.held = on ? this.extent : null; }
  /** Whether the view always fits what is shown, as while a solid is folded. */
  snug = false;
  /** How much of the canvas a panel covers at the bottom, and the tools at the top while it does: the scene is shown in the middle of the rest. */
  foot = 0;
  head = 0;
  /** The same at the right, where the panel stands in a low window. */
  aside = 0;
  /** The parts of them that the scene has made room for so far. */
  private taken = 0;
  private above = 0;
  private moved = 0;
  /** The scene size fitted now. */
  get fitted(): number { return this.extent; }
  /** The smallest scene size the view fits (the globe is a unit sphere and fills the window more than a room of solids). */
  minExtent = 3;
  /** On a globe only the near side can be hovered, as in `pickGlobe`. */
  globe = false;
  /** Whether a hyperbolic plane is shown on a surface (not the globe of a spherical document). */
  surface = false;
  /** Whether it is a finite plane: there the points a curve is made of are open rings, and those of the figure are filled. */
  finite = false;
  /** Whether what is shown is hyperbolic space, where planes and faces are bent and come in small flat pieces. */
  bent = false;
  /** Manim: whether the grid on a model (the globe, a hyperbolic surface) is drawn; the model alone is plain.
   *  Turned on, its lines draw themselves along the surface (Create); turned off, they fade out. */
  get mesh(): boolean { return this.meshOn; }
  set mesh(on: boolean) { if (on !== this.meshOn) { this.meshOn = on; this.meshT0 = performance.now(); } }
  private meshOn = false;
  private meshT0 = -Infinity;
  /** How far the grid has come since it was last turned on or off, eased; 1 once it has settled. */
  private meshStep(now: number): number { return rate(Math.min(1, Math.max(0, (now - this.meshT0) / MESH_MS))); }
  /** Whether the far side of what is shown on the globe can be picked: a surface that is not closed shows its inside. */
  nearOnly = true;
  setShowHidden(on: boolean): void { this.showHidden = on; this.kick(); }
  private ground = true;
  private axes = true;
  /** Called whenever the zoom changes, so the shared zoom pill can show it. */
  onview: (zoom: number) => void = () => {};
  setGround(on: boolean): void { this.ground = on; this.kick(); }
  setAxes(on: boolean): void { this.axes = on; this.kick(); }
  /** Puts the grid and axes at once where they are headed, so a view opened with them off does not show them fading out. */
  snapGuides(): void { this.gridP = this.ground ? 1 : 0; this.axesP = this.axes ? 1 : 0; }
  setPerspective(on: boolean): void { this.camera.perspective = on; this.kick(); }
  get zoom(): number { return this.camera.zoom; }
  /** The orientation the presentation timeline drives. */
  getOrbit(): { yaw: number; pitch: number; zoom: number } { const { yaw, pitch, zoom } = this.camera; return { yaw, pitch, zoom }; }
  setOrbit(yaw: number, pitch: number, zoom: number): void {
    this.camera.yaw = yaw;
    this.camera.pitch = Math.max(-1.5, Math.min(1.5, pitch));
    this.camera.zoom = Math.max(0.2, Math.min(8, zoom));
    this.spin = false;
    this.onview(this.camera.zoom);
    this.kick();
  }
  zoomBy(factor: number): void {
    this.camera.zoom = Math.max(0.2, Math.min(8, this.camera.zoom * factor));
    this.onview(this.camera.zoom);
    this.kick();
  }
  setSelected(id: number | null): void { if (id !== this.selected) { this.selected = id; this.kick(); } }
  setMarked(ids: readonly number[]): void { if (ids.length || this.marked.size) { this.marked = new Set(ids); this.kick(); } }
  setHover(id: number | null): void { if (id !== this.hover) { this.hover = id; this.kick(); } }
  /** Hover picking at most once per frame, however fast the pointer moves. */
  private hoverAt: { x: number; y: number } | null = null;
  private hoverTimer = 0;
  hoverLater(x: number, y: number): void {
    this.hoverAt = { x, y };
    if (this.hoverTimer) return;
    this.hoverTimer = requestAnimationFrame(() => {
      this.hoverTimer = 0;
      if (this.hoverAt) this.setHover(this.globe ? this.hoverGlobe(this.hoverAt.x, this.hoverAt.y) : this.pick(this.hoverAt.x, this.hoverAt.y));
    });
  }
  setGuide(guide: { kind: 'plane' | 'axis'; at: Vec3 } | null): void { this.guide = guide; this.kick(); }
  setSpin(on: boolean): void { this.spin = on; this.kick(); }
  togglePerspective(): boolean { this.camera.perspective = !this.camera.perspective; this.kick(); return this.camera.perspective; }
  /** Where the eye is at first for what is shown now; it goes there when that is another place than before. */
  rest(yaw: number, pitch: number): void {
    if (this.home.yaw === yaw && this.home.pitch === pitch) return;
    this.home = { yaw, pitch };
    this.setOrbit(yaw, pitch, this.camera.zoom);
  }
  reset(): void { this.camera = { ...this.home, zoom: 1, perspective: this.camera.perspective }; this.spin = false; this.onview(1); this.kick(); }

  /** World units per screen pixel on the ground plane near the origin (for drag speeds). */
  get unitsPerPixel(): number {
    const { width, height } = this.size();
    return this.room / (Math.min(width, height) * 0.42 * this.camera.zoom);
  }
  get pitch(): number { return this.camera.pitch; }

  /** The viewing ray through a screen position: a point it starts from and its direction, in world terms. */
  ray(px: number, py: number): { eye: Vec3; look: Vec3 } {
    this.prepare();
    const c = this.pc;
    const sx = (px - c.centre) / c.unit, sy = (c.middle - py) / c.unit;
    // View space is (across, depth, up); this is the inverse of `project`.
    const turn = (x: number, depth: number, up: number): Vec3 => {
      const y1 = depth * c.cp + up * c.sp;
      return { x: x * c.cy - y1 * c.sy, y: x * c.sy + y1 * c.cy, z: up * c.cp - depth * c.sp };
    };
    return c.perspective
      ? { eye: turn(0, -c.distance, 0), look: turn(sx, c.distance, sy) }
      : { eye: turn(sx, -c.distance, sy), look: turn(0, 1, 0) };
  }

  /** Where a place in the plane through the axis that faces the eye is on the screen: `r` to the right of the axis and `z` up. */
  across(r: number, z: number): { x: number; y: number } | null { this.prepare(); return this.project({ x: r * this.pc.cy, y: r * this.pc.sy, z }); }
  /** Where a place is on the screen; null behind the eye. */
  spot(p: Vec3): { x: number; y: number } | null { this.prepare(); return this.project(p); }

  /** The place `dx`, `dy` pixels from `p` on the screen and as far from the eye, in the plane through `p` that faces it. */
  beside(p: Vec3, dx: number, dy: number): Vec3 | null {
    this.prepare();
    const c = this.pc, at = this.project(p);
    if (!at) return null;
    const unit = c.perspective ? c.unit * c.distance / (c.distance + at.depth) : c.unit;
    const across = dx / unit, up = -dy / unit;
    return { x: p.x + across * c.cy - up * c.sp * c.sy, y: p.y + across * c.sy + up * c.sp * c.cy, z: p.z + up * c.cp };
  }

  /** The ring round the point the keyboard is at. */
  private readonly ring = new KeyRing();
  private ringed: Screen | null = null;
  setRing(id: number | null): void { this.ring.set(id); this.kick(); }

  /** Where the point `id` was drawn last while it had the ring. */
  get ringPlace(): { x: number; y: number } | null { return this.ringed; }

  /** A point on the far side of the globe is turned to the front. */
  private turn: { yaw: number; pitch: number; byYaw: number; byPitch: number; t0: number } | null = null;
  bringRound(id: number): void {
    const item = this.data.items.find((i) => i.id === id && i.kind.type === 'point');
    if (!this.globe || !this.nearOnly || !item) return;
    const { x, y, z } = (item.kind as { data: { position: Vec3 } }).data.position, { yaw, pitch } = this.camera;
    this.prepare();
    if ((this.project({ x, y, z })?.depth ?? 1) <= 0.05) return;
    const to = Math.atan2(x, -y) - yaw, half = Math.PI;
    this.turn = { yaw, pitch, byYaw: to - 2 * half * Math.round(to / (2 * half)), byPitch: Math.atan2(z, Math.hypot(x, y)) * .8 - pitch, t0: performance.now() };
    this.kick();
  }

  /** The point of the horizontal plane `z = z0` under the screen position, or null when the view cannot see it. */
  unproject(px: number, py: number, z0: number): Vec3 | null {
    this.prepare();
    let x = 0, y = 0;
    const f = (a: number, b: number) => this.project({ x: a, y: b, z: z0 });
    for (let i = 0; i < 12; i++) {
      const c = f(x, y), cx = f(x + 1e-3, y), cy = f(x, y + 1e-3);
      if (!c || !cx || !cy) return null;
      const j11 = (cx.x - c.x) / 1e-3, j21 = (cx.y - c.y) / 1e-3, j12 = (cy.x - c.x) / 1e-3, j22 = (cy.y - c.y) / 1e-3;
      const det = j11 * j22 - j12 * j21;
      if (Math.abs(det) < 1e-9) return null;
      const ex = px - c.x, ey = py - c.y;
      x += (ex * j22 - ey * j12) / det;
      y += (ey * j11 - ex * j21) / det;
      if (Math.abs(ex) + Math.abs(ey) < 1e-4) break;
    }
    return Number.isFinite(x) && Number.isFinite(y) && Math.hypot(x, y) < this.room * 60 ? { x, y, z: z0 } : null;
  }

  /** The height z at which the point above `(x, y)` appears under the screen position (vertical drag). */
  solveZ(px: number, py: number, x: number, y: number, z0: number): number | null {
    this.prepare();
    let z = z0;
    for (let i = 0; i < 10; i++) {
      const c = this.project({ x, y, z }), d = this.project({ x, y, z: z + 1e-3 });
      if (!c || !d) return null;
      const slope = (d.y - c.y) / 1e-3;
      if (Math.abs(slope) < 1e-6) return null;
      const step = (py - c.y) / slope;
      z += step;
      if (Math.abs(step) < 1e-6) break;
    }
    return Number.isFinite(z) && Math.abs(z) < this.room * 60 ? z : null;
  }

  /** The live object nearest the screen position: points win over curves and faces. */
  /** Whether a cone is also taken by its surface, not only by the lines on it: for a tool that is asking for one. */
  pickFaces = false;

  pick(px: number, py: number, tolerance = 10): number | null {
    let best: { id: number; d: number; rank: number } | null = null;
    this.forEachDrawable((d) => {
      if (d.id === undefined || d.fade < 1 || (d.dim ?? 1) < 0.2) return;
      let dist = Infinity;
      if (d.clear) { if (this.pickFaces && covers(d.pts, px, py)) dist = 0; }
      else if (d.turned) { if (covers(d.pts, px, py)) dist = 0; }
      else if (d.kind === 'point') dist = Math.hypot(px - d.pts[0].x, py - d.pts[0].y);
      else {
        const pts = d.kind === 'polygon' ? [...d.pts, d.pts[0]] : d.pts;
        for (let i = 1; i < pts.length; i++) dist = Math.min(dist, segDistance(px, py, pts[i - 1], pts[i]));
      }
      if (dist > tolerance) return;
      // Beside a cone, the curves and lines on it come before the faint lines that only show its shape or a sphere's.
      const rank = d.kind === 'point' ? 0 : d.clear ? 3 : d.kind === 'line' && !(d.thin && this.cone) ? 1 : 2;
      // Of two round solids at one place the nearer one, which comes later.
      if (!best || rank < best.rank || (rank === best.rank && (dist < best.d || (d.turned && dist === best.d)))) best = { id: d.id, d: dist, rank };
    });
    return (best as { id: number } | null)?.id ?? null;
  }

  /**
   * The point of the unit sphere under the screen position (the near side), as a direction from its
   * centre; null when the position is off the globe.
   */
  globeAt(px: number, py: number): Vec3 | null {
    this.prepare();
    const c = this.pc;
    const sx = (px - c.centre) / c.unit, sy = (c.middle - py) / c.unit;
    // View space is (across, depth, up); the eye looks along +depth.
    const o = c.perspective ? { x: 0, y: -c.distance, z: 0 } : { x: sx, y: -c.distance, z: sy };
    const d = c.perspective ? { x: sx, y: c.distance, z: sy } : { x: 0, y: 1, z: 0 };
    const a = d.x * d.x + d.y * d.y + d.z * d.z;
    const b = o.x * d.x + o.y * d.y + o.z * d.z;
    const disc = b * b - a * (o.x * o.x + o.y * o.y + o.z * o.z - 1);
    if (disc < 0) return null;
    const t = (-b - Math.sqrt(disc)) / a;
    const vx = o.x + t * d.x, vy = o.y + t * d.y, vz = o.z + t * d.z;
    const y1 = vy * c.cp + vz * c.sp;
    return { x: vx * c.cy - y1 * c.sy, y: vx * c.sy + y1 * c.cy, z: vz * c.cp - vy * c.sp };
  }

  /** The ray under the screen position, in the scene's coordinates: `[ox, oy, oz, dx, dy, dz]`. */
  rayAt(px: number, py: number): Float64Array {
    this.prepare();
    const c = this.pc;
    const sx = (px - c.centre) / c.unit, sy = (c.middle - py) / c.unit;
    const o = c.perspective ? { x: 0, y: -c.distance, z: 0 } : { x: sx, y: -c.distance, z: sy };
    const d = c.perspective ? { x: sx, y: c.distance, z: sy } : { x: 0, y: 1, z: 0 };
    const world = (v: Vec3) => { const y1 = v.y * c.cp + v.z * c.sp; return [v.x * c.cy - y1 * c.sy, v.x * c.sy + y1 * c.cy, v.z * c.cp - v.y * c.sp]; };
    return Float64Array.from([...world(o), ...world(d)]);
  }

  private hoverGlobe(px: number, py: number): number | null {
    const hit = this.pickGlobe(px, py);
    return hit.point ?? hit.curve;
  }

  /** On the globe: the nearest point and the nearest curve of the document under the screen position, near side only. */
  pickGlobe(px: number, py: number, pointTolerance = 11, curveTolerance = 8): { point: number | null; curve: number | null } {
    let point: { id: number; d: number } | null = null;
    let curve: { id: number; d: number } | null = null;
    const near = this.nearOnly ? 0.05 : Infinity;
    this.forEachDrawable((d) => {
      // The filled pieces of a polygon are not what is picked: its outline, a line with the same id, is.
      if (d.id === undefined || d.id < 0 || d.id >= FADING_SOLIDS || d.fade < 1 || (d.dim ?? 1) < 0.2 || d.kind === 'polygon') return;
      if (d.kind === 'point') {
        if (d.pts[0].depth > near) return;
        const dist = Math.hypot(px - d.pts[0].x, py - d.pts[0].y);
        // Of two at one place the later one, which lies on top: a point comes after the dots of the lines through it.
        if (dist <= pointTolerance && (!point || dist <= point.d)) point = { id: d.id, d: dist };
        return;
      }
      let dist = Infinity;
      for (let i = 1; i < d.pts.length; i++) if (d.pts[i - 1].depth <= near && d.pts[i].depth <= near) dist = Math.min(dist, segDistance(px, py, d.pts[i - 1], d.pts[i]));
      if (dist <= curveTolerance && (!curve || dist < curve.d)) curve = { id: d.id, d: dist };
    });
    return { point: (point as { id: number } | null)?.id ?? null, curve: (curve as { id: number } | null)?.id ?? null };
  }

  /** The texts on a surface that have formulas. */
  formulas(): FormulaText[] {
    return this.data.items.flatMap(({ id, kind, label }) => {
      const source = kind.type === 'label' && id != null && label?.includes('$') ? formulaSource(id) : undefined;
      return source === undefined ? [] : [{ id: id!, shown: label!, source }];
    });
  }

  /** The current view flat, for a picture on paper: dark ink, no glow. The `words` stand in its corner; those of a text with
   *  formulas, which `typeset` may have laid out, know where its lower left corner is. */
  flat(words: CornerWords = [], typeset: Laid = new Map()): Flat {
    const { width, height } = this.size();
    const out: Flat = { width, height, faces: [], lines: [], dots: [], words: [] };
    const at = (p: Screen): Place => [+p.x.toFixed(1), +p.y.toFixed(1)];
    this.spelled = true;
    this.forEachDrawable((d) => {
      if (d.ball) return; // the Manim stage's shaded ball: the paper keeps the sphere's own facets
      const color = ink(d.color), strength = d.dim ?? 1;
      if (d.kind === 'polygon') {
        out.faces.push({ rings: (d.rings ?? [d.pts]).map((ring) => ring.map(at)), color: d.pale ?? color, strength: d.head || d.pale ? 1 : Math.min(.3, d.opacity * .5) });
        if (!d.clear && !d.turned && !d.bare) out.lines.push({ points: [...d.pts, d.pts[0]].map(at), color, strength: d.head ? 1 : .5, dashed: false });
      } else if (d.kind === 'line') out.lines.push({ points: d.pts.map(at), color, strength: Math.max(.05, d.opacity) * strength, dashed: !!d.dashed, dashes: d.dashes });
      else if (d.textOnly) {
        const p = d.pts[0], lines = (d.label ?? '').split('\n'), t = typeset.get(d.id!), h = t?.h ?? 1.25 * lines.length;
        const of: [number, Place] | null = d.label?.includes('$') ? [d.id!, at({ ...p, x: p.x - 12 * (t?.w ?? 0) / 2, y: p.y + 6 * h })] : null;
        lines.forEach((text, row) => out.words.push({ of, text, at: at({ ...p, y: p.y + (row - (lines.length - 1) / 2) * 15 }), from_left: false, size: 12, color, strength }));
      } else out.dots.push({ at: at(d.pts[0]), color, label: d.label ?? '' });
    }, false, this.hiddenDashed);
    this.spelled = false;
    this.spotNames();
    for (const { text, x, y, strength } of this.namesNow(performance.now())) if (strength > .5) out.words.push({ of: null, text, at: [+x.toFixed(1), +y.toFixed(1)], from_left: false, size: 12, color: '#111111', strength: 1 });
    let top = 23;
    for (const { id, text, color } of words) {
      const lines = text.split('\n'), t = id === undefined ? undefined : typeset.get(id), h = t ? 14 * t.h + 4 : 18 * lines.length;
      const of: [number, Place] | null = id !== undefined && text.includes('$') ? [id, [16, top + h - 13]] : null;
      lines.forEach((line, row) => out.words.push({ of, text: line, at: [16, top + 18 * row], from_left: true, size: 14, color: ink(color), strength: 1 }));
      top += h;
    }
    return out;
  }

  /** That picture as SVG, on white. */
  toSvg(words: CornerWords = [], typeset: Laid = new Map()): string {
    const { width, height, faces, lines, dots, words: written } = this.flat(words, typeset);
    const body: string[] = [];
    const pts = (a: Place[]) => a.map((p) => p.join()).join(' '), plain = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;');
    for (const level of this.netOnScreen()) {
      let d = '';
      for (let i = 0; i < level.pts.length; i += 2) d += Number.isNaN(level.pts[i]) ? 'M' : `${level.pts[i].toFixed(1)} ${level.pts[i + 1].toFixed(1)} `;
      body.push(`<path d="${`M${d}`.replace(/M+/g, 'M').replace(/M$/, '')}" fill="none" stroke="${ink(NET_INK)}" stroke-width="1.4" stroke-opacity="${NET_ALPHA * level.dim}"/>`);
    }
    for (const { rings, color, strength } of faces) body.push(`<path d="${rings.map((ring) => `M${pts(ring)}Z`).join('')}" fill="${color}" fill-opacity="${strength}"/>`);
    for (const { points, color, strength, dashed, dashes } of lines) body.push(`<polyline points="${pts(points)}" fill="none" stroke="${color}" stroke-width="1.4" stroke-opacity="${strength}"${dashed ? ` stroke-dasharray="${(dashes ?? DASHES).join(' ')}"${dashes ? ' stroke-linecap="round"' : ''}` : ''}/>`);
    for (const { at: [x, y], color, label } of dots) body.push(`<circle cx="${x}" cy="${y}" r="3.5" fill="${color}"/>${label ? `<text x="${x + 7}" y="${y - 7}" font-size="12" font-family="sans-serif">${plain(label)}</text>` : ''}`);
    const laid = new Set<number>();
    for (const { of, text, at: [x, y], from_left, size, color, strength } of written) {
      const t = of ? typeset.get(of[0]) : undefined;
      if (!t) { body.push(`<text x="${x}" y="${(y + size * .35).toFixed(1)}" font-size="${size}"${from_left ? '' : ' text-anchor="middle"'} font-family="sans-serif" fill="${color}" fill-opacity="${strength.toFixed(2)}">${plain(text)}</text>`); continue; }
      if (laid.has(of![0])) continue;
      laid.add(of![0]);
      body.push(`<g fill-opacity="${strength.toFixed(2)}">${t.svg(...of![1], size, color)}</g>`);
    }
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}"><rect width="${width}" height="${height}" fill="#fff"/>${body.join('')}</svg>`;
  }

  /** The same flat picture as a PNG (twice the canvas size). */
  toPng(...words: Parameters<Viewer3D['toSvg']>): Promise<Blob> {
    const svg = this.toSvg(...words);
    const { width, height } = this.size();
    return new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => {
        const c = document.createElement('canvas');
        c.width = width * 2; c.height = height * 2;
        const g = c.getContext('2d');
        if (!g) { reject(new Error('Canvas 2D is not available')); return; }
        g.drawImage(image, 0, 0, c.width, c.height);
        c.toBlob((b) => (b ? resolve(b) : reject(new Error('PNG export failed'))), 'image/png');
      };
      image.onerror = () => reject(new Error('PNG export failed'));
      image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    });
  }

  dispose(): void { cancelAnimationFrame(this.frame); this.disposers.forEach((d) => d()); }

  /** Draws one frame immediately (benchmarks; the app draws through `kick`). */
  renderNow(now = performance.now()): void { cancelAnimationFrame(this.frame); this.frame = 0; this.draw(now); }

  /** A hidden view draws nothing: the 3D canvas sits behind the 2D one, and its idle orbit would otherwise redraw it every frame. */
  private shown = true;
  setVisible(on: boolean): void {
    this.shown = on;
    if (on) this.kick();
  }

  kick(): void { if (this.shown && !this.frame) this.frame = requestAnimationFrame((t) => this.draw(t)); }

  private size(): { width: number; height: number } {
    return { width: this.canvas.clientWidth || 800, height: this.canvas.clientHeight || 600 };
  }

  /** How far the eye is from the middle, for a run on the screen. */
  private get away(): number { return this.pc.perspective ? this.pc.distance : Infinity; }
  /** The picture of the plane in its own view, how much of it there is in this one, and where to that is on its way. */
  private table: { at: TableView; share: number; /** The time of that way: first the pictures are exchanged, seen from straight above, and then the eye goes. */ time: number; to: 0 | 1 } = { at: { x: 0, y: 0, unit: 1 }, share: 0, time: 0, to: 0 };
  /** Told in each frame of that way how far it is, both ways of counting. */
  onpass: ((time: number, share: number) => void) | null = null;
  /** The view rises out of the picture of the plane (`to` 0), or goes back into it. It may turn round halfway. */
  pass(at: TableView, to: 0 | 1): void {
    if (this.table.time === this.table.to) {
      this.last = 0;
      this.table.time = this.table.share = 1 - to;
    }
    if (!to) this.born.clear(); // what is on the plane has been drawn there already
    this.table = { ...this.table, at, to };
    this.prepare();
    this.kick();
  }
  /** Ends that way at once. */
  arrive(): void {
    if (this.table.time === this.table.to) return;
    this.table.time = this.table.share = this.table.to;
    this.prepare();
    this.onpass?.(this.table.time, this.table.share);
    this.kick();
  }
  /** How far the axes go in the picture `at` of the plane, in its pixels. */
  axesIn(at: TableView): number { return this.room * AXES * at.unit; }
  /** Draws the floor as it is seen from straight above that picture. */
  floorIn(at: TableView, ctx: CanvasRenderingContext2D): void {
    const { table } = this;
    this.table = { at, share: 1, time: 1, to: 1 };
    this.prepare();
    this.drawGround(ctx, 1);
    this.table = table;
    this.prepare();
  }
  /** The plane as this view sees it, for a picture of it in its own view: a transform of CSS from the upper left corner. */
  planeTransform(): string {
    const c = this.pc, { x, y, unit } = this.table.at, by = c.unit / unit;
    // What one step across and one step up the picture are to the eye: right, up and away from it.
    const seen = (p: Vec3): number[] => { const y1 = -p.x * c.sy + p.y * c.cy; return [p.x * c.cy + p.y * c.sy, y1 * c.sp + p.z * c.cp, y1 * c.cp - p.z * c.sp]; };
    const u = seen({ x: 1, y: 0, z: 0 }), v = seen({ x: 0, y: 1, z: 0 });
    const far = c.perspective ? 1 / (unit * c.distance) : 0, wu = u[2] * far, wv = -v[2] * far, w = 1 - wu * x - wv * y;
    const row = (a: number, b: number, middle: number): number[] => [a + middle * wu, b + middle * wv, middle * w - a * x - b * y];
    const [a, b, e] = row(u[0] * by, -v[0] * by, c.centre), [d, g, f] = row(-u[1] * by, v[1] * by, c.middle);
    return `matrix3d(${[a, d, 0, wu, b, g, 0, wv, 0, 0, 1, 0, e, f, 0, w].map((n) => +n.toFixed(9)).join()})`;
  }

  /** Camera constants for one frame, so projecting thousands of points does no trig or layout reads. */
  private pc = { width: 800, height: 600, centre: 400, middle: 300, sy: 0, cy: 1, sp: 0, cp: 1, unit: 1, distance: 1, perspective: true, /** How far the bodies have risen out of the plane, 1 when all the way. */ rise: 1 };

  private prepare(): void {
    const { width, height } = this.size();
    const { yaw, pitch, zoom, perspective } = this.camera, free = height - this.taken, across = width - this.moved;
    // On the way from the plane or back to it the eye is partly above it, where the plane looks as it does in its own view.
    const { at, share } = this.table, whole = 2 * Math.PI, mix = (from: number, to: number) => from + (to - from) * share;
    const face = (at.upright ?? 0) * Math.PI / 2, turn = mix(yaw, face + whole * Math.round((yaw - face) / whole)), tilt = mix(pitch, at.upright ? 0 : Math.PI / 2);
    this.pc = {
      width, height, centre: mix(across / 2, at.x), middle: mix((free + this.above) / 2, at.y), sy: Math.sin(turn), cy: Math.cos(turn), sp: Math.sin(tilt), cp: Math.cos(tilt),
      // A sheet of paper also stands clear of the words under the tools.
      unit: (Math.min(across, free - (this.onPaper ? this.above : 0)) * 0.42 / this.room * zoom) ** (1 - share) * at.unit ** share, distance: this.room * 3.2, perspective,
      // A trace of the heights is left, by which what lies on top is told.
      rise: at.flat ? Math.max(1 - share, .005) : 1,
    };
  }

  /**
   * An arrow head: a round cone of one fixed size on the screen (18 px long, a little over 2.3 times
   * as long as it is wide), however long the arrow is or far the view is zoomed. Its faces are ordinary
   * solid polygons, so they hide the edges behind them like any other surface.
   */
  private coneFaces(tip: Vec3, direction: Vec3, fade: number, item: SpaceItem): Drawable[] {
    const HEIGHT_PX = 18, RATIO = 2.4, SIDES = 14;
    const p = this.project(tip);
    const len = Math.hypot(direction.x, direction.y, direction.z);
    if (!p || len === 0) return [];
    // Pixels per world unit at the tip: for three perpendicular unit steps the squared lengths on screen add up to twice the square of the scale.
    let sum = 0;
    for (const e of [{ x: 1, y: 0, z: 0 }, { x: 0, y: 1, z: 0 }, { x: 0, y: 0, z: 1 }]) {
      const q = this.project({ x: tip.x + e.x, y: tip.y + e.y, z: tip.z + e.z });
      if (q) sum += (q.x - p.x) ** 2 + (q.y - p.y) ** 2;
    }
    const scale = Math.sqrt(sum / 2);
    if (!(scale > 0)) return [];
    const h = HEIGHT_PX / scale, r = h / RATIO / 2;
    const a = { x: direction.x / len, y: direction.y / len, z: direction.z / len };
    // Any two unit vectors perpendicular to the axis.
    const seed = Math.abs(a.x) < 0.8 ? { x: 1, y: 0, z: 0 } : { x: 0, y: 1, z: 0 };
    let u = { x: a.y * seed.z - a.z * seed.y, y: a.z * seed.x - a.x * seed.z, z: a.x * seed.y - a.y * seed.x };
    const un = Math.hypot(u.x, u.y, u.z);
    u = { x: u.x / un, y: u.y / un, z: u.z / un };
    const w = { x: a.y * u.z - a.z * u.y, y: a.z * u.x - a.x * u.z, z: a.x * u.y - a.y * u.x };
    const base = { x: tip.x - a.x * h, y: tip.y - a.y * h, z: tip.z - a.z * h };
    const rim: Vec3[] = [];
    for (let i = 0; i < SIDES; i++) {
      const t = (i / SIDES) * Math.PI * 2, c = Math.cos(t) * r, s = Math.sin(t) * r;
      rim.push({ x: base.x + u.x * c + w.x * s, y: base.y + u.y * c + w.y * s, z: base.z + u.z * c + w.z * s });
    }
    const out: Drawable[] = [];
    for (let i = 0; i < SIDES; i++) {
      const ring = this.visibleRing([tip, rim[i], rim[(i + 1) % SIDES]]);
      if (ring) out.push({ kind: 'polygon', pts: ring, depth: ring.reduce((s, q) => s + q.depth, 0) / ring.length, fade, id: item.id, color: item.color, opacity: item.opacity, head: true });
    }
    return out;
  }

  /** Manim: the grey of a face lit from the upper left of the screen, by how it faces that light (#1e1e1e to #787878). */
  private shade(ring: Vec3[], glass = false): string {
    const n = newell(ring);
    return greyHex(Math.round((glass ? 60 : 30) + (glass ? 180 : 90) * this.lit(n, this.facing(n), glass)));
  }

  /** +1 when the side of a surface with normal `n` (in space) faces the camera, else -1. */
  private facing(n: Vec3): number {
    const c = this.pc;
    const y1 = (-n.x * c.sy + n.y * c.cy) * c.rise;
    return -(y1 * c.cp - n.z * c.sp) < 0 ? -1 : 1;
  }

  /** How strongly the side `side` of a surface with normal `n` is lit from the upper left of the screen, 0 to 1. */
  private lit(n: Vec3, side: number, glass = false): number {
    const c = this.pc;
    const nx = n.x, ny = n.y, nz = n.z;
    const right = nx * c.cy + ny * c.sy;
    const y1 = -nx * c.sy + ny * c.cy;
    const toward = -(y1 * c.cp - nz * c.sp);
    const up = y1 * c.sp + nz * c.cp;
    const len = Math.hypot(right, up, toward) || 1;
    const diffuse = Math.max(0, (-.45 * right + .65 * up + .61 * toward) * side / len);
    // A glossy highlight, as on the grey ball of the globe: the light's half-way vector with the eye, (-.45, .65, 1.61).
    const half = Math.max(0, (-.45 * right + .65 * up + 1.61 * toward) * side / len / 1.79);
    const shine = half ** 24;
    if (!glass) return Math.min(1, .78 * diffuse ** 1.4 + .4 * shine);
    // Glass is pale and brightest where it turns away from the eye, so its outline and folds show, as in the videos.
    const edge = 1 - Math.abs(toward) / len;
    return Math.min(1, .3 + .4 * diffuse + .7 * edge * edge + .3 * shine);
  }

  /** The normals of a skin at its corners, each the sum of the normals of the faces that meet there, so it can be
   *  shaded smoothly; kept until the items change. */
  private skinNormals = new WeakMap<SpaceItem, Vec3[]>();
  /** The skin of the ball as it was last drawn, and what for. */
  private ballSkin: { of: string; first: SpaceItem | undefined; list: Drawable[] } | null = null;
  /** Where the skin is drawn: WebGL, made when first needed; null where there is none (then the 2D canvas draws it). */
  private skinLayer: SkinLayer | null | undefined;
  private makeCurveLayer(): CurveLayer | null { return this.curveLayer === undefined ? (this.curveLayer = CurveLayer.make(() => { this.curveLayer = undefined; this.kick(); })) : this.curveLayer; }
  /** Makes the layers ready before they are needed, which would otherwise hold up the first way into space. */
  warm(): void {
    if (this.curveLayer !== undefined || this.skinLayer !== undefined) return;
    this.makeCurveLayer()?.rehearse();
    this.skinLayer = SkinLayer.make();
    this.skinLayer?.fill(new Float32Array([-1, -1, 0, 1, 1, 1, 1, 1, -1, 0, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1]), new Uint16Array([0, 1, 2]), 64, 64, 1);
  }
  /** Where the faces of glass of the frame being drawn are gathered if the graphics card fills them under the lines:
   *  corners and triangles as `SkinLayer.fill` takes them. */
  private panes: { at: Float32Array; faces: Uint16Array } | null = null;
  /** The same, kept from frame to frame. */
  private paneRoom: { at: Float32Array; faces: Uint16Array } | null = null;
  private normalsFor(items: SpaceItem[]): void {
    const sums = new Map<string, Vec3>();
    const key = (p: Vec3) => `${Math.round(p.x * 1e5)},${Math.round(p.y * 1e5)},${Math.round(p.z * 1e5)}`;
    const skins = items.filter((item) => item.label === 'skin' && item.kind.type === 'polygon' && !this.skinNormals.has(item));
    if (!skins.length) return;
    for (const item of skins) {
      const ring = (item.kind as { data: { ring: Vec3[] } }).data.ring;
      const n = newell(ring), len = Math.hypot(n.x, n.y, n.z) || 1;
      for (const p of ring) {
        const k = key(p), s = sums.get(k);
        if (s) { s.x += n.x / len; s.y += n.y / len; s.z += n.z / len; } else sums.set(k, { x: n.x / len, y: n.y / len, z: n.z / len });
      }
    }
    for (const item of skins) this.skinNormals.set(item, (item.kind as { data: { ring: Vec3[] } }).data.ring.map((p) => sums.get(key(p))!));
  }

  /** Manim globe: the stretches of a line on the far half of the ball are dashed and fainter, as in the videos, and the
   *  far pieces of a filled figure are left out (the ball hides them). The ball is centred on the origin, so the far
   *  half is where the depth is positive. */
  private farSideDashed(list: Drawable[]): Drawable[] {
    const out: Drawable[] = [];
    for (const d of list) {
      if (d.ball || d.kind === 'point') { out.push(d); continue; }
      if (d.kind === 'polygon') { const pts = nearPart(d.pts); if (pts.length > 2) out.push(pts === d.pts ? d : { ...d, pts }); continue; }
      const grid = !!d.thin; // the globe's own grid is hidden behind it, not dashed
      let run: Screen[] = [];
      let far = d.pts[0].depth > 0;
      const flush = () => {
        if (run.length > 1 && !(grid && far)) out.push({ ...d, pts: run, open: undefined, depth: run.reduce((a, p) => a + p.depth, 0) / run.length, dashed: far || undefined, fade: far ? d.fade * .55 : d.fade });
      };
      for (const p of d.pts) {
        const here = p.depth > 0;
        if (here !== far) { run.push(p); flush(); run = [p]; far = here; } else run.push(p);
      }
      flush();
    }
    return out;
  }

  /** The many facets of one filled figure (a sphere, a polygon on the globe) become a few shapes, so no seam shows where
   *  they meet and there are few to fill. On the Manim stage a figure is filled once; elsewhere it is glass, whose near and
   *  far side both show. Where it dissolves its facets are as strong as they were, in steps. Shaded solids and vector heads
   *  are left as they are. */
  private mergedFigures(list: Drawable[]): Drawable[] {
    const out: Drawable[] = [], manim = isManim(), merged = new Map<string, Drawable>();
    for (const d of list) {
      if (d.kind !== 'polygon' || d.id === undefined || d.bare || d.head || d.ball || d.unseen || d.skin || d.turned || d.mesh || (!manim && d.opacity >= .3)) { out.push(d); continue; }
      const dim = Math.round((d.dim ?? 1) * 16) / 16, key = `${d.id}|${d.color}|${dim}|${!manim && turnsLeft(d.pts)}`;
      if (!dim) continue;
      const into = merged.get(key);
      if (into) { into.rings!.push(d.pts); into.depth = Math.max(into.depth, d.depth); continue; }
      const first: Drawable = { ...d, dim, rings: [d.pts] };
      merged.set(key, first);
      out.push(first);
    }
    return out;
  }

  /** In the Manim theme what a solid hides is always dashed, as in the videos; elsewhere only in a technical drawing. */
  private get hiddenDashed(): boolean { return (this.technical || isManim()) && !this.onPaper; } // on paper dashes are creases

  /** Where a place is on the screen. */
  place(p: Vec3): { x: number; y: number } | null { return this.project(p); }
  private project(p: Vec3): Screen | null {
    const c = this.pc, z = p.z * c.rise;
    const x1 = p.x * c.cy + p.y * c.sy;
    const y1 = -p.x * c.sy + p.y * c.cy;
    const depth = y1 * c.cp - z * c.sp;
    const up = y1 * c.sp + z * c.cp;
    let k = 1;
    if (c.perspective) {
      const toward = c.distance + depth;
      if (toward < c.distance * 0.01) return null;
      k = c.distance / toward;
    }
    return { x: c.centre + x1 * c.unit * k, y: c.middle - up * c.unit * k, depth };
  }

  /** Distance in front of the camera (perspective) minus the nearest distance that is still drawn; linear in the point. */
  private ahead(p: Vec3): number {
    const c = this.pc;
    if (!c.perspective) return 1;
    const depth = (-p.x * c.sy + p.y * c.cy) * c.cp - p.z * c.rise * c.sp;
    return c.distance + depth - c.distance * 0.01 - 1e-6;
  }

  /** Cuts a world segment to what the camera can see: in front of it, and within the screen plus a margin. */
  private visibleSegment(a: Vec3, b: Vec3, margin = 160): { pts: Screen[]; open: [boolean, boolean] } | null {
    let pa = a, pb = b;
    // An end that is astronomically far (an unbounded line) or cut by the camera has no real end: it should fade, not stop.
    const far = (v: Vec3) => Math.hypot(v.x, v.y, v.z) > 5e4;
    const open: [boolean, boolean] = [far(a), far(b)];
    const fa = this.ahead(pa), fb = this.ahead(pb);
    if (fa < 0 && fb < 0) return null;
    if (fa < 0 || fb < 0) {
      const t = fa / (fa - fb);
      const cut = { x: pa.x + (pb.x - pa.x) * t, y: pa.y + (pb.y - pa.y) * t, z: pa.z + (pb.z - pa.z) * t };
      if (fa < 0) { pa = cut; open[0] = true; } else { pb = cut; open[1] = true; }
    }
    const p = this.project(pa), q = this.project(pb);
    if (!p || !q) return null;
    // Liang–Barsky against the expanded screen rectangle.
    const { width, height } = this.pc;
    const dx = q.x - p.x, dy = q.y - p.y;
    let t0 = 0, t1 = 1;
    for (const [pp, qq] of [[-dx, p.x + margin], [dx, width + margin - p.x], [-dy, p.y + margin], [dy, height + margin - p.y]]) {
      if (Math.abs(pp) < 1e-12) { if (qq < 0) return null; continue; }
      const r = qq / pp;
      if (pp < 0) { if (r > t1) return null; if (r > t0) t0 = r; } else { if (r < t0) return null; if (r < t1) t1 = r; }
    }
    // On screen it is 1 / (distance + depth) that is linear along the segment in a perspective view, not the depth.
    const dist = this.pc.distance, persp = this.pc.perspective;
    const depthAt = (t: number): number => (persp ? 1 / ((1 - t) / (dist + p.depth) + t / (dist + q.depth)) - dist : p.depth + (q.depth - p.depth) * t);
    const at = (t: number): Screen => ({ x: p.x + dx * t, y: p.y + dy * t, depth: depthAt(t) });
    return { pts: [at(t0), at(t1)], open };
  }

  /** A polygon with the part behind the camera removed. */
  private visibleRing(ring: Vec3[]): Screen[] | null {
    const whole = ring.map((v) => this.project(v));
    if (ring.length > 2 && !whole.includes(null)) return whole as Screen[];
    const out: Vec3[] = [];
    for (let i = 0; i < ring.length; i++) {
      const a = ring[i], b = ring[(i + 1) % ring.length];
      const fa = this.ahead(a), fb = this.ahead(b);
      if (fa >= 0) out.push(a);
      if ((fa >= 0) !== (fb >= 0)) {
        const t = fa / (fa - fb);
        out.push({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, z: a.z + (b.z - a.z) * t });
      }
    }
    if (out.length < 3) return null;
    const pts = out.map((v) => this.project(v));
    return pts.some((p) => !p) ? null : (pts as Screen[]);
  }

  /** The faces of a sphere or a plane on the screen, shaded on the Manim stage, and whether all of it is there. The eye is
   *  outside of all that is seen, so none reaches behind it. */
  private meshOf(faces: Float64Array, map?: (v: Vec3) => Vec3): Mesh & { whole: boolean } {
    const at = new Float64Array(4 * faces.length / 3), sizes: number[] = [], veil = this.veil;
    const { sy, cy, sp, cp, unit, distance, perspective, centre, middle, rise } = this.pc;
    let i = 0, whole = true;
    const tones: number[] | undefined = isManim() ? [] : undefined, out = tones && wayOut(faces);
    eachCorner(faces, (x, y, z) => {
      if (out) {
        // The side that is seen is lit, be it the outside or the inside.
        const n = out(x, y, z), n1 = n.y * cy - n.x * sy, side = n1 * cp - n.z * sp > 0 ? -1 : 1;
        tones.push(ballTone(litPart(side * (n.x * cy + n.y * sy), side * (n1 * sp + n.z * cp))));
      }
      if (map) ({ x, y, z } = map({ x, y, z }));
      const high = z * rise, y1 = y * cy - x * sy, depth = y1 * cp - high * sp, k = perspective ? unit * distance / Math.max(distance + depth, distance * .01) : unit;
      at[i++] = centre + (x * cy + y * sy) * k;
      at[i++] = middle - (y1 * sp + high * cp) * k;
      at[i++] = depth;
      const seen = at[i++] = veil ? this.seen({ x, y, z }) : 1;
      if (seen < 1) whole = false;
    }, (n) => sizes.push(n));
    return { at, sizes, tones, whole };
  }

  /** The faces of a mesh whose front is seen (`near`) and those whose back is, each with its mean depth. */
  private walls({ at, sizes, tones = [] }: Mesh): (Mesh & { depth: number; near: boolean })[] {
    const walls = [true, false].map((near) => ({ at: [] as number[], sizes: [] as number[], tones: [] as number[], depth: 0, near }));
    let from = 0;
    for (const n of sizes) {
      let area = 0, depth = 0;
      for (let j = 0; j < n; j++) {
        const p = from + 4 * j, q = from + 4 * ((j + 1) % n);
        area += at[p] * at[q + 1] - at[q] * at[p + 1];
        depth += at[p + 2];
      }
      const wall = walls[area > 0 ? 1 : 0];
      for (let j = 0; j < 4 * n; j++) wall.at.push(at[from + j]);
      for (let j = 0; j < n; j++) wall.tones.push(tones[from / 4 + j]);
      wall.sizes.push(n);
      wall.depth += depth / n;
      from += 4 * n;
    }
    for (const wall of walls) wall.depth /= wall.sizes.length || 1;
    return walls.filter((wall) => wall.sizes.length);
  }

  private forEachDrawable(visit: (d: Drawable) => void, animated = true, occlude = false, bundle = false): void {
    this.prepare();
    let list: Drawable[] = [];
    const now = performance.now();
    const now2 = now;
    let items = this.dying.size && animated ? [...this.data.items, ...[...this.dying.values()].flatMap((d) => d.items)] : this.data.items;
    if (this.spelled) items = [...this.spelledCopies(), ...items];
    if (!this.panes && items.some((item) => item.kind.type === 'faces')) items = items.flatMap(facesOf);
    // A solid made of many pieces under one id (a sphere: faces and rings) swells out of its centre when it is made
    // and shrinks back as it goes, instead of each piece fading on its own.
    const parts = new Map<number, { n: number; x: number; y: number; z: number }>();
    if (this.born.size || this.dying.size) {
      const add = (id: number, v: Vec3) => { const g = parts.get(id) ?? { n: 0, x: 0, y: 0, z: 0 }; g.n++; g.x += v.x; g.y += v.y; g.z += v.z; parts.set(id, g); };
      const pieces = new Map<number, number>();
      for (const item of items) {
        if (item.id === undefined || (!this.born.has(item.id) && !this.dying.has(item.id))) continue;
        pieces.set(item.id, (pieces.get(item.id) ?? 0) + 1);
        const k = item.kind;
        if (k.type === 'polygon') k.data.ring.forEach((v) => add(item.id!, v));
        else if (k.type === 'faces') eachCorner(k.data.faces, (x, y, z) => add(item.id!, { x, y, z }), () => pieces.set(item.id!, pieces.get(item.id!)! + 1));
        else if (k.type === 'polyline') k.data.runs.forEach((run) => run.forEach((v) => add(item.id!, v)));
      }
      for (const [id, count] of pieces) if (count < 4) parts.delete(id);
    }
    // How large each solid with finer layers is on screen, taken from its base layer (which comes first).
    const finer = new Set(items.flatMap((item) => (item.detail ? item.id : [])));
    const reach = new Map<number, { x0: number; x1: number; y0: number; y1: number }>();
    const swell = (id: number | undefined, born: number, fade: number) => {
      const g = id === undefined || (born >= 1 && fade >= 1) ? undefined : parts.get(id);
      if (!g || !g.n) return null;
      const c = { x: g.x / g.n, y: g.y / g.n, z: g.z / g.n };
      // Manim's FadeOut only fades; Space lets a deleted solid shrink a little as it goes.
      const size = born < 1 ? born : isManim() ? 1 : 0.7 + 0.3 * fade;
      return { shown: born < 1 ? fade * born : fade, map: (v: Vec3): Vec3 => ({ x: c.x + (v.x - c.x) * size, y: c.y + (v.y - c.y) * size, z: c.z + (v.z - c.z) * size }) };
    };
    // The Manim stage draws solids (anything made of several faces: a sphere, a cube, a pyramid) in plain shaded grey,
    // with light grey edges, and a single flat polygon in its own colour.
    const manim = isManim();
    const faces = new Map<number, number>();
    const bodies = new Map<number, SpaceItem['body']>();
    /** The bodies that come as one mesh: on the Manim stage their shading shows the shape, not a grid. */
    const meshed = new Set<number | undefined>();
    if (manim) for (const item of items) {
      if (item.kind.type === 'faces') meshed.add(item.id);
      if (item.id === undefined || !item.body) continue;
      bodies.set(item.id, item.body);
      if (item.kind.type === 'polygon') faces.set(item.id, (faces.get(item.id) ?? 0) + 1);
      else if (item.kind.type === 'faces') eachCorner(item.kind.data.faces, () => {}, () => faces.set(item.id!, (faces.get(item.id!) ?? 0) + 1));
    }
    const solid = (id: number | undefined) => {
      const body = id === undefined ? undefined : bodies.get(id);
      return body === 'round' || body === 'flat' || body === 'hull' || body === 'turned' || (body === 'image' && (faces.get(id!) ?? 0) > 1);
    };
    // A ball is made of many small facets; its rings are only a wireframe. In the Manim theme it is drawn as one
    // smoothly shaded disc over its outline, and its facets only hide what is behind them.
    const curved = (id: number | undefined) => {
      const body = id === undefined ? undefined : bodies.get(id);
      return body === 'round' || (body === 'image' && (faces.get(id!) ?? 0) > 24);
    };
    const balls = new Map<number, { x: number; y: number; r: number; depth: number; done: boolean }>();
    if (manim) {
      // The middle of what it reaches is that of the ball, however its facets are spread over it.
      const sums = new Map<number, { low: Vec3; high: Vec3; ring: Vec3[] }>();
      for (const item of items) {
        if (!curved(item.id) || (item.kind.type !== 'polygon' && item.kind.type !== 'faces')) continue;
        const g = sums.get(item.id!) ?? { low: { x: Infinity, y: Infinity, z: Infinity }, high: { x: -Infinity, y: -Infinity, z: -Infinity }, ring: [] };
        const reached = (v: Vec3) => {
          for (const axis of ['x', 'y', 'z'] as const) { g.low[axis] = Math.min(g.low[axis], v[axis]); g.high[axis] = Math.max(g.high[axis], v[axis]); }
          g.ring.push(v);
        };
        if (item.kind.type === 'polygon') item.kind.data.ring.forEach(reached);
        else eachCorner(item.kind.data.faces, (x, y, z) => reached({ x, y, z }));
        sums.set(item.id!, g);
      }
      for (const [id, g] of sums) {
        const c = this.project({ x: (g.low.x + g.high.x) / 2, y: (g.low.y + g.high.y) / 2, z: (g.low.z + g.high.z) / 2 });
        if (!c) continue;
        let r = 0;
        for (const v of g.ring) { const p = this.project(v); if (p) r = Math.max(r, Math.hypot(p.x - c.x, p.y - c.y)); }
        balls.set(id, { x: c.x, y: c.y, r, depth: c.depth, done: false });
      }
    }
    /** A ball of the Manim stage, lying where it is. */
    const disc = (item: SpaceItem, { x, y, r, depth }: { x: number; y: number; r: number; depth: number }, sw: ReturnType<typeof swell>, t: number, fade: number): Drawable => ({
      kind: 'polygon', depth: depth + r * 1e-6, fade: sw ? sw.shown : fade, id: item.id, color: item.color, opacity: .94 * (sw ? 1 : t), bare: true, ball: { x, y, r: r * (sw ? 1 : t) },
      pts: Array.from({ length: 48 }, (_, i) => ({ x: x + r * Math.cos(i * Math.PI / 24), y: y + r * Math.sin(i * Math.PI / 24), depth })),
    });
    // The Manim stage shows the globe as a plain grey ball: its wireframe (the pieces with no object) is left out, the
    // figure's far side is dashed, and the ball is drawn first, behind everything.
    const stage = manim && this.globe && !this.surface;
    /** The unit ball as one disc behind everything, or a ball about another place of the vertical axis. */
    const unitBall = (opacity: number, color?: string, z = 0, size = 1) => {
      const c = this.project({ x: 0, y: 0, z });
      let r = 0;
      for (let i = 0; i < 48; i++) {
        const a = i * Math.PI / 24, cs = size * Math.cos(a), sn = size * Math.sin(a);
        for (const v of [{ x: cs, y: sn, z }, { x: cs, y: 0, z: z + sn }, { x: 0, y: cs, z: z + sn }]) { const p = this.project(v); if (c && p) r = Math.max(r, Math.hypot(p.x - c.x, p.y - c.y)); }
      }
      if (c && r > 0) list.push({ kind: 'polygon', pts: [c, c, c], depth: Infinity, fade: 1, opacity, color, bare: true, ball: { x: c.x, y: c.y, r } });
    };
    // It comes as the plane rounds out to it.
    const rise = stage ? risen(this.table.time) : 1, root = this.table.at.round ? Math.sqrt(rise) : 1;
    if (stage && rise > .05) unitBall(Math.min(1, (rise - .05) / .6), undefined, (root - 1 / root) / 2, (root + 1 / root) / 2);
    // Manim: a surface the plane is shown on (or the ball's sphere) comes with a skin of small faces, shaded grey
    // like a solid; its grid lines are then drawn dark on it, and its rim light grey, as in the videos.
    const skinned = manim && items.some((item) => item.label === 'skin');
    const modelled = skinned || stage; // a model with a plain shaded surface, whose grid is drawn only when asked
    if (skinned) this.normalsFor(items);
    // The ball of hyperbolic space looks the same from every side, as its light turns with the eye: its skin is kept
    // until the ball is shown in another size.
    const skinOf = `${this.pc.width},${this.pc.centre},${this.pc.height},${this.pc.middle},${this.pc.unit},${this.pc.distance},${this.pc.perspective}`;
    const firstSkin = skinned && this.bent ? items.find((item) => item.label === 'skin') : undefined;
    const keptSkin = firstSkin && this.ballSkin?.first === firstSkin && this.ballSkin.of === skinOf ? this.ballSkin.list : null;
    const meshT = this.meshStep(performance.now());
    const meshShown = this.mesh || meshT < 1;
    /** How deep the last part of a sheet of paper was. */
    let sheet: number | null = null;
    for (const item of items) {
      if (item.hidden && !this.showHidden) continue;
      if (item.label === 'skin' && (!manim || keptSkin)) continue;
      // The ball of hyperbolic space: glass like that of any sphere, and on the Manim stage its skin.
      if (item.label === 'ball') { if (!manim) unitBall(item.opacity, item.color); continue; }
      if (stage && item.id === undefined && item.kind.type !== 'point' && item.kind.type !== 'label' && !(meshShown && item.opacity < 0.3)) continue;
      let fade = item.share === undefined || (item.id !== undefined && (item.id === this.selected || item.id === this.hover)) ? 1 : item.share;
      if (fade <= 0) continue;
      if (item.id !== undefined && this.dying.has(item.id)) fade *= 1 - rate(Math.min(1, (now2 - this.dying.get(item.id)!.t0) / DIE_MS));
      let t = 1;
      if (animated && item.id !== undefined && this.born.has(item.id)) t = rate(Math.min(1, (now - this.born.get(item.id)!) / bornMs()));
      const k = item.kind;
      if (k.type === 'point' || k.type === 'label') {
        const p = this.project(k.data.position), dim = this.seen(k.data.position) * (k.type === 'label' ? this.nearer(k.data.position) : 1) * (p ? this.through(p) : 1);
        if (p && dim > 0) list.push({ kind: 'point', pts: [p], depth: p.depth, fade, dim, id: item.id, color: item.color, opacity: item.opacity * t, label: item.label, textOnly: k.type === 'label', hollow: this.finite && item.id != null && item.label == null });
      } else if (k.type === 'cone') {
        list.push(...this.coneFaces(k.data.tip, k.data.direction, fade, item));
      } else if (k.type === 'faces') {
        const hull = item.body === 'hull', sw = swell(item.id, t, fade), mesh = this.meshOf(k.data.faces, sw?.map), ball = item.id === undefined ? undefined : balls.get(item.id);
        const body: Drawable = { kind: 'polygon', pts: [], mesh, depth: 0, fade: sw ? sw.shown : fade, id: item.id, color: item.color, opacity: item.opacity * (sw ? 1 : t) };
        if (!manim) { list.push(body); continue; }
        // The Manim stage has bodies in one light: a sphere is solid and grey, a plane is of its colour and seen through. A
        // whole sphere is a disc, whose faces only hide what is behind it; one that dissolves shows its far wall first. A
        // solid with sides shows those that face the eye, and a flat figure is as strong as in flat space.
        if (ball && mesh.whole) list.push(disc(item, ball, sw, t, fade), { ...body, bare: true, unseen: true });
        else for (const wall of this.walls(mesh)) if (wall.near || !hull) list.push({ ...body, mesh: wall, depth: wall.depth, bare: (ball && true) || hull || undefined, opacity: (ball ? 1 : hull ? .94 : item.opacity < .2 ? PLANE_WALL : .55) * (sw ? 1 : t) });
      } else if (item.label === 'fill') {
        continue; // the inside of a polygon is drawn with the surface it lies on
      } else if (k.type === 'polyline') {
        const sw = swell(item.id, t, fade);
        const thin = item.opacity < 0.3; // a faint grid on a surface (a sphere's meridians): hairlines, never dashed
        // Manim: a solid's edges are light grey, and the faint grid of a sphere is left out: its shading shows the shape.
        if (manim && (thin || curved(item.id)) && (solid(item.id) || meshed.has(item.id))) continue;
        const scenery = modelled && item.id === undefined;
        if (scenery && thin && !meshShown) continue;
        if (scenery && thin && meshT < 1) {
          // Coming: each line draws itself along the surface as it brightens. Going: they fade out.
          if (this.mesh) t = Math.min(t, meshT);
          fade *= this.mesh ? meshT : 1 - meshT;
        }
        const lineColor = manim && (solid(item.id) || item.body === 'cone') ? EDGE : scenery ? (thin ? '#0c0c0c' : RIM) : item.color;
        const lineOpacity = scenery && thin ? Math.min(.6, item.opacity * 2.5) : item.opacity;
        let showing = 1;
        if (item.id !== undefined || item.detail) {
          if (!item.detail) {
            const box = { x0: Infinity, x1: -Infinity, y0: Infinity, y1: -Infinity };
            if (finer.has(item.id)) for (const run of k.data.runs) for (const v of run) { const p = this.project(v); if (p) { box.x0 = Math.min(box.x0, p.x); box.x1 = Math.max(box.x1, p.x); box.y0 = Math.min(box.y0, p.y); box.y1 = Math.max(box.y1, p.y); } }
            reach.set(item.id!, box);
          } else {
            const box = item.id === undefined ? undefined : reach.get(item.id);
            // The grid of the ball itself belongs to no object: its radius is the unit.
            const radius = item.id === undefined ? this.pc.unit : box ? Math.max(box.x1 - box.x0, box.y1 - box.y0) / 2 : 0;
            const from = DETAIL_FROM[Math.min(item.detail, DETAIL_FROM.length - 1)];
            showing = Math.min(1, Math.max(0, (radius - from) / (from * 0.3)));
            if (showing <= 0) continue;
          }
        }
        const shown = (sw ? sw.shown : fade) * showing;
        const place = (v: Vec3): Screen | null => this.project(sw ? sw.map(v) : v);
        const { size } = item;
        if (item.body === 'turned') {
          // The solid itself hides part of these lines, which the engine has worked out; other things are compared as usual.
          for (const { hidden, points } of this.roundLines().get(item.id!) ?? []) {
            const pts = points.map(place) as Screen[];
            if (pts.some((p) => !p)) continue;
            list.push({ kind: 'line', pts, self: item.id, dashed: (hidden && this.hiddenDashed) || undefined, depth: pts.reduce((a, p) => a + p.depth, 0) / pts.length, fade: shown * (hidden && !this.hiddenDashed ? .4 : 1), id: item.id, color: lineColor, opacity: lineOpacity });
          }
          continue;
        }
        if (item.body === 'cone' && !thin) {
          for (const pts of outlineOfCone(k.data.runs.map((run) => run.map((v) => (sw ? sw.map(v) : v))), (v) => this.project(v))) list.push({ kind: 'line', pts, depth: (pts[0].depth + pts[1].depth) / 2, fade: shown, id: item.id, color: lineColor, opacity: lineOpacity });
        }
        for (const run of k.data.runs) {
          if (run.length === 1) {
            const p = this.project(run[0]), dim = this.seen(run[0]) * (p ? this.through(p) : 1);
            if (p && dim > 0) list.push({ kind: 'point', pts: [p], depth: p.depth, fade, dim, size, color: item.color, opacity: item.opacity });
            continue;
          }
          const above = this.horizon?.from;
          if (this.veil || (above !== undefined && run.some((v) => v.z > above))) {
            for (const piece of this.faded(run, place, sw ? 1 : t)) for (const part of this.dimmed(piece.pts, piece.dim)) list.push({ kind: 'line', ...part, depth: piece.depth, fade: shown, id: item.id, color: lineColor, opacity: lineOpacity, thin, size });
            continue;
          }
          if (run.length === 2 && !this.sheet) {
            // Lines, rays and segments are cut to the screen, so they can be as long as they like.
            const cut = this.visibleSegment(run[0], run[1]);
            if (!cut) continue;
            list.push({ kind: 'line', pts: t < 1 ? truncate(cut.pts, t, this.away) : cut.pts, open: dissolving(cut.open), depth: (cut.pts[0].depth + cut.pts[1].depth) / 2, fade: fade * showing, id: item.id, color: lineColor, opacity: lineOpacity, thin, size, dashed: item.dashed, dashes: item.dashes });
            continue;
          }
          const pts = run.map(place);
          if (pts.some((p) => !p)) continue;
          let ok = pts as Screen[];
          if (t < 1 && !sw) ok = truncate(ok, t, this.away);
          if (ok.length < 2) continue;
          for (const part of this.dimmed(ok)) list.push({ kind: 'line', ...part, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, fade: shown, id: item.id, color: lineColor, opacity: lineOpacity, thin, size, dashed: item.dashed, dashes: item.dashes });
        }
      } else {
        const sw = swell(item.id, t, fade);
        const ok = this.visibleRing(sw ? k.data.ring.map(sw.map) : k.data.ring);
        const n = k.data.ring.length;
        const dim = this.seen(k.data.ring.reduce((a, v) => ({ x: a.x + v.x / n, y: a.y + v.y / n, z: a.z + v.z / n }), { x: 0, y: 0, z: 0 }));
        if (!ok || dim <= 0) continue;
        // Whatever faces away on a solid is behind it: small pieces sorted by their depth would show through at its edges.
        if ((item.body === 'hull' || item.body === 'turned') && manim && this.facing(newell(k.data.ring)) < 0) continue;
        if (item.paper) {
          // Lit by how it is turned to the light above, so that a part on its way over is told from the one that lies.
          const n = newell(k.data.ring), tilt = Math.abs(n.z) / (Math.hypot(n.x, n.y, n.z) || 1), side = this.facing(n) < 0 ? 1 : 0;
          const lit = (tone: string, depth = .28) => `#${tone.split(',').map((v) => Math.round(Number(v) * (1 - depth * (1 - tilt))).toString(16).padStart(2, '0')).join('')}`;
          // A part that is folded up stands over the one that lies: the eye sees it in front from above, and behind it from below.
          sheet = sheet === null ? ok.reduce((a, p) => a + p.depth, 0) / ok.length : sheet - Math.sign(this.pc.sp) * 1e-6 * this.room;
          list.push({ kind: 'polygon', dim, pts: ok, depth: sheet, fade, color: lit(item.paper[side]), pale: item.pale && lit(item.pale[side], .12), opacity: 1, bare: true, paper: true, shows: item.shows, fan: fans(k.data.ring, n) });
          continue;
        }
        const skin = item.label === 'skin';
        const grey = manim && (skin || item.label === 'face' || solid(item.id)), clear = item.body === 'cone';
        // Manim: a solid's faces are near opaque, so what is behind them is hidden (and dashed, see `hiddenDashed`).
        const opacity = skin || clear ? item.opacity : grey ? .94 : manim ? Math.max(.55, item.opacity) : item.opacity;
        const ball = item.id !== undefined ? balls.get(item.id) : undefined;
        if (ball && !ball.done) {
          // The shaded disc, once per sphere, a little behind its nearest facets so they stay in front of what they cover.
          ball.done = true;
          list.push({ ...disc(item, ball, sw, t, fade), dim });
        }
        // A skin is shaded smoothly: each corner lit by the surface's normal there, on the side the face shows.
        const normals = skin ? this.skinNormals.get(item) : undefined;
        const side = normals ? this.facing(newell(k.data.ring)) : 0;
        const shades = normals && ok.length === normals.length ? normals.map((n) => this.lit(n, side, item.opacity < GLASS)) : undefined;
        // How much of a surface that fades out toward its top is there at each corner, so it fades smoothly too.
        const fades = shades ? k.data.ring.map((p) => this.seen(p)) : undefined;
        list.push({ kind: 'polygon', dim, shades, fades, pts: ok, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, fade: sw ? sw.shown : fade, id: item.id, color: grey || (manim && clear) ? this.shade(k.data.ring, clear) : item.color, opacity: opacity * (sw ? 1 : t), bare: grey || clear || undefined, clear: clear || undefined, turned: item.body === 'turned' || undefined, unseen: ball ? true : undefined, skin: skin || undefined });
      }
    }
    if (stage) list = this.farSideDashed(list);
    if (manim) list = this.mergedFigures(list);
    // Painter's order: far first, so near faces cover far ones and points stay on top. A surface's skin comes first of
    // all: what it hides is left out or dashed, and the figure on it lies over it.
    const rank = (d: Drawable) => (d.skin ? -1 : d.head ? 3 : d.kind === 'polygon' ? 0 : d.kind === 'line' ? 1 : 2);
    list.sort((a, b) => rank(a) - rank(b) || b.depth - a.depth);
    if (keptSkin) list = [...keptSkin, ...list];
    else if (firstSkin) this.ballSkin = { of: skinOf, first: firstSkin, list: list.filter((d) => d.skin) };
    if (this.hiddenDashed && occlude) list = this.withFaceEdges(list);
    if (occlude) list = this.dimBehindFaces(list);
    if (this.turned && !manim && (bundle || !animated)) list = roundFaces(list);
    if (bundle && !manim && !this.panes) list = this.mergedFigures(list);
    if (bundle && (this.veil || this.sheet || this.onPaper || this.dense)) list = this.bundled(list);
    list.forEach(visit);
  }

  /** On an endless surface every line is many stretches that differ only in strength. All lines of one look are one
   *  stroke, since each stroke costs a pass over the screen, and what is touched is a stroke of its own on top. The 2D
   *  canvas has one strength for a stroke, so there each strength is another. */
  private bundled(list: Drawable[]): Drawable[] {
    const out: Drawable[] = [], touched: Drawable[] = [];
    const bundles = new Map<string, { pts: Screen[]; dim: number }[]>();
    for (const d of list) {
      if (d.kind !== 'line' || (d.dashed && !this.curveLayer) || d.open) {
        if (d.kind !== 'line') out.push(...touched.splice(0));
        out.push(d);
        continue;
      }
      // What goes with an object of a surface is lit with it.
      const of = d.id !== undefined && d.id > FADING_SOLIDS ? d.id - FADING_SOLIDS : d.id;
      const lit = of !== undefined && (of === this.selected || of === this.hover || this.marked.has(of));
      const key = `${lit ? d.id : ''}|${d.color}|${this.curveLayer ? '' : d.dim}|${d.fade}|${d.opacity}|${d.thin}|${d.size}|${d.dashed}|${d.dashes}`;
      const strand = { pts: d.pts, dim: d.dim ?? 1, phase: d.dashPhase };
      const strands = bundles.get(key);
      if (strands) { strands.push(strand); continue; }
      const first = [strand];
      bundles.set(key, first);
      (lit ? touched : out).push({ ...d, strands: first });
    }
    out.push(...touched);
    return out;
  }

  /**
   * Faces are translucent, so a point or line behind one must look dimmer than the same thing in front of it. Painter's
   * order cannot do that (lines and points are drawn after every face), so each is compared with the faces over it: at
   * a vertex the face's nearness is interpolated across its triangles (1/distance is affine on screen for a plane, and
   * so is depth in an orthographic view), and what lies behind is faded by the face's fill. A line that passes through
   * a face is split where it does.
   */
  /** In a technical drawing a face has no outline of its own: its edges are lines (once each), so they can be dashed. */
  private withFaceEdges(list: Drawable[]): Drawable[] {
    // Looking for the edges of faces costs a key for every piece of every line, so not without a face that has any.
    if (!list.some((d) => d.kind === 'polygon' && !d.mesh && d.opacity >= 0.3 && !(isManim() && d.bare))) return list;
    const key = (a: Screen, b: Screen) => {
      const k = (p: Screen) => `${Math.round(p.x * 2)},${Math.round(p.y * 2)}`;
      const x = k(a), y = k(b);
      return x < y ? `${x}|${y}` : `${y}|${x}`;
    };
    // A surface's skin and the figure on it have no edges of their own (the figure's sides are its own lines).
    if (isManim() && list.some((d) => d.skin)) return list;
    const seen = new Set<string>();
    for (const d of list) if (d.kind === 'line') for (let i = 1; i < d.pts.length; i++) seen.add(key(d.pts[i - 1], d.pts[i]));
    const out: Drawable[] = [];
    for (const d of list) {
      // In the Manim theme shaded facets and a figure made of many facets (on the globe) have no edges of their own.
      if (d.kind !== 'polygon' || d.mesh || d.opacity < 0.3 || (isManim() && (d.bare || (d.rings?.length ?? 1) > 1))) { out.push(d); continue; }
      const own: Drawable = { ...d, bare: true };
      out.push(own);
      for (let i = 0; i < d.pts.length; i++) {
        const a = d.pts[i], b = d.pts[(i + 1) % d.pts.length], k = key(a, b);
        if (seen.has(k)) continue;
        seen.add(k);
        out.push({ kind: 'line', pts: [a, b], depth: (a.depth + b.depth) / 2, fade: d.fade, id: d.id, color: d.color, opacity: 1, own });
      }
    }
    // Lines are drawn after the faces, so the order of the pieces is kept stable by depth within each kind.
    const rank = (d: Drawable) => (d.skin ? -1 : d.head ? 3 : d.kind === 'polygon' ? 0 : d.kind === 'line' ? 1 : 2);
    return out.sort((a, b) => rank(a) - rank(b) || b.depth - a.depth);
  }

  private dimBehindFaces(list: Drawable[]): Drawable[] {
    const c = this.pc;
    const near = (p: Screen) => (c.perspective ? 1 / (c.distance + p.depth) : -p.depth);
    const eps = c.perspective ? (0.004 * this.room) / (c.distance * c.distance) : 0.004 * this.room;
    type Face = { minX: number; maxX: number; minY: number; maxY: number; tris: number[][]; keep: number; src: Drawable; stamp: number; nmax: number; slack: number; glass: boolean };
    const faces: Face[] = [];
    let items = 0;
    const skinned = isManim() && list.some((d) => d.skin);
    // Behind the glass of the ball's sphere the solids of hyperbolic space hide each other as they do in flat space.
    const solidSkin = skinned && list.some((d) => d.skin && d.opacity >= GLASS);
    const thin = list.some((d) => d.thin);
    const add = (d: Drawable, pts: Screen[]): void => {
      const alpha = Math.min(0.28, d.opacity * 0.5) * d.fade;
      // The fan below is only right for a convex outline.
      if (alpha < (this.hiddenDashed ? 0.005 : 0.02) || pts.length < 3 || (pts.length > 8 && !d.paper) || !convex(pts)) return;
      const tris: number[][] = [];
      const first = pts[0];
      for (let i = 1; i + 1 < pts.length; i++) {
        const b = pts[i], e = pts[i + 1];
        const det = (b.y - e.y) * (first.x - e.x) + (e.x - b.x) * (first.y - e.y);
        if (Math.abs(det) < 1e-9) continue;
        tris.push([first.x, first.y, b.x, b.y, e.x, e.y, near(first), near(b), near(e), det]);
      }
      if (!tris.length) return;
      let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity, nmin = Infinity, nmax = -Infinity;
      for (const p of pts) {
        const n = near(p);
        if (p.x < minX) minX = p.x; if (p.x > maxX) maxX = p.x; if (p.y < minY) minY = p.y; if (p.y > maxY) maxY = p.y;
        if (n < nmin) nmin = n; if (n > nmax) nmax = n;
      }
      // A face of a curved surface's skin is a chord of it: what lies on the surface may be a little behind the face,
      // by up to about half the face's own depth, and is not hidden by it.
      // A see-through skin (the hyperboloid, the ball's sphere) hides only its own grid behind it, so it reads as one
      // sheet of glass; the figure shows through it.
      faces.push({ minX, maxX, minY, maxY, tris, keep: d.paper ? d.shows ?? PAPER_SHOWS : 1 - 1.4 * alpha, src: d, stamp: 0, nmax, slack: d.skin || this.bent ? 0.5 * (nmax - nmin) : 0, glass: !!d.skin && d.opacity < GLASS });
    };
    for (const d of list) {
      if (d.kind !== 'polygon') items += d.pts.length;
      else if (!d.mesh && !(d.skin && d.opacity < GLASS && !thin)) add(d, d.pts); // glass hides only its own grid
    }
    // The faces of a mesh are looked at one by one only if there are not too many of them for that (see below).
    const meshes = list.filter((d) => d.mesh && (!isManim() || d.bare || d.opacity > PLANE_WALL));
    if (meshes.reduce((n, d) => n + d.mesh!.sizes.length, 0) * items > 1_500_000) return list;
    for (const d of meshes) {
      const { at, sizes } = d.mesh!;
      let from = 0;
      for (const n of sizes) {
        add(d, Array.from({ length: n }, (_, k) => ({ x: at[from + 4 * k], y: at[from + 4 * k + 1], depth: at[from + 4 * k + 2] })));
        from += 4 * n;
      }
    }
    // Too much to compare is left unoccluded. A surface's skin is many small faces spread over the screen, which the
    // grid below keeps cheap, so it is judged by the faces over each cell instead of by all of them. So is a figure with
    // a cone, whose spheres come and go: its lines do not turn from dashed to solid with them.
    const spread = skinned || this.cone || this.turned;
    if (!faces.length || (!spread && faces.length * items > 1_500_000)) return list;

    // Faces are bucketed on a coarse screen grid, so a vertex is only tested against the few faces over its cell.
    // A skin's faces are small, so a finer grid keeps few of them over each cell.
    const CELL = skinned ? 20 : 48;
    const cols = Math.ceil(c.width / CELL) + 1, rows = Math.ceil(c.height / CELL) + 1;
    const grid: Face[][] = Array.from({ length: cols * rows }, () => []);
    for (const face of faces) {
      const x0 = Math.max(0, Math.floor(face.minX / CELL)), x1 = Math.min(cols - 1, Math.floor(face.maxX / CELL));
      const y0 = Math.max(0, Math.floor(face.minY / CELL)), y1 = Math.min(rows - 1, Math.floor(face.maxY / CELL));
      for (let gy = y0; gy <= y1; gy++) for (let gx = x0; gx <= x1; gx++) grid[gy * cols + gx].push(face);
    }
    if (spread) {
      let filled = 0, load = 0;
      for (const cell of grid) if (cell.length) { filled++; load += cell.length; }
      if (items * (load / Math.max(1, filled)) > 400_000) return list;
    }
    let thinNow = false; // whether what is being tested is a faint grid line, which see-through skins hide too
    const factor = (x: number, y: number, n: number, self?: number): number => {
      const gx = Math.floor(x / CELL), gy = Math.floor(y / CELL);
      if (gx < 0 || gy < 0 || gx >= cols || gy >= rows) return 1;
      let f = 1;
      for (const face of grid[gy * cols + gx]) {
        if (x < face.minX || x > face.maxX || y < face.minY || y > face.maxY || (face.glass && !thinNow) || (self !== undefined && face.src.id === self)) continue;
        for (const t of face.tris) {
          const u = ((t[3] - t[5]) * (x - t[4]) + (t[4] - t[2]) * (y - t[5])) / t[9];
          const v = ((t[5] - t[1]) * (x - t[4]) + (t[0] - t[4]) * (y - t[5])) / t[9];
          const w = 1 - u - v;
          if (u < -1e-6 || v < -1e-6 || w < -1e-6) continue;
          if (u * t[6] + v * t[7] + w * t[8] > n + eps + face.slack) {
            // Behind a solid skin is simply hidden: no need to look further.
            if (solidSkin || (skinned && thinNow)) return 0;
            f *= face.keep;
          }
          break;
        }
      }
      return f;
    };

    const out: Drawable[] = [];
    const covers: Cover[] = [];
    let stamp = 0;
    for (const d of list) {
      thinNow = !!d.thin;
      if (d.kind === 'polygon') {
        // Manim: the pieces of a figure on a surface that the surface's skin hides are not drawn.
        if (solidSkin && !d.skin && !d.bare && d.id !== undefined) {
          const rings = (d.rings ?? [d.pts]).filter((ring) => {
            const m = ring.reduce((a, p) => ({ x: a.x + p.x / ring.length, y: a.y + p.y / ring.length, depth: a.depth + p.depth / ring.length }), { x: 0, y: 0, depth: 0 });
            return factor(m.x, m.y, near(m)) >= 1;
          });
          if (rings.length) out.push(rings.length === (d.rings ?? [d.pts]).length ? d : { ...d, pts: rings[0], rings });
          continue;
        }
        out.push(d);
        continue;
      }
      if (d.kind === 'point') {
        const f = factor(d.pts[0].x, d.pts[0].y, near(d.pts[0]));
        if (f > .003) out.push(f < 1 ? { ...d, fade: d.fade * f } : d);
        continue;
      }
      if (d.pts.length === 2) {
        // A straight edge: where each face covers it, and from which point it is behind, is solved exactly (hiddenLines.ts).
        const [a, b] = d.pts;
        const na = near(a), nb = near(b);
        covers.length = 0;
        stamp++;
        const len = Math.hypot(b.x - a.x, b.y - a.y);
        const steps = Math.max(1, Math.ceil(len / (CELL / 2)));
        const lox = Math.min(a.x, b.x), hix = Math.max(a.x, b.x), loy = Math.min(a.y, b.y), hiy = Math.max(a.y, b.y);
        // A face nearer than the edge's nearest end can hide it; one entirely behind the edge cannot.
        const nmin = Math.min(na, nb) - eps;
        const test = (face: Face): void => {
          if (face.nmax < nmin || face.src === d.own || (d.self !== undefined && face.src.id === d.self) || (face.glass && !d.thin)) return;
          if (hix < face.minX || lox > face.maxX || hiy < face.minY || loy > face.maxY) return;
          for (const t of face.tris) hiddenInTriangle(a.x, a.y, b.x, b.y, na, nb, t, eps + face.slack, face.keep, covers);
        };
        for (let k = 0; k <= steps; k++) {
          const gx = Math.floor((a.x + (b.x - a.x) * (k / steps)) / CELL), gy = Math.floor((a.y + (b.y - a.y) * (k / steps)) / CELL);
          if (gx < 0 || gy < 0 || gx >= cols || gy >= rows) continue;
          for (const face of grid[gy * cols + gx]) {
            if (face.stamp === stamp) continue;
            face.stamp = stamp;
            test(face);
          }
        }
        const parts = pieces(covers, this.hiddenDashed && !d.thin, d.thin ? 0.5 : undefined).filter((part) => !(skinned && d.thin && part.level < 1));
        if (parts.length === 1 && parts[0].level === 1) { out.push(d); continue; }
        for (const part of parts) {
          if (part.level <= .003) continue;
          const at = (t: number): Screen => {
            const n = na + (nb - na) * t;
            return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, depth: c.perspective ? 1 / n - c.distance : -n };
          };
          const hidden = this.hiddenDashed && !d.thin && part.level < 0.5;
          const ends = d.open && dissolving([part.t0 <= 0 && d.open[0], part.t1 >= 1 && d.open[1]]);
          out.push({ ...d, pts: [at(part.t0), at(part.t1)], fade: hidden ? d.fade : d.fade * part.level, open: ends, dashed: hidden || d.dashed, dashPhase: part.t0 * len });
        }
        continue;
      }
      const pts = d.pts;
      const f = pts.map((p) => { const v = factor(p.x, p.y, near(p), d.self); return d.thin ? (v < 1 ? 0.5 : 1) : this.hiddenDashed ? (v < 1 ? 0 : 1) : v; });
      if (f.every((v) => v === 1)) { out.push(d); continue; }
      let start = 0;
      for (let i = 1; i <= pts.length; i++) {
        if (i < pts.length && Math.abs(f[i] - f[start]) < 0.04) continue;
        const piece = pts.slice(start, i < pts.length ? i + 1 : i);
        if (piece.length >= 2 && !(skinned && d.thin && f[start] < 1)) {
          const level = f.slice(start, i).reduce((s, v) => s + v, 0) / (i - start);
          const ends = d.open && d.pts.length === 2 ? dissolving([start === 0 && d.open[0], i >= pts.length && d.open[1]]) : d.open;
          const hidden = this.hiddenDashed && !d.thin && level < 0.5;
          out.push({ ...d, pts: d.pts.length === 2 ? [piece[0], piece[piece.length - 1]] : piece, fade: hidden ? d.fade : d.fade * level, open: ends, dashed: hidden || d.dashed });
        }
        start = i;
      }
    }
    return out;
  }

  /** Where the lines of an endless surface are drawn: they are long, and the graphics card strokes them many times faster
   *  than the 2D canvas. Made when first needed; null where there is no WebGL 2 (then the 2D canvas draws them). */
  private curveLayer: CurveLayer | null | undefined;
  /** Whether the scene has so many lines that drawing each by itself would hold it up. */
  private dense = false;

  /** The grid of a surface that goes on forever, under the figure on it. */
  private drawNet(ctx: CanvasRenderingContext2D, layer: CurveLayer | null): void {
    if (!this.net.length) return;
    const width = isManim() ? 1 : .7;
    ctx.lineCap = 'butt';
    ctx.lineJoin = 'bevel';
    ctx.lineWidth = width;
    ctx.strokeStyle = NET_INK;
    const to = layer ?? ctx;
    to.beginPath();
    for (const { dim, pts } of this.netOnScreen(this.netP)) {
      if (layer) layer.strength = dim; else ctx.beginPath();
      let down = false;
      for (let i = 0; i < pts.length; i += 2) {
        if (Number.isNaN(pts[i])) { down = false; continue; }
        if (down) to.lineTo(pts[i], pts[i + 1]); else to.moveTo(pts[i], pts[i + 1]);
        down = true;
      }
      ctx.globalAlpha = NET_ALPHA * dim;
      if (!layer) ctx.stroke();
    }
    layer?.stroke({ rgb: hexToRgb(NET_INK)!, core: width, coreAlpha: NET_ALPHA, halo: 0, haloAlpha: 0 });
    ctx.globalAlpha = 1;
  }

  private draw(now: number): void {
    this.frame = 0;
    noteFrame(now);
    const { width, height } = this.size();
    const dpr = Math.min(1.5, pixelRatio());
    if (this.canvas.width !== Math.round(width * dpr) || this.canvas.height !== Math.round(height * dpr)) {
      this.canvas.width = Math.round(width * dpr);
      this.canvas.height = Math.round(height * dpr);
    }
    const ctx = this.ctx;
    const { table } = this, passing = table.time !== table.to;
    if (passing) {
      table.time = Math.max(0, Math.min(1, table.time + (table.to ? 1 : -1) * Math.min(48, this.last ? now - this.last : 16) / (TILT_MS + (table.at.upright === 2 ? TURN_MS : 0))));
      table.share = smooth(Math.min(1, table.time / (table.at.upright === 2 ? TURNED : EXCHANGE)));
    }
    if (this.turn) {
      const { yaw, pitch, byYaw, byPitch, t0 } = this.turn, p = smooth(Math.min(1, (now - t0) / 600));
      this.camera.yaw = yaw + byYaw * p;
      this.camera.pitch = pitch + byPitch * p;
      if (p >= 1) this.turn = null;
    }
    const room = Math.min(this.foot, height / 2) - this.taken, over = (this.foot && this.head) - this.above, right = this.aside - this.moved, settled = Math.abs(room) < .5 && Math.abs(over) < .5 && Math.abs(right) < .5;
    const follow = settled ? 1 : 1 - Math.exp(-Math.min(48, this.last ? now - this.last : 16) / 90);
    this.taken += room * follow;
    this.above += over * follow;
    this.moved += right * follow;
    this.ringed = null;
    const passed = Math.min(48, this.last ? now - this.last : 16), gap = Math.log(this.extent / this.room);
    this.netP = Math.min(1, this.netP + passed / GRID_MS);
    this.room = Math.abs(gap) < .002 ? this.extent : this.room * Math.exp(gap * (1 - Math.exp(-passed / 110)));
    this.prepare();
    if (passing) this.onpass?.(table.time, table.share);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    if (this.spin) this.camera.yaw += Math.min(48, this.last ? now - this.last : 16) * 0.00035;
    this.last = now;
    for (const [id, t0] of this.born) if (now - t0 > bornMs()) this.born.delete(id);
    for (const [id, d] of this.dying) if (now - d.t0 > DIE_MS) this.dying.delete(id);
    const step = Math.min(.1, Math.max(.016, (now - (this.lastP || now)) / 450));
    this.lastP = now;
    let moving = !settled || this.room !== this.extent;
    const ease = (p: number, on: boolean) => { const q = on ? Math.min(1, p + step) : Math.max(0, p - step); if (q !== (on ? 1 : 0)) moving = true; return q; };
    const floor = this.gridP + (this.ground ? 1 : -1) * step * 450 / GRID_MS;
    this.gridP = Math.max(0, Math.min(1, floor));
    if (floor > 0 && floor < 1) moving = true;
    this.axesP = ease(this.axesP, this.axes);
    const layered = this.veil || this.sheet || this.copies.length || this.onPaper || this.dense;
    if (layered) this.makeCurveLayer();
    const layer = layered && this.curveLayer && !this.curveLayer.lost ? this.curveLayer : null;
    layer?.begin(width, height, dpr);
    // Back to front: the ground, the skin of a surface, the lines on the graphics card, and the canvas itself with the rest.
    const skinned = !!this.sheet || (isManim() && this.data.items.some((item) => item.label === 'skin')), stack = Stack.of(this.canvas);
    stack.begin(width, height, dpr);
    const ground = layer || skinned ? stack.back() : ctx;
    // Where the plane bends, what stands in space comes after it.
    const settledIn = table.at.flat ? 1 : 1 - Math.min(1, table.time / .4);
    if (this.gridP * settledIn > 0) this.drawGround(ground, this.gridP * settledIn);
    if (this.axesP * settledIn > 0) this.drawAxes(ground, smooth(this.axesP * settledIn));
    this.drawGuide(ground);
    /** Whether the lines of the layer may stay on it, under the canvas, and whether something on the canvas lies over them. */
    let under = !!layer, covered = false;
    /** Whether the layer holds lines that are to be copied onto the canvas. */
    let waiting = false;
    const copyLines = (operation: GlobalCompositeOperation) => {
      layer!.finish();
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = operation;
      ctx.drawImage(layer!.canvas, 0, 0, width, height);
      ctx.globalCompositeOperation = 'source-over';
      layer!.clear();
      waiting = false;
    };
    /** Call before something is drawn on the canvas over the lines there are. */
    const layLines = () => { if (under) covered = true; else if (waiting) copyLines('source-over'); };
    /** Call before a line is drawn on the layer. One over what is on the canvas cannot stay under it: from then on lines are copied. */
    const moreLines = () => {
      if (under && covered) { copyLines('destination-over'); under = false; }
      waiting = !under;
    };
    this.tintP = ease(this.tintP, this.tint);
    if (this.skinLayer === undefined && layer) this.skinLayer = SkinLayer.make();
    const panes = this.panes = layer && !skinned && this.skinLayer ? this.paneRoom ??= { at: new Float32Array(7 * 0x4000), faces: new Uint16Array(3 * 0x4000) } : null;
    /** How many corners and numbers of corners wait there, and whether some have been laid down. */
    let corners = 0, turns = 0, laidPanes = false;
    const layPanes = () => {
      if (!turns) return;
      this.skinLayer!.fill(panes!.at.subarray(0, 7 * corners), panes!.faces.subarray(0, turns), width, height, dpr, laidPanes);
      skin = this.skinLayer;
      laidPanes = true;
      corners = turns = 0;
    };
    /** Takes the faces of a body, to lie under the lines. */
    const glaze = ({ at: from, sizes, tones }: Mesh, rgb: string, alpha: number) => {
      const { at, faces } = panes!, [r, g, b] = rgb.split(',').map((v) => Number(v) / 255);
      let i = 0;
      for (const n of sizes) {
        if (corners + n > 0x4000) layPanes();
        for (let j = 1; j + 1 < n; j++) { faces[turns++] = corners; faces[turns++] = corners + j; faces[turns++] = corners + j + 1; }
        for (let k = 7 * corners, end = i + 4 * n; i < end; i += 4) {
          at[k++] = from[i] / width * 2 - 1;
          at[k++] = 1 - from[i + 1] / height * 2;
          at[k++] = 0;
          const tone = tones ? tones[i / 4] : 1;
          at[k++] = r * tone; at[k++] = g * tone; at[k++] = b * tone;
          at[k++] = alpha * from[i + 3];
        }
        corners += n;
      }
    };
    const pane = (pts: Screen[]): Mesh => ({ at: pts.flatMap((p) => [p.x, p.y, p.depth, 1]), sizes: [pts.length] });
    this.drawSheet(width, height, dpr);
    /** The layer with the skin of a surface, if there is one in this frame. */
    let skin = this.sheet ? this.skinLayer : null;
    this.drawNet(panes ? ground : ctx, panes ? null : layer);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    const crowded = this.data.items.length > 200;
    const reduced = lowQuality(); // a slow machine that is moving: skip what is costly
    const light = glow(); // the glows fade away while it lags and fade back after (and are never there in the Manim theme)
    const manim = isManim();
    const widthOf = (thin: boolean, lit: boolean) => (manim ? (lit ? 3.4 : thin ? 1 : 2.6) : lit ? 2.2 : thin ? 0.7 : 1.4);
    const lineWidth = (d: Drawable, lit: boolean) => widthOf(!!d.thin, lit) * (d.size ?? 1);
    // The copies of a kaleidoscope lie over the faces and under the lines of the figure.
    let due = this.copies.length > 0 && !!layer;
    this.spelled = this.copies.length > 0 && !layer;
    const layCopies = () => {
      if (!due) return;
      due = false;
      moreLines();
      this.drawCopies(layer!, now, widthOf);
    };
    // Manim: flat strokes as wide as in 2D, plain dots, TeX lettering, and yellow for what is touched.
    ctx.font = manim ? '16px KaTeX_Main, "Latin Modern Roman", serif' : '11px system-ui, sans-serif';
    // The skin of a surface comes first, all of it, and goes to its WebGL layer.
    const skins: { pts: Screen[]; shades: number[]; alpha: number; fades?: number[] }[] = [];
    const layDown = () => {
      if (!skins.length) return;
      const c = this.pc;
      this.skinLayer!.render(skins, width, height, dpr, (p) => (c.perspective ? 1 / (c.distance + p.depth) : -p.depth));
      skin = this.skinLayer;
      skins.length = 0;
    };
    this.forEachDrawable((d) => {
      if (d.skin && d.shades) {
        if (this.skinLayer === undefined) this.skinLayer = SkinLayer.make();
        if (this.skinLayer) { skins.push({ pts: d.pts, shades: d.shades, fades: d.fades, alpha: d.opacity * d.fade * (d.fades ? 1 : d.dim ?? 1) }); return; }
      }
      layDown();
      if (d.kind !== 'polygon') layCopies();
      const glass = panes && d.kind === 'polygon' && !d.head && (d.ball || d.mesh || d.unseen || (d.paper ? d.fan : !manim && convex(d.pts)));
      if (!glass && (d.kind !== 'line' || (d.dashed && !layer) || d.open)) layLines();
      const strong = d.id !== undefined && (d.id === this.selected || this.marked.has(d.id));
      const lit = strong || (d.id !== undefined && d.id === this.hover);
      // A body that is picked keeps its shades, by which its faces are told, and its edges turn orange.
      const rgb = manim && lit && !(d.kind === 'polygon' && d.bare) ? MANIM_GOLD : hexToRgb(d.color) ?? (manim ? MANIM_INK : WHITE);
      const shown = d.fade * (d.dim ?? 1);
      ctx.globalAlpha = shown;
      // Round ends would overlap where the stretches of a fading line meet and show as beads.
      ctx.lineCap = shown < 1 ? 'butt' : 'round';
      if (d.kind === 'polygon' && d.unseen) return; // a sphere's facet in the Manim theme: its disc is drawn instead
      if (d.skin) {
        // A surface's skin: small grey faces, each cut into triangles filled with the linear gradient that runs through
        // the shades of its corners, so the light changes smoothly across the surface (Gouraud shading). A solid skin's
        // triangles are grown by half a pixel so no seam shows between them.
        const solid = d.opacity >= .9;
        if (!solid) ctx.globalAlpha = shown * d.opacity;
        const L = d.shades, P = d.pts;
        if (!L) {
          ctx.beginPath();
          P.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
          ctx.closePath();
          ctx.fillStyle = d.color ?? greyHex(0x44);
          ctx.fill();
          return;
        }
        for (let i = 1; i + 1 < P.length; i++) {
          let a = P[0], b = P[i], e = P[i + 1];
          const la = L[0], lb = L[i], le = L[i + 1];
          const ux = b.x - a.x, uy = b.y - a.y, vx = e.x - a.x, vy = e.y - a.y;
          const det = ux * vy - uy * vx;
          if (Math.abs(det) < 1e-6) continue;
          // The screen gradient of the shade over this triangle.
          const gx = ((lb - la) * vy - (le - la) * uy) / det, gy = (ux * (le - la) - vx * (lb - la)) / det;
          const g2 = gx * gx + gy * gy;
          if (solid) {
            const cx = (a.x + b.x + e.x) / 3, cy = (a.y + b.y + e.y) / 3;
            const grow = (p: Screen): Screen => { const dx = p.x - cx, dy = p.y - cy, l = Math.hypot(dx, dy) || 1; return { x: p.x + dx / l * .6, y: p.y + dy / l * .6, depth: p.depth }; };
            a = grow(a); b = grow(b); e = grow(e);
          }
          ctx.beginPath();
          ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.lineTo(e.x, e.y);
          ctx.closePath();
          if (g2 < 1e-12) {
            ctx.fillStyle = greyHex(Math.round(30 + 90 * la));
          } else {
            // Where the shade would be 0 and where it would be 1, along its gradient.
            const x0 = P[0].x - gx * la / g2, y0 = P[0].y - gy * la / g2;
            const ramp = ctx.createLinearGradient(x0, y0, x0 + gx / g2, y0 + gy / g2);
            ramp.addColorStop(0, greyHex(30));
            ramp.addColorStop(1, greyHex(120));
            ctx.fillStyle = ramp;
          }
          ctx.fill();
        }
        return;
      }
      if (d.kind === 'polygon' && d.ball) {
        const { x, y, r } = d.ball;
        if (r < .5) return;
        if (!manim) {
          // As strong as the faces of a sphere on its near and its far side together.
          if (glass) { glaze(pane(Array.from({ length: 96 }, (_, i) => ({ x: x + r * Math.cos(i * Math.PI / 48), y: y + r * Math.sin(i * Math.PI / 48), depth: 0 }))), rgb, shown * BALL_GLASS * d.opacity); return; }
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.fillStyle = `rgba(${rgb},${BALL_GLASS * d.opacity})`;
          ctx.fill();
          return;
        }
        if (glass) {
          // In rings: the light spreads from a small disc at the upper left to the outline.
          const { x: left, y: up, size } = HIGHLIGHT, rings = [0, .55, 1].map((t) => Array.from({ length: 65 }, (_, i) => {
            const away = (size + (1 - size) * t) * r, turn = i * Math.PI / 32;
            return { at: [x + left * r * (1 - t) + away * Math.cos(turn), y - up * r * (1 - t) + away * Math.sin(turn), 0, 1], tone: ballTone(t) };
          }));
          const corners = [rings[0].slice(1), ...[1, 2].flatMap((k) => rings[k].slice(1).map((p, i) => [rings[k - 1][i], rings[k][i], p, rings[k - 1][i + 1]]))];
          glaze({ at: corners.flatMap((face) => face.flatMap((p) => p.at)), sizes: corners.map((face) => face.length), tones: corners.flatMap((face) => face.map((p) => p.tone)) }, BODY, shown);
          if (!lit) return;
          moreLines();
          layer!.beginPath();
          layer!.arc(x, y, r, 0, Math.PI * 2);
          layer!.stroke({ rgb: MANIM_GOLD, core: strong ? 3.4 : 2.6, coreAlpha: 1, halo: 0, haloAlpha: 0 }, shown);
          return;
        }
        // Manim: a sphere is a plain grey ball, lit from the upper left.
        const g = ctx.createRadialGradient(x - .38 * r, y - .42 * r, .05 * r, x, y, r);
        g.addColorStop(0, greyHex(0x85));
        g.addColorStop(.55, greyHex(0x44));
        g.addColorStop(1, greyHex(0x1b));
        ctx.beginPath();
        ctx.arc(x, y, r, 0, Math.PI * 2);
        ctx.fillStyle = g;
        ctx.fill();
        // Picked or under the pointer, it keeps its grey and its outline turns orange, like a stroke.
        if (lit) {
          ctx.strokeStyle = `rgb(${MANIM_GOLD})`;
          ctx.lineWidth = strong ? 3.4 : 2.6;
          ctx.stroke();
        }
        return;
      }
      if (glass) {
        glaze(d.mesh ?? pane(d.pts), manim && d.bare && !d.paper && !lit ? BODY : rgb, shown * (manim || d.paper ? d.opacity : Math.min(.28, d.opacity * .5) * (lit ? 1.6 : 1)));
        if (d.mesh || d.bare || d.opacity < .3) return;
        moreLines();
        layer!.beginPath();
        layer!.strength = 1;
        [...d.pts, d.pts[0]].forEach((p, i) => (i === 0 ? layer!.moveTo(p.x, p.y) : layer!.lineTo(p.x, p.y)));
        layer!.stroke({ rgb, core: lit ? 1.8 : 1, coreAlpha: lit ? .85 : Math.min(.35, d.opacity * .9), halo: 0, haloAlpha: 0 }, shown);
        return;
      }
      if (d.kind === 'polygon') {
        ctx.beginPath();
        for (const ring of d.rings ?? [d.pts]) {
          ring.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
          ctx.closePath();
        }
        // A solid face (a vector's head) is filled opaque and needs no outline; the others are translucent glass.
        const solid = d.opacity >= 0.9;
        // The Manim stage fills a flat polygon almost solid, as in 2D.
        ctx.fillStyle = solid ? `rgb(${rgb})` : `rgba(${rgb},${manim ? Math.min(.62, d.opacity) : Math.min(0.28, d.opacity * 0.5) * (lit ? 1.6 : 1)})`;
        ctx.fill();
        // The shaded facets of a Manim solid are stroked in their own grey, so no seam shows between them.
        if (manim && solid && d.bare) { ctx.strokeStyle = ctx.fillStyle; ctx.lineWidth = 1; ctx.stroke(); }
        // Faint faces (a sphere's many facets) get a faint edge; ordinary ones keep theirs.
        if (!solid && !d.bare && d.opacity >= 0.3 && !manim) { // the faint facets of a sphere have no outline: its grid lines carry the shape
          ctx.strokeStyle = `rgba(${rgb},${lit ? .85 : Math.min(.35, d.opacity * .9)})`;
          ctx.lineWidth = lit ? 1.8 : 1;
          ctx.stroke();
        }
      } else if (d.kind === 'line' && layer && !d.open) {
        moreLines();
        layer.beginPath();
        for (const { pts, dim, phase } of d.strands ?? [{ pts: d.pts, dim: d.dim ?? 1, phase: d.dashPhase }]) {
          layer.strength = dim;
          pts.forEach((p, i) => (i === 0 ? layer.moveTo(p.x, p.y, phase) : layer.lineTo(p.x, p.y)));
        }
        layer.stroke({
          dash: d.dashed ? d.dashes ?? DASHES : undefined, rgb, core: lineWidth(d, lit), coreAlpha: Math.max(.05, d.opacity), halo: lit ? 9 : 6 * (d.size ?? 1),
          haloAlpha: (!crowded || lit) && light > .01 && !d.dashed && !(d.thin && !lit) ? (lit ? .3 : .12) * Math.max(.2, d.opacity) * light : 0,
        }, d.fade);
      } else if (d.kind === 'line') {
        ctx.beginPath();
        for (const { pts } of d.strands ?? [d]) pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
        // Ends with no real end (unbounded, or cut at the camera) dissolve over their last stretch.
        const ink = (alpha: number): string | CanvasGradient => {
          if (!d.open || d.pts.length !== 2 || (!d.open[0] && !d.open[1])) return `rgba(${rgb},${alpha})`;
          const [a, b] = d.pts;
          const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
          const reach = Math.min(0.5, 220 / len);
          const g = ctx.createLinearGradient(a.x, a.y, b.x, b.y);
          g.addColorStop(0, `rgba(${rgb},${d.open[0] ? 0 : alpha})`);
          if (d.open[0]) g.addColorStop(reach, `rgba(${rgb},${alpha})`);
          if (d.open[1]) g.addColorStop(1 - reach, `rgba(${rgb},${alpha})`);
          g.addColorStop(1, `rgba(${rgb},${d.open[1] ? 0 : alpha})`);
          return g;
        };
        if (d.dashed) { ctx.setLineDash(d.dashes ?? DASHES); ctx.lineDashOffset = d.dashPhase ?? 0; }
        if ((!crowded || lit) && light > .01 && !d.dashed && !(d.thin && !lit)) {
          ctx.strokeStyle = ink((lit ? .3 : .12) * Math.max(.2, d.opacity) * light);
          ctx.lineWidth = lit ? 9 : 6 * (d.size ?? 1);
          ctx.stroke();
        }
        ctx.strokeStyle = ink(Math.max(.05, d.opacity));
        ctx.lineWidth = lineWidth(d, lit);
        ctx.stroke();
        if (d.dashed) { ctx.setLineDash([]); ctx.lineDashOffset = 0; }
      } else {
        const p = d.pts[0];
        if (d.textOnly) {
          // A measurement or a text: only its words, standing where the engine put them.
          ctx.globalAlpha = shown;
          ctx.fillStyle = `rgba(${rgb},${.95 * Math.min(1, d.opacity)})`;
          const px = manim ? 16 : 11, laid = d.label?.includes('$') ? laidText(d.id!, d.label, ctx.font, px, 17, manim ? px : px * BESIDE_SANS) : null;
          if (laid) { if (laid.ready) paint(ctx, laid, p.x - laid.w / 2, p.y - laid.h / 2, ctx.font); return; }
          ctx.textAlign = 'center';
          // The line that is measured may run behind them; it is not to be seen between two words either.
          ctx.strokeStyle = `rgba(${behind(manim ? '17,17,17' : '6,9,15')},.85)`;
          ctx.lineWidth = manim ? 9 : 7;
          (d.label ?? '').split('\n').forEach((line, row, all) => {
            const y = p.y + (row - (all.length - 1) / 2) * 17;
            ctx.strokeText(line, p.x, y);
            ctx.fillText(line, p.x, y);
          });
          ctx.textAlign = 'start';
          return;
        }
        if (d.id !== undefined && d.id === this.ring.id) this.ringed = p;
        const size = (lit ? 40 : 26) * (d.size ?? 1);
        ctx.globalAlpha = shown * Math.min(1, Math.max(0, d.opacity));
        if (light > .01 && (lit || d.label != null || !this.finite)) {
          ctx.globalAlpha = shown * Math.min(1, Math.max(0, d.opacity)) * light * (d.size === undefined ? 1 : .45);
          ctx.drawImage(this.halo(rgb), p.x - size / 2, p.y - size / 2, size, size);
        }
        ctx.globalAlpha = shown;
        ctx.beginPath();
        ctx.arc(p.x, p.y, (d.hollow ? .75 : d.size ?? 1) * (manim ? (strong ? 6.4 : 5.5) : strong ? 4.2 : 3.1) * (0.4 + 0.6 * Math.min(1, d.opacity)), 0, Math.PI * 2);
        ctx.fillStyle = `rgba(${d.hollow ? behind(manim ? '17,17,17' : '6,9,15') : rgb},${Math.min(1, d.opacity)})`;
        ctx.fill();
        if (d.hollow) {
          ctx.strokeStyle = `rgba(${rgb},${Math.min(1, d.opacity)})`;
          ctx.lineWidth = 1.8;
          ctx.stroke();
        }
        if (d.fade < 1 && !manim) {
          // Like in 2D, a point exhales a ring as it goes.
          ctx.beginPath();
          ctx.arc(p.x, p.y, 6 + 26 * (1 - d.fade), 0, Math.PI * 2);
          ctx.strokeStyle = `rgba(${WHITE},${.5 * d.fade})`;
          ctx.lineWidth = 1;
          ctx.stroke();
        }
        if (lit && !manim) {
          ctx.beginPath();
          ctx.arc(p.x, p.y, 7.5, 0, Math.PI * 2);
          ctx.strokeStyle = `rgba(${WHITE},.8)`;
          ctx.lineWidth = 1;
          ctx.stroke();
        }
        if (d.label) {
          if (manim) {
            // Upright Computer Modern in cream, Greek letters in math italic, as in 2D.
            ctx.fillStyle = `rgba(${MANIM_INK},${.95 * Math.min(1, d.opacity)})`;
            drawTexName(ctx, d.label, p.x + 11, p.y - 11, 17);
            ctx.font = '16px KaTeX_Main, "Latin Modern Roman", serif';
          } else {
            ctx.fillStyle = `rgba(${WHITE},${.7 * Math.min(1, d.opacity)})`;
            ctx.fillText(d.label, p.x + 9, p.y - 9);
          }
        }
      }
    }, true, !reduced || this.hiddenDashed, true); // a technical drawing keeps its dashes while moving: they are what it is for
    layDown();
    layCopies();
    layLines();
    ctx.globalAlpha = 1;
    const naming = this.drawNames(ctx, now), ringing = this.ring.draw(ctx, this.ringed, accent()), laid = this.over?.(ctx, Math.min(50, now - this.overAt)) ?? false;
    this.overAt = now;
    layPanes();
    this.panes = null;
    if (under) layer!.fadeEdges(DISSOLVE);
    skin?.fadeEdges(width, height);
    stack.end([...(skin ? [skin.canvas] : []), ...(under ? [layer!.canvas] : [])]);
    if (naming || ringing || laid || this.turn || this.spin || this.born.size || this.dying.size || moving || table.time !== table.to || glowMoving() || this.meshStep(now) < 1 || (this.net.length && this.netP < 1)) this.kick();
  }

  private lastP = 0;
  private halos = new Map<string, HTMLCanvasElement>();
  /** One soft glow sprite per colour, drawn with drawImage instead of building a gradient per point per frame. */
  private halo(rgb: string): HTMLCanvasElement {
    let sprite = this.halos.get(rgb);
    if (!sprite) {
      sprite = document.createElement('canvas');
      sprite.width = sprite.height = 48;
      const g = sprite.getContext('2d')!;
      const gradient = g.createRadialGradient(24, 24, 0, 24, 24, 24);
      gradient.addColorStop(0, `rgba(${rgb},.55)`);
      gradient.addColorStop(1, `rgba(${rgb},0)`);
      g.fillStyle = gradient;
      g.fillRect(0, 0, 48, 48);
      this.halos.set(rgb, sprite);
    }
    return sprite;
  }

  /** A faint grid on the plane z = 0, so heights read at a glance, `come` of its way there. */
  private drawGround(ctx: CanvasRenderingContext2D, come: number): void {
    // About thirty lines each way, however large the scene; each line dissolves towards both ends.
    const half = Math.max(1, this.room) * 2.4;
    // As in the plane, every other line fades away as the scene grows, until the cells are twice as large.
    const raw = half / 18, step = 2 ** Math.ceil(Math.log2(raw)), finer = step / raw - 1;
    const last = Math.floor(half / step);
    ctx.save();
    ctx.lineWidth = 1;
    ctx.lineCap = 'butt';
    // The Manim floor is faint cream, a little stronger than the faint white floor of Space.
    const manim = isManim();
    const peak = manim ? .16 : .08;
    const ink = manim ? MANIM_INK : WHITE;
    // Every line dissolves towards its ends, and lines far from the middle are fainter. A gradient per line is slow to
    // rasterise, so each line is cut into pieces whose opacity is rounded to one of a few levels, and all the pieces of
    // one level are stroked together: the same dissolve (steps of 1% opacity, invisible) at a handful of strokes per frame.
    const LEVELS = 8;
    const edges = [0, .12, .3, .7, .88, 1];
    const profile = [.2, .6, 1, .6, .2];
    const bands: (Path2D | undefined)[] = [];
    const lay = (alongX: boolean, v: number, from: number, to: number, strength: number) => {
      const band = Math.round(strength * LEVELS);
      if (band <= 0) return;
      const p = this.project(alongX ? { x: from, y: v, z: 0 } : { x: v, y: from, z: 0 }), q = this.project(alongX ? { x: to, y: v, z: 0 } : { x: v, y: to, z: 0 });
      if (!p || !q) return;
      const path = bands[band] ??= new Path2D();
      path.moveTo(p.x, p.y);
      path.lineTo(q.x, q.y);
    };
    for (let i = -last; i <= last; i++) {
      const v = i * step, away = Math.abs(v) / half;
      const level = Math.max(0, 1 - away) * (i % 2 ? finer : 1);
      if (peak * level < .004) continue;
      // Manim draws each line from its middle to both ends, those near the origin first; in Space the floor goes out as a wave.
      const reach = manim ? smooth(Math.max(0, Math.min(1, (come - .55 * away) / .45))) : 1;
      for (const alongX of [false, true]) for (let k = 0; k < profile.length; k++) {
        const [a, b] = [Math.max(-reach, 2 * edges[k] - 1), Math.min(reach, 2 * edges[k + 1] - 1)], n = manim || come >= 1 ? 1 : Math.ceil((b - a) * 16);
        for (let m = 0; b > a && m < n; m++) {
          const [from, to] = [a + (b - a) * m / n, a + (b - a) * (m + 1) / n];
          lay(alongX, v, from * half, to * half, level * profile[k] * (n > 1 ? swell(come, Math.hypot(away, (from + to) / 2) / 1.2) : 1));
        }
      }
    }
    bands.forEach((path, band) => {
      ctx.strokeStyle = `rgba(${ink},${(peak * band) / LEVELS})`;
      ctx.stroke(path!);
    });
    ctx.restore();
  }

  private drawGuide(ctx: CanvasRenderingContext2D): void {
    const g = this.guide;
    if (!g) return;
    ctx.save();
    if (g.kind === 'plane') {
      // A plane with no visible edge: dashed grid lines that fade out with distance from the point, so it reads as unbounded.
      const h = this.room * 2.2;
      const n = 14;
      const step = (2 * h) / n;
      const fadeAt = (u: number, v: number) => Math.max(0, 1 - Math.hypot(u, v) / h);
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 5]);
      for (let i = -n / 2; i <= n / 2; i++) {
        for (const alongX of [true, false]) {
          const seg = 8;
          for (let k = 0; k < seg; k++) {
            const t0 = -h + (2 * h * k) / seg, t1 = -h + (2 * h * (k + 1)) / seg;
            const pa = alongX ? [t0, i * step] : [i * step, t0];
            const pb = alongX ? [t1, i * step] : [i * step, t1];
            const alpha = Math.min(fadeAt(pa[0], pa[1]), fadeAt(pb[0], pb[1]));
            if (alpha <= 0.02) continue;
            const p = this.project({ x: g.at.x + pa[0], y: g.at.y + pa[1], z: g.at.z });
            const q = this.project({ x: g.at.x + pb[0], y: g.at.y + pb[1], z: g.at.z });
            if (!p || !q) continue;
            ctx.strokeStyle = `rgba(${legible('150,205,255')},${.5 * alpha * alpha})`;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(q.x, q.y);
            ctx.stroke();
          }
        }
      }
      ctx.setLineDash([]);
      const label = this.project({ x: g.at.x + this.room * 0.5, y: g.at.y + this.room * 0.5, z: g.at.z });
      if (label) {
        ctx.fillStyle = `rgba(${legible('170,215,255')},.85)`;
        ctx.font = '11px system-ui, sans-serif';
        ctx.fillText(`plane z = ${Math.round(g.at.z * 100) / 100}`, label.x, label.y);
      }
    } else {
      const a = this.project({ x: g.at.x, y: g.at.y, z: g.at.z - this.room * 1.4 });
      const b = this.project({ x: g.at.x, y: g.at.y, z: g.at.z + this.room * 1.4 });
      if (a && b) {
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.strokeStyle = `rgba(${legible('255,200,120')},.85)`;
        ctx.lineWidth = 1.6;
        ctx.setLineDash([6, 4]);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = `rgba(${legible('255,215,150')},.95)`;
        ctx.font = '11px system-ui, sans-serif';
        ctx.fillText(`Oz · z = ${Math.round(g.at.z * 100) / 100}`, b.x + 6, b.y + 4);
      }
    }
    ctx.restore();
  }

  private drawAxes(ctx: CanvasRenderingContext2D, grow: number): void {
    const length = this.room * AXES * grow, ink = isManim() ? MANIM_INK : WHITE;
    const origin = this.project({ x: 0, y: 0, z: 0 });
    if (!origin) return;
    const axes: [Vec3, string][] = [[{ x: length, y: 0, z: 0 }, 'x'], [{ x: 0, y: length, z: 0 }, 'y'], [{ x: 0, y: 0, z: length }, 'z']];
    ctx.save();
    ctx.lineWidth = 1;
    ctx.font = '11px system-ui, sans-serif';
    for (const [end, name] of axes) {
      const p = this.project(end);
      if (!p) continue;
      ctx.beginPath();
      ctx.moveTo(origin.x, origin.y);
      ctx.lineTo(p.x, p.y);
      ctx.strokeStyle = `rgba(${ink},${AXIS_ALPHA * grow})`;
      ctx.stroke();
      // From straight above the third one is only a point.
      ctx.fillStyle = `rgba(${ink},${.45 * grow * (name === 'z' ? this.pc.rise : 1)})`;
      ctx.fillText(name, p.x + 4, p.y - 4);
    }
    ctx.restore();
  }
}

/** Which ends of a line dissolve, and nothing when neither does: such a line is drawn on the graphics card with the others. */
function dissolving(ends: [boolean, boolean]): [boolean, boolean] | undefined { return ends[0] || ends[1] ? ends : undefined; }

/** Whether the outline of a face turns one way only, so that it is a fan of triangles about any of its corners. */
function convex(ring: Screen[]): boolean {
  let sign = 0;
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i], b = ring[(i + 1) % ring.length], e = ring[(i + 2) % ring.length];
    const cross = (b.x - a.x) * (e.y - b.y) - (b.y - a.y) * (e.x - b.x);
    if (Math.abs(cross) < 1e-9) continue;
    if (sign === 0) sign = Math.sign(cross); else if (Math.sign(cross) !== sign) return false;
  }
  return true;
}

/** The same of a part of the paper, told in space: seen from its edge it has no shape on the screen. What a fan would add is too small to be seen. */
function fans(ring: Vec3[], n: Vec3): boolean {
  const least = -1e-3 * (n.x * n.x + n.y * n.y + n.z * n.z);
  return ring.every((a, i) => {
    const b = ring[(i + 1) % ring.length], e = ring[(i + 2) % ring.length], u = { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z }, v = { x: e.x - b.x, y: e.y - b.y, z: e.z - b.z };
    return (u.y * v.z - u.z * v.y) * n.x + (u.z * v.x - u.x * v.z) * n.y + (u.x * v.y - u.y * v.x) * n.z >= least;
  });
}

/** The way out of a sphere or a plane given by its faces, at any place on it: between two faces it turns as evenly as the place moves. */
function wayOut(faces: Float64Array): (x: number, y: number, z: number) => Vec3 {
  const rings: Vec3[][] = [];
  let count = 0, k = 0;
  eachCorner(faces, () => {}, () => count++);
  eachCorner(faces, (x, y, z) => { if (k === 1 || k === count) rings[rings.length - 1].push({ x, y, z }); }, () => { if (++k === 1 || k === count) rings.push([]); });
  const [[m, n], [far, turned]] = [rings[0], rings[rings.length - 1]].map((ring) => {
    const n = newell(ring), len = Math.hypot(n.x, n.y, n.z) || 1;
    return [ring.reduce((a, v) => ({ x: a.x + v.x / ring.length, y: a.y + v.y / ring.length, z: a.z + v.z / ring.length }), { x: 0, y: 0, z: 0 }), { x: n.x / len, y: n.y / len, z: n.z / len }];
  });
  const [dx, dy, dz] = [far.x - m.x, far.y - m.y, far.z - m.z];
  const bend = ((turned.x - n.x) * dx + (turned.y - n.y) * dy + (turned.z - n.z) * dz) / (dx * dx + dy * dy + dz * dz || 1);
  return (x, y, z) => ({ x: n.x + bend * (x - m.x), y: n.y + bend * (y - m.y), z: n.z + bend * (z - m.z) });
}

/** Which way round the corners of a face go on the screen, which tells its near side from its far one. */
function turnsLeft(ring: Screen[]): boolean {
  let area = 0;
  for (let i = 0; i < ring.length; i++) { const p = ring[i], q = ring[(i + 1) % ring.length]; area += p.x * q.y - q.x * p.y; }
  return area > 0;
}

/** The faces of a round solid that look the same way are filled as one shape, so that no seams show between them. */
function roundFaces(list: Drawable[]): Drawable[] {
  const merged = new Map<string, Drawable>();
  return list.flatMap((d) => {
    if (!d.turned) return [d];
    const key = `${d.id}|${turnsLeft(d.pts)}`, into = merged.get(key);
    if (into) { into.rings!.push(d.pts); return []; }
    const first = { ...d, rings: [d.pts] };
    merged.set(key, first);
    return [first];
  });
}

function segDistance(px: number, py: number, a: Screen, b: Screen): number {
  const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((px - a.x) * dx + (py - a.y) * dy) / l2));
  return Math.hypot(px - (a.x + dx * t), py - (a.y + dy * t));
}

/** The first `fraction` of a polyline by length. */
/** The first part of a run on the screen; `away` is how far the eye is from the middle, so that the end is as deep as the line is there. */
function truncate(pts: Screen[], fraction: number, away: number): Screen[] {
  if (fraction >= 1) return pts;
  let total = 0;
  for (let i = 1; i < pts.length; i++) total += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
  let left = total * fraction;
  const out = [pts[0]];
  for (let i = 1; i < pts.length && left > 0; i++) {
    const seg = Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
    if (seg <= left) { out.push(pts[i]); left -= seg; continue; }
    const t = left / seg, [a, b] = [pts[i - 1].depth, pts[i].depth], near = (1 - t) / (away + a) + t / (away + b);
    out.push({ x: pts[i - 1].x + (pts[i].x - pts[i - 1].x) * t, y: pts[i - 1].y + (pts[i].y - pts[i - 1].y) * t, depth: away === Infinity ? a + (b - a) * t : 1 / near - away });
    break;
  }
  return out;
}

/** Light-background ink: the item's colour, or near-black when it is white (the dark theme default). */
function ink(color?: string): string {
  return color && /^#[0-9a-f]{6}$/i.test(color) && color.toLowerCase() !== '#ffffff' && !isTone(color) ? arrowOnWhite(color) ?? color : '#111111';
}

const rgbOf = new Map<string, string | null>();
function hexToRgb(hex?: string): string | null {
  if (!hex) return null;
  let rgb = rgbOf.get(hex);
  if (rgb === undefined) {
    rgb = /^#[0-9a-f]{6}$/i.test(hex) ? `${parseInt(hex.slice(1, 3), 16)},${parseInt(hex.slice(3, 5), 16)},${parseInt(hex.slice(5, 7), 16)}` : null;
    if (rgbOf.size < 256) rgbOf.set(hex, rgb); // colours are few; the cap only guards against a stream of distinct ones
  }
  return rgb;
}
