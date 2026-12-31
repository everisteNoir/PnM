/**
 * The ordinary curves and the points of the 2D canvas, drawn by WebGL 2 on a canvas of their own that lies under the
 * one with the words (see `Stack`). A wide translucent stroke is what a Canvas 2D frame spends its time on; here each piece of a curve is a
 * small quad that the graphics card fills.
 *
 * All curves of one colour are drawn as one shape, as one Canvas 2D path is: where they cross, their halos do not add
 * up. For that the pieces are first drawn into a texture that keeps the largest coverage (halo in red, core in green),
 * which is then laid down in the colour. Everything else, and every curve where WebGL 2 is not to be had, stays with
 * Canvas 2D.
 */

import { CopyPainter, type Kaleidoscope } from './copies';
import { SpacePainter, type CopyGroup, type SpaceCopies, type SpaceView } from './spaceCopies';

/** The part of a Canvas 2D path that tracing a curve needs, so that a curve can be traced to either. */
export type PathSink = Pick<CanvasRenderingContext2D, 'moveTo' | 'lineTo' | 'arc' | 'closePath'>;

export interface CurveStroke { rgb: string; core: number; coreAlpha: number; halo: number; haloAlpha: number; /** Lengths on and off, in CSS pixels. */ dash?: readonly number[] }

/** A point: a disc in a soft glow, with a thin ring round it when `ring` is not 0. A hollow one is dark inside. */
export interface Dot {
  x: number; y: number; size: number; rgb: string; alpha: number;
  glow: number; glowAlpha: number; ring: number; ringRgb: string; ringAlpha: number; hollow: string | null;
  /** The glow alone, without the disc. */
  bare?: boolean;
}

/** How far, in CSS pixels, a chord may stray from its arc. */
const FLATNESS = 0.05;

/** A wave that a grid comes or goes with: how broad its soft edge is in pixels, how far behind the edge its crest ends, and how much brighter a grid is there. */
export const FRONT_PX = 220, CREST_END = 1.7, CREST = .55;
/** How many of them one path can be under. */
const WAVES = 3;

const PIECE_FLOATS = 6;
const ARC_FLOATS = 8;
/** Past this radius, in device pixels, single precision is too coarse for the exact way, and an arc is cut into pieces; a straight piece this long is cut to the canvas. */
const ARC_LIMIT = 20000;
const DOT_FLOATS = 20;
const LONE_FLOATS = 20;

const parsed = new Map<string, readonly number[]>();
/** `r,g,b` as three numbers from 0 to 1. */
function channels(rgb: string): readonly number[] {
  let c = parsed.get(rgb);
  if (!c) parsed.set(rgb, c = rgb.split(',').map((v) => Number(v) / 255));
  return c;
}

/** How far, along a path, a place is from the nearest dash of the pattern, which runs on from piece to piece (`before` is the length up to this one). */
const NEAREST_DASH = `float nearestDash(float along, float l, float before, vec4 dash, float period) {
  float gap = 1e6, first = floor((before + clamp(along, 0.0, l)) / period) - 1.0;
  for (int i = 0; i < 3; i++) for (int j = 0; j < 2; j++) {
    if (j == 1 && dash.z == 0.0) continue;
    float a = (first + float(i)) * period - before + (j == 0 ? 0.0 : dash.x + dash.y), b = min(a + (j == 0 ? dash.x : dash.z), l);
    a = max(a, 0.0);
    if (a <= b) gap = min(gap, max(0.0, max(a - along, along - b)));
  }
  return gap;
}`;
const PIECE_VERTEX = `#version 300 es
in vec2 corner; in vec4 piece; in vec2 run;
uniform vec2 size; uniform float reach;
out vec2 at; flat out vec4 ends; flat out float before; flat out float strong;
void main() {
  before = run.x; strong = run.y;
  vec2 d = piece.zw - piece.xy;
  float l = length(d);
  vec2 u = l > 1e-6 ? d / l : vec2(1.0, 0.0);
  vec2 p = mix(piece.xy, piece.zw, corner.x * .5 + .5) + (u * corner.x + vec2(-u.y, u.x) * corner.y) * reach;
  at = p; ends = piece;
  gl_Position = vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
}`;
const PIECE_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 ends; flat in float before; flat in float strong;
uniform vec2 radii; uniform vec4 dash, ink; uniform vec3 rim, origin; uniform vec2 waves[${WAVES}];
out vec4 cover;
${NEAREST_DASH}
// origin: where the waves go out from, and how broad their edge is; waves: how far each has come, and whether lines come (1) or go (2) behind it.
float light() {
  float lit = 1.0, away = distance(at, origin.xy);
  for (int i = 0; i < ${WAVES}; i++) {
    if (waves[i].y == 0.0) continue;
    float behind = (waves[i].x - away) / origin.z, come = smoothstep(0.0, 1.0, behind), crest = behind > 0.0 && behind < ${CREST_END} ? sin(3.14159265 * behind / ${CREST_END}) : 0.0;
    lit *= waves[i].y > 1.5 ? 1.0 - come : come + ${CREST} * crest * crest;
  }
  return lit;
}
void main() {
  vec2 d = ends.zw - ends.xy, q = at - ends.xy;
  float away, period = dash.x + dash.y + dash.z + dash.w;
  if (period > 0.0) {
    float l = max(length(d), 1e-6);
    away = length(vec2(nearestDash(dot(q, d) / l, l, before, dash, period), (q.x * d.y - q.y * d.x) / l));
  } else away = length(q - d * clamp(dot(q, d) / max(dot(d, d), 1e-12), 0.0, 1.0));
  float inside = rim.z > 0.0 ? clamp(rim.z + .5 - distance(at, rim.xy), 0.0, 1.0) : 1.0;
  vec2 c = clamp(radii + .5 - away, 0.0, 1.0) * strong * inside * light();
  cover = ink.a > 0.0 ? vec4(ink.rgb, 1.0) * ink.a * c.y : vec4(c, 0.0, 1.0);
}`;
/** An arc is a band of quads along its circle; how near a pixel is to the circle is worked out exactly. */
const ARC_STEPS = 48;
const ARC_VERTEX = `#version 300 es
in vec4 piece; in vec4 look;
uniform vec2 size; uniform float reach;
out vec2 at; flat out vec4 arc; flat out vec2 middle;
void main() {
  // piece: centre, radius; look: the angle it starts at, how far it runs, and the stretch of that to draw.
  float share = float(gl_VertexID / 2) / ${ARC_STEPS}.0, half_ = (look.w - look.z) / ${ARC_STEPS}.0 * .5;
  // The band goes a little past both ends, for the round caps.
  float past = min(reach / max(piece.z, 1e-3), 1.0);
  float a = look.x + mix(look.z - past, look.w + past, share);
  half_ += past / ${ARC_STEPS}.0;
  float r = (gl_VertexID & 1) == 0 ? max(0.0, piece.z - reach) : (piece.z + reach) / cos(min(half_, 1.0));
  at = vec2(cos(a), sin(a)) * r;
  // Half of what is left of the turn, seen from the middle of the arc.
  arc = vec4(piece.z, look.y * .5, 0.0, 0.0); middle = vec2(cos(look.x + look.y * .5), sin(look.x + look.y * .5));
  vec2 p = piece.xy + at;
  gl_Position = vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
}`;
const ARC_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 arc; flat in vec2 middle;
uniform vec2 radii;
out vec4 cover;
void main() {
  // Turned so that the middle of the arc lies along x: both ends are then the same distance from it.
  vec2 q = vec2(dot(at, middle), abs(at.y * middle.x - at.x * middle.y));
  float away = atan(q.y, q.x) <= arc.y ? abs(length(q) - arc.x) : length(q - arc.x * vec2(cos(arc.y), sin(arc.y)));
  cover = vec4(clamp(radii + .5 - away, 0.0, 1.0), 0.0, 1.0);
}`;
/** A stroke of one piece or one arc has nothing to overlap itself with: it is drawn at once, in its own style, and a run of them together. */
const LONE_VERTEX = `#version 300 es
in vec4 piece; in vec4 look; in vec4 ink; in vec4 pen; in vec4 dash;
uniform vec2 size;
out vec2 at; flat out vec4 one; flat out vec4 two; flat out vec4 colour; flat out vec4 widths; flat out vec4 gaps;
void main() {
  // pen: core and halo radii, halo alpha, the length of the path up to here. look.w < 0 marks a piece, else an arc (see above).
  float reach = max(pen.x, pen.y) + 1.0, side = (gl_VertexID & 1) == 0 ? -1.0 : 1.0, share = float(gl_VertexID / 2) / ${ARC_STEPS}.0;
  colour = ink; widths = pen; gaps = dash; one = piece; two = look;
  vec2 p;
  if (look.w < 0.0) {
    vec2 d = piece.zw - piece.xy, u = d / max(length(d), 1e-6);
    p = mix(piece.xy - u * reach, piece.zw + u * reach, share) + vec2(-u.y, u.x) * side * reach;
    at = p - piece.xy;
  } else {
    float past = min(reach / max(piece.z, 1e-3), 1.0), step_ = (look.w - look.z + 2.0 * past) / ${ARC_STEPS}.0;
    float a = look.x + mix(look.z - past, look.w + past, share);
    at = vec2(cos(a), sin(a)) * (side < 0.0 ? max(0.0, piece.z - reach) : (piece.z + reach) / cos(min(step_ * .5, 1.0)));
    p = piece.xy + at;
  }
  gl_Position = vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
}`;
const LONE_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 one; flat in vec4 two; flat in vec4 colour; flat in vec4 widths; flat in vec4 gaps;
out vec4 result;
${NEAREST_DASH}
void main() {
  float along, across, l;
  if (two.w < 0.0) {
    vec2 d = one.zw - one.xy;
    l = max(length(d), 1e-6);
    along = dot(at, d) / l; across = (at.x * d.y - at.y * d.x) / l;
  } else {
    // Along the arc from its own start, whichever way it runs (one.w).
    float mid = two.x + two.y * .5;
    vec2 m = vec2(cos(mid), sin(mid));
    l = one.z * two.y;
    along = l * .5 + one.w * one.z * atan(at.y * m.x - at.x * m.y, dot(at, m)); across = length(at) - one.z;
  }
  float period = gaps.x + gaps.y + gaps.z + gaps.w;
  float away = length(vec2(period > 0.0 ? nearestDash(along, l, widths.w, gaps, period) : max(0.0, max(-along, along - l)), across));
  float core = colour.a * clamp(widths.x + .5 - away, 0.0, 1.0), halo = widths.z * clamp(widths.y + .5 - away, 0.0, 1.0);
  float a = core + halo * (1.0 - core);
  result = vec4(colour.rgb * a, a);
}`;
const DOT_VERTEX = `#version 300 es
in vec2 corner; in vec4 piece; in vec4 look; in vec4 ink; in vec4 ringInk; in vec4 hole;
uniform vec2 size; uniform float dpr;
out vec2 at; flat out vec4 shape; flat out vec4 light; flat out vec4 disc; flat out vec4 ring; flat out vec4 inside;
void main() {
  // piece: centre, disc radius, ring radius; look: glow radius, glow alpha.
  float reach = (max(max(piece.z, piece.w) + 1.0, look.x)) * dpr + 1.0;
  at = corner * reach; shape = piece * dpr; light = vec4(look.x * dpr, look.y, 0.0, dpr);
  disc = ink; ring = ringInk; inside = hole;
  vec2 p = piece.xy * dpr + at;
  gl_Position = vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0);
}`;
const DOT_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 shape; flat in vec4 light; flat in vec4 disc; flat in vec4 ring; flat in vec4 inside;
out vec4 colour;
vec4 below = vec4(0.0);
void over(vec3 rgb, float a) { below = vec4(rgb * a, a) + below * (1.0 - a); }
void main() {
  float away = length(at);
  // The glow falls from 1 to .35 over the first quarter of its radius, and to 0 at the end.
  float t = light.x > 0.0 ? away / light.x : 1.0;
  over(disc.rgb, light.y * (t < .25 ? mix(1.0, .35, t * 4.0) : max(0.0, .35 * (1.0 - t) / .75)));
  float filled = clamp(shape.z + .5 - away, 0.0, 1.0);
  if (inside.a > 0.0) {
    over(inside.rgb, inside.a * filled);
    over(disc.rgb, disc.a * clamp(.9 * light.w + .5 - abs(away - shape.z), 0.0, 1.0));
  } else over(disc.rgb, disc.a * filled);
  if (shape.w > 0.0) over(ring.rgb, ring.a * clamp(.5 * light.w + .5 - abs(away - shape.w), 0.0, 1.0));
  colour = below;
}`;
const LAY_VERTEX = `#version 300 es
in vec2 corner;
void main() { gl_Position = vec4(corner, 0.0, 1.0); }`;
const LAY_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D cover; uniform vec3 rgb; uniform vec2 alphas;
out vec4 colour;
void main() {
  vec2 c = texelFetch(cover, ivec2(gl_FragCoord.xy), 0).rg * alphas;
  float a = c.g + c.r * (1.0 - c.g);
  colour = vec4(rgb * a, a);
}`;

/** Leaves of what is on the layer what `fadeEdges` leaves of a 2D canvas. */
const EDGE_FRAGMENT = `#version 300 es
precision highp float;
uniform vec3 sides;
out vec4 left;
float seen(float away) { float t = min(away / sides.z, 1.0); return t < .35 ? t / .35 * .4 : .4 + (t - .35) / .65 * .6; }
void main() {
  vec2 at = gl_FragCoord.xy, far = sides.xy - at;
  left = vec4(seen(at.x) * seen(at.y) * seen(far.x) * seen(far.y));
}`;

/** One even strength, all over a shape. */
const VEIL_FRAGMENT = `#version 300 es
precision highp float;
uniform float part;
out vec4 colour;
void main() { colour = vec4(0.0, 0.0, 0.0, part); }`;

/** A triangle whose corners go round one way, in pixels from the lower left corner. */
const TRIANGLE_FRAGMENT = `#version 300 es
precision highp float;
uniform vec2 a, b, c; uniform vec4 ink;
out vec4 colour;
float beyond(vec2 p, vec2 q) { vec2 d = q - p, at = gl_FragCoord.xy - p; return (at.x * d.y - at.y * d.x) / length(d); }
void main() { colour = vec4(ink.rgb, 1.0) * ink.a * clamp(.5 - max(max(beyond(a, b), beyond(b, c)), beyond(c, a)), 0.0, 1.0); }`;

export class CurveLayer implements PathSink {
  readonly canvas: HTMLCanvasElement;
  private pieces = new Float32Array(4096);
  private used = 0;
  private uploaded = false;
  private arcs = new Float32Array(ARC_FLOATS * 64);
  private arcCount = 0;
  /** The length of the path before each arc, in case it is dashed. */
  private arcRuns: number[] = [];
  /** The length of the path up to the pen, for dashes, and the box round its pieces. */
  private run = 0;
  /** How strong the straight pieces traced next are, from 0 to 1, within one stroke: a line can fade along its way
   *  without a seam, since where two pieces meet the stronger one counts. */
  strength = 1;
  /** The circle that the straight pieces of the path end at, as its centre and radius; none if the radius is 0. */
  private rim: readonly number[] = [0, 0, 0];
  private origin: readonly number[] = [0, 0, 1];
  private readonly waves = new Float32Array(2 * WAVES);
  /** The part of the canvas that the path is seen in: left, top, right, bottom. */
  private window: readonly number[] = [-Infinity, -Infinity, Infinity, Infinity];
  private box = [Infinity, Infinity, -Infinity, -Infinity];
  private x = 0; private y = 0; private startX = 0; private startY = 0; private open = false;
  private width = 1; private height = 1; private dpr = 1; private margin = 0;
  private sized = false;
  private dots = new Float32Array(DOT_FLOATS * 64);
  private dotCount = 0;
  private lone = new Float32Array(LONE_FLOATS * 64);
  private loneCount = 0;
  private readonly at: (program: WebGLProgram, name: string) => WebGLUniformLocation | null;

  private constructor(
    private readonly gl: WebGL2RenderingContext, private readonly piece: WebGLProgram, private readonly lay: WebGLProgram, private readonly dotProgram: WebGLProgram, private readonly arcProgram: WebGLProgram, private readonly loneProgram: WebGLProgram, private readonly edge: WebGLProgram, private readonly head: WebGLProgram, private readonly veil: WebGLProgram,
    private readonly pieceArray: WebGLVertexArrayObject, private readonly layArray: WebGLVertexArrayObject, private readonly dotArray: WebGLVertexArrayObject, private readonly arcArray: WebGLVertexArrayObject, private readonly loneArray: WebGLVertexArrayObject, private readonly veilArray: WebGLVertexArrayObject,
    private readonly buffer: WebGLBuffer, private readonly dotBuffer: WebGLBuffer, private readonly arcBuffer: WebGLBuffer, private readonly loneBuffer: WebGLBuffer, private readonly veilBuffer: WebGLBuffer, private readonly texture: WebGLTexture, private readonly target: WebGLFramebuffer,
  ) {
    this.canvas = gl.canvas as HTMLCanvasElement;
    const known = new Map<WebGLProgram, Map<string, WebGLUniformLocation | null>>();
    this.at = (program, name) => {
      let names = known.get(program);
      if (!names) known.set(program, names = new Map());
      if (!names.has(name)) names.set(name, gl.getUniformLocation(program, name));
      return names.get(name)!;
    };
  }

  /** A layer, or null where WebGL 2 is not to be had or would run on the processor. `lost` is called when the graphics card drops it. */
  static make(lost: () => void): CurveLayer | null {
    const gl = document.createElement('canvas').getContext('webgl2', { alpha: true, antialias: false, depth: false, premultipliedAlpha: true, preserveDrawingBuffer: true, failIfMajorPerformanceCaveat: true });
    if (!gl) return null;
    const program = (vertex: string, fragment: string): WebGLProgram | null => {
      const made = gl.createProgram();
      for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
        const shader = gl.createShader(type)!;
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        gl.attachShader(made, shader);
      }
      gl.bindAttribLocation(made, 0, 'corner');
      ['piece', vertex === PIECE_VERTEX ? 'run' : 'look', 'ink', vertex === LONE_VERTEX ? 'pen' : 'ringInk', vertex === LONE_VERTEX ? 'dash' : 'hole'].forEach((name, i) => gl.bindAttribLocation(made, i + 1, name));
      gl.linkProgram(made);
      return gl.getProgramParameter(made, gl.LINK_STATUS) ? made : null;
    };
    const piece = program(PIECE_VERTEX, PIECE_FRAGMENT), lay = program(LAY_VERTEX, LAY_FRAGMENT), dot = program(DOT_VERTEX, DOT_FRAGMENT), arc = program(ARC_VERTEX, ARC_FRAGMENT), lone = program(LONE_VERTEX, LONE_FRAGMENT), edge = program(LAY_VERTEX, EDGE_FRAGMENT), head = program(LAY_VERTEX, TRIANGLE_FRAGMENT), veil = program(LAY_VERTEX, VEIL_FRAGMENT);
    if (!piece || !lay || !dot || !arc || !lone || !edge || !head || !veil) return null;
    const corners = gl.createBuffer(), buffer = gl.createBuffer(), dotBuffer = gl.createBuffer(), arcBuffer = gl.createBuffer(), loneBuffer = gl.createBuffer(), veilBuffer = gl.createBuffer(), texture = gl.createTexture(), target = gl.createFramebuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, corners);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const array = (): WebGLVertexArrayObject => {
      const made = gl.createVertexArray();
      gl.bindVertexArray(made);
      gl.bindBuffer(gl.ARRAY_BUFFER, corners);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      return made;
    };
    const layArray = array();
    /** An array of instances made of `count` groups of four numbers. */
    const instances = (made: WebGLVertexArrayObject, from: WebGLBuffer, count: number): WebGLVertexArrayObject => {
      gl.bindVertexArray(made);
      gl.bindBuffer(gl.ARRAY_BUFFER, from);
      for (let i = 1; i <= count; i++) {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, 4, gl.FLOAT, false, count * 16, (i - 1) * 16);
        gl.vertexAttribDivisor(i, 1);
      }
      return made;
    };
    const dotArray = instances(array(), dotBuffer, 5), arcArray = instances(gl.createVertexArray(), arcBuffer, 2), loneArray = instances(gl.createVertexArray(), loneBuffer, 5);
    const veilArray = gl.createVertexArray();
    gl.bindVertexArray(veilArray);
    gl.bindBuffer(gl.ARRAY_BUFFER, veilBuffer);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    const pieceArray = array();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 4, gl.FLOAT, false, PIECE_FLOATS * 4, 0);
    gl.vertexAttribDivisor(1, 1);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 2, gl.FLOAT, false, PIECE_FLOATS * 4, 16);
    gl.vertexAttribDivisor(2, 1);
    gl.canvas.addEventListener('webglcontextlost', lost, { once: true });
    return new CurveLayer(gl, piece, lay, dot, arc, lone, edge, head, veil, pieceArray, layArray, dotArray, arcArray, loneArray, veilArray, buffer, dotBuffer, arcBuffer, loneBuffer, veilBuffer, texture, target);
  }

  get lost(): boolean { return this.gl.isContextLost(); }

  /** Starts a frame: an empty layer of the canvas's size. */
  begin(width: number, height: number, dpr: number): void {
    const { gl, canvas } = this;
    this.width = width; this.height = height; this.dpr = dpr;
    const w = Math.round(width * dpr), h = Math.round(height * dpr);
    if (canvas.width !== w || canvas.height !== h || !this.sized) {
      this.sized = true;
      canvas.width = w; canvas.height = h;
      gl.bindTexture(gl.TEXTURE_2D, this.texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG8, w, h, 0, gl.RG, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.target);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.texture, 0);
    }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    this.margin = 12;
    this.clear();
  }

  /** Empties the layer, so that more can be drawn on it for another copy. */
  clear(): void {
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, null);
    this.gl.clear(this.gl.COLOR_BUFFER_BIT);
    this.dotCount = this.loneCount = 0;
    this.beginPath();
  }

  // --- Tracing: the calls of a Canvas 2D path ---

  beginPath(): void {
    this.used = this.run = this.arcCount = 0;
    this.strength = 1;
    this.rim = [0, 0, 0];
    this.waves.fill(0);
    this.window = [-Infinity, -Infinity, Infinity, Infinity];
    this.arcRuns.length = 0;
    this.open = this.uploaded = false;
    this.box = [Infinity, Infinity, -Infinity, -Infinity];
  }

  /** `run` is how far into its dashes the line begins here. */
  moveTo(x: number, y: number, run = 0): void { this.run = run; this.x = this.startX = x; this.y = this.startY = y; this.open = true; }

  lineTo(x: number, y: number): void {
    if (!this.open) { this.moveTo(x, y); return; }
    const length = Math.hypot(x - this.x, y - this.y);
    if (length < 1e-3) return; // too short to have a direction; the pen waits for the next point
    this.add(this.x, this.y, x, y, this.run);
    this.run += length;
    this.x = x; this.y = y;
  }

  /** Lets the straight pieces of this path be seen only inside a circle. */
  within(cx: number, cy: number, radius: number): void { this.rim = [cx, cy, radius]; }
  /** Lets this path be seen only in a rectangle. */
  inside(left: number, top: number, right: number, bottom: number): void { this.window = [left, top, right, bottom]; }
  /** Waves that go out from a place, each so many pixels far: the straight pieces of this path stand behind them, or `out` in front of them. */
  under(cx: number, cy: number, waves: readonly { reach: number; out: boolean }[]): void {
    this.origin = [cx, cy, FRONT_PX];
    waves.forEach(({ reach, out }, i) => { this.waves[2 * i] = reach * this.dpr; this.waves[2 * i + 1] = out ? 2 : 1; });
  }

  closePath(): void { if (this.open) this.lineTo(this.startX, this.startY); }

  arc(cx: number, cy: number, radius: number, start: number, end: number, anticlockwise = false): void {
    const sweep = end - start, turn = anticlockwise ? -1 : 1, length = Math.min(Math.PI * 2, Math.abs(sweep));
    this.lineTo(cx + Math.cos(start) * radius, cy + Math.sin(start) * radius);
    if (length > 0 && radius > 0) {
      const k = this.dpr;
      if (radius * k > ARC_LIMIT) this.cut(cx, cy, radius, start, turn, length, this.run);
      else if (this.crosses(cx, cy, radius)) {
        if ((this.arcCount + 3) * ARC_FLOATS > this.arcs.length) { const more = new Float32Array(this.arcs.length * 2); more.set(this.arcs); this.arcs = more; }
        const out = this.arcs, box = this.box;
        // Always clockwise on the screen here; a dash still runs from the arc's own start.
        const from = turn > 0 ? start : start - length;
        for (const [first, last] of this.facing(cx, cy, from, 1, length)) {
          let i = this.arcCount++ * ARC_FLOATS;
          out[i++] = cx * k; out[i++] = cy * k; out[i++] = radius * k; out[i++] = turn;
          out[i++] = from; out[i++] = length; out[i++] = first; out[i++] = last;
          this.arcRuns.push(this.run);
        }
        box[0] = Math.min(box[0], cx - radius); box[1] = Math.min(box[1], cy - radius);
        box[2] = Math.max(box[2], cx + radius); box[3] = Math.max(box[3], cy + radius);
      }
    }
    this.run += radius * length;
    this.x = cx + Math.cos(start + turn * length) * radius;
    this.y = cy + Math.sin(start + turn * length) * radius;
  }

  /** Whether any of the circle itself is near the screen, and not only its inside. */
  private crosses(cx: number, cy: number, radius: number): boolean {
    const { width, height, margin } = this;
    const nearX = Math.max(-margin - cx, 0, cx - width - margin), nearY = Math.max(-margin - cy, 0, cy - height - margin);
    const farX = Math.max(cx + margin, width + margin - cx), farY = Math.max(cy + margin, height + margin - cy);
    return Math.hypot(nearX, nearY) <= radius && Math.hypot(farX, farY) >= radius;
  }

  /** Cuts an arc into straight pieces: a very large one, or one that is dashed. */
  private cut(cx: number, cy: number, radius: number, start: number, turn: number, length: number, run: number): void {
    const step = 2 * Math.acos(Math.max(0, 1 - FLATNESS / Math.max(radius, FLATNESS)));
    const count = Math.max(1, Math.ceil(length / step));
    const point = (k: number): [number, number] => { const a = start + turn * length * k / count; return [cx + Math.cos(a) * radius, cy + Math.sin(a) * radius]; };
    // From a centre off the screen only the directions towards the screen count: a circle of a million pixels costs no more.
    for (const [from, to] of this.facing(cx, cy, start, turn, length)) {
      const first = Math.max(0, Math.floor(from / length * count)), last = Math.min(count, Math.ceil(to / length * count));
      let [px, py] = point(first);
      for (let k = first + 1; k <= last; k++) { const [qx, qy] = point(k); this.add(px, py, qx, qy, run + radius * length * (k - 1) / count); px = qx; py = qy; }
    }
  }

  /** The stretches of an arc, as angles run from its start, that lie in the directions of the screen. */
  private facing(cx: number, cy: number, start: number, turn: number, length: number): [number, number][] {
    const { width, height, margin } = this;
    if (cx > -margin && cy > -margin && cx < width + margin && cy < height + margin) return [[0, length]];
    const middle = Math.atan2(height / 2 - cy, width / 2 - cx);
    let spread = 0;
    for (const [x, y] of [[-margin, -margin], [width + margin, -margin], [-margin, height + margin], [width + margin, height + margin]]) {
      const off = Math.atan2(y - cy, x - cx) - middle;
      spread = Math.max(spread, Math.abs(Math.atan2(Math.sin(off), Math.cos(off))));
    }
    const full = Math.PI * 2, centre = (((middle - start) * turn) % full + full) % full;
    return [centre - full, centre, centre + full].map((c): [number, number] => [Math.max(0, c - spread), Math.min(length, c + spread)]).filter(([a, b]) => a < b);
  }

  private add(x0: number, y0: number, x1: number, y1: number, run: number): void {
    const { width, height, margin } = this, dx = x1 - x0, dy = y1 - y0;
    if (Math.abs(dx) + Math.abs(dy) > ARC_LIMIT / this.dpr) {
      let from = 0, to = 1;
      for (const [start, way, size] of [[x0, dx, width], [y0, dy, height]]) if (way) {
        const a = (-margin - start) / way, b = (size + margin - start) / way;
        from = Math.max(from, Math.min(a, b));
        to = Math.min(to, Math.max(a, b));
      }
      if (!(from < to)) return;
      run += from * Math.hypot(dx, dy);
      x1 = x0 + dx * to; y1 = y0 + dy * to;
      x0 += dx * from; y0 += dy * from;
    }
    const left = Math.min(x0, x1), right = Math.max(x0, x1), top = Math.min(y0, y1), bottom = Math.max(y0, y1);
    // A piece with an end that is no number is left out too.
    if (!(right >= -margin && bottom >= -margin && left <= width + margin && top <= height + margin)) return;
    if (this.used + PIECE_FLOATS > this.pieces.length) { const more = new Float32Array(this.pieces.length * 2); more.set(this.pieces); this.pieces = more; }
    const k = this.dpr, p = this.pieces, box = this.box;
    p[this.used++] = x0 * k; p[this.used++] = y0 * k; p[this.used++] = x1 * k; p[this.used++] = y1 * k; p[this.used++] = run * k; p[this.used++] = this.strength;
    if (left < box[0]) box[0] = left;
    if (top < box[1]) box[1] = top;
    if (right > box[2]) box[2] = right;
    if (bottom > box[3]) box[3] = bottom;
  }

  /** Strokes the path, over what is on the layer; `alpha` fades the whole stroke. The path stays, as in Canvas 2D.
   *  `ruled`: straight pieces without a halo go right onto the layer, where the stronger counts; that spares filling the whole of the
   *  texture and of the layer. */
  stroke(style: CurveStroke, alpha = 1, ruled = false): void {
    const { gl } = this, dash = style.dash?.length ? style.dash : null;
    if (this.used / PIECE_FLOATS + this.arcCount === 1 && !this.rim[2] && !this.waves[1] && this.window[0] === -Infinity) { this.queue(style, alpha, dash); return; }
    if (dash && this.arcCount) {
      for (let i = 0, a = this.arcs; i < this.arcCount; i++) {
        const o = i * ARC_FLOATS, turn = a[o + 3], length = a[o + 5];
        // An arc that shows in two stretches is stored twice, but is one arc.
        if (i && this.arcRuns[i] === this.arcRuns[i - 1] && a[o] === a[o - ARC_FLOATS] && a[o + 1] === a[o + 1 - ARC_FLOATS]) continue;
        this.cut(a[o] / this.dpr, a[o + 1] / this.dpr, a[o + 2] / this.dpr, turn > 0 ? a[o + 4] : a[o + 4] + length, turn, length, this.arcRuns[i]);
      }
      this.arcCount = 0;
      this.uploaded = false;
    }
    const count = this.used / PIECE_FLOATS, arcs = this.arcCount;
    if (!count && !arcs) return;
    // What was drawn before this stroke lies under it.
    this.drawDots();
    this.drawLone();
    const halo = style.haloAlpha > 0 ? style.halo / 2 * this.dpr : 0, core = style.core / 2 * this.dpr;
    gl.enable(gl.BLEND);
    // Only the box round the path is touched: many small curves in styles of their own cost no more than they cover.
    const [left, top, right, bottom] = this.box, k = this.dpr, pad = Math.max(halo, core) + 2, high = this.canvas.height;
    const [from, above, to, below] = this.window.map((v) => Math.round(v * k));
    const x = Math.max(0, from, Math.floor(left * k - pad)), y = Math.max(0, high - below, Math.floor(high - bottom * k - pad));
    const w = Math.min(this.canvas.width, to, Math.ceil(right * k + pad)) - x, h = Math.min(high, high - above, Math.ceil(high - top * k + pad)) - y;
    if (w <= 0 || h <= 0) return;
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(x, y, w, h);
    // The largest coverage of any piece, at each pixel.
    gl.bindFramebuffer(gl.FRAMEBUFFER, ruled ? null : this.target);
    if (!ruled) gl.clear(gl.COLOR_BUFFER_BIT);
    if (ruled) {
      gl.blendEquation(gl.FUNC_ADD);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    } else gl.blendEquation(gl.MAX);
    const brush = (program: WebGLProgram, array: WebGLVertexArrayObject, buffer: WebGLBuffer, data: Float32Array): void => {
      gl.useProgram(program);
      gl.bindVertexArray(array);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      if (!this.uploaded) gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
      gl.uniform2f(this.at(program, 'size'), this.canvas.width, this.canvas.height);
      gl.uniform1f(this.at(program, 'reach'), Math.max(halo, core) + 1);
      gl.uniform2f(this.at(program, 'radii'), halo, core);
    };
    if (count) {
      brush(this.piece, this.pieceArray, this.buffer, this.pieces.subarray(0, this.used));
      gl.uniform4f(this.at(this.piece, 'dash'), (dash?.[0] ?? 0) * k, (dash?.[1] ?? 0) * k, (dash?.[2] ?? 0) * k, (dash?.[3] ?? 0) * k);
      const [r, g, b] = channels(style.rgb);
      gl.uniform4f(this.at(this.piece, 'ink'), r, g, b, ruled ? style.coreAlpha * alpha : 0);
      gl.uniform3f(this.at(this.piece, 'rim'), this.rim[0] * k, this.rim[1] * k, this.rim[2] * k);
      gl.uniform3f(this.at(this.piece, 'origin'), this.origin[0] * k, this.origin[1] * k, this.origin[2] * k);
      gl.uniform2fv(this.at(this.piece, 'waves'), this.waves);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
    }
    if (arcs) {
      brush(this.arcProgram, this.arcArray, this.arcBuffer, this.arcs.subarray(0, arcs * ARC_FLOATS));
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 2 * (ARC_STEPS + 1), arcs);
    }
    this.uploaded = true;
    if (!ruled) this.layDown(style, alpha);
    gl.disable(gl.SCISSOR_TEST);
  }

  /** Lays the coverage gathered in the texture down in the colours of a stroke: the core over the halo, both over what is there. */
  private layDown(style: CurveStroke, alpha: number): void {
    const { gl } = this;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.useProgram(this.lay);
    gl.bindVertexArray(this.layArray);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    const [r, g, b] = channels(style.rgb);
    gl.uniform3f(this.at(this.lay, 'rgb'), r, g, b);
    gl.uniform2f(this.at(this.lay, 'alphas'), style.haloAlpha * alpha, style.coreAlpha * alpha);
    gl.blendEquation(gl.FUNC_ADD);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  // --- The copies of a kaleidoscope ---

  private painter: CopyPainter | null | undefined;
  private painterReady: (() => CopyPainter | null) | undefined;
  /** Has the graphics card make the programs for the copies, which takes it a while, before they are needed. */
  prepareCopies(): void { this.painterReady ??= CopyPainter.make(this.gl); }
  /** Takes the copies of this frame; false where the graphics card cannot draw them. */
  beginCopies(now: Kaleidoscope, cx: number, cy: number, scale: number): boolean {
    if (this.painter === undefined) { this.prepareCopies(); this.painter = this.painterReady!(); }
    this.painter?.begin(now, cx, cy, scale, this.dpr);
    return !!this.painter;
  }
  /** Paints the tiles of the kaleidoscope, under everything that is drawn after. */
  tileCopies(ink: string, light: string, look: { tint: number; line: number; first: number }): void { this.onto(); this.painter?.tiles(channels(ink), channels(light), look); }
  /** Strokes some curves of the figure in every copy; `part` is how far each has been drawn. */
  strokeCopies(of: { id: number; part: number }[], style: CurveStroke, alpha: number): void {
    const { gl } = this;
    if (!this.painter?.count) return;
    this.finish();
    gl.enable(gl.BLEND);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.target);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.blendEquation(gl.MAX);
    this.painter.lines(of, style);
    this.layDown(style, alpha);
  }
  /** The insides of polygons and the points of the copies go straight onto the layer. */
  fillCopies(id: number, rgb: string, alpha: number): void { this.onto(); this.painter?.fill(id, channels(rgb), alpha); }
  dotCopies(of: { id: number; radius: number; alpha: number }[], rgb: string, glow: number): void { this.onto(); this.painter?.dots(of, channels(rgb), glow); }
  private space: SpacePainter | null | undefined;
  /** Draws copies in space, each set as strong as it says: `look` gives the stroke of a group, and `dots` the radii of its
   *  points and of their glow and how strong that is. False where the graphics card cannot. */
  drawSpace(sets: readonly { copies: SpaceCopies; groups: readonly CopyGroup[]; strength: number }[], view: SpaceView, look: (group: CopyGroup) => CurveStroke, dots: [number, number, number]): boolean {
    this.space ??= SpacePainter.make(this.gl);
    const { gl, space, dpr } = this;
    if (!space) return false;
    this.finish();
    gl.enable(gl.BLEND);
    space.begin(view, [...new Set(sets.map((set) => set.copies))], dpr);
    for (const points of [false, true]) for (const { copies, groups, strength } of sets) {
      // What looks the same is one stroke.
      const looks = new Map<string, { style: CurveStroke; of: CopyGroup[] }>();
      for (const group of groups) {
        if (group.points !== points) continue;
        const style = look(group), key = points ? style.rgb : JSON.stringify(style), same = looks.get(key);
        if (same) same.of.push(group); else looks.set(key, { style, of: [group] });
      }
      for (const { style, of } of looks.values()) {
        if (points) { this.onto(); space.dots(copies, of, channels(style.rgb), dots[0] * dpr, dots[1] * dpr, dots[2], strength); continue; }
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.target);
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.blendEquation(gl.MAX);
        space.lines(copies, of, style.haloAlpha > 0 ? style.halo / 2 * dpr : 0, style.core / 2 * dpr);
        this.layDown(style, strength);
      }
    }
    return true;
  }
  private onto(): void {
    const { gl } = this;
    this.finish();
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.enable(gl.BLEND);
    gl.blendEquation(gl.FUNC_ADD);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** Puts a stroke of a single piece or arc with those that are drawn together. */
  private queue(style: CurveStroke, alpha: number, dash: readonly number[] | null): void {
    this.drawDots();
    if (this.arcCount === 0) alpha *= this.pieces[5];
    if ((this.loneCount + 1) * LONE_FLOATS > this.lone.length) { const more = new Float32Array(this.lone.length * 2); more.set(this.lone); this.lone = more; }
    const out = this.lone, k = this.dpr, c = channels(style.rgb), arc = this.arcCount === 1;
    let o = this.loneCount++ * LONE_FLOATS;
    const from = arc ? this.arcs : this.pieces;
    for (let i = 0; i < 4; i++) out[o++] = from[i];
    for (let i = 4; i < 8; i++) out[o++] = arc ? from[i] : -1;
    out[o++] = c[0]; out[o++] = c[1]; out[o++] = c[2]; out[o++] = style.coreAlpha * alpha;
    out[o++] = style.core / 2 * k; out[o++] = style.haloAlpha > 0 ? style.halo / 2 * k : 0; out[o++] = style.haloAlpha * alpha;
    out[o++] = arc ? this.arcRuns[0] * k : from[4];
    for (let i = 0; i < 4; i++) out[o++] = (dash?.[i] ?? 0) * k;
  }

  private drawLone(): void {
    if (!this.loneCount) return;
    this.over(this.loneProgram, this.loneArray, this.loneBuffer, this.lone.subarray(0, this.loneCount * LONE_FLOATS));
    this.gl.drawArraysInstanced(this.gl.TRIANGLE_STRIP, 0, 2 * (ARC_STEPS + 1), this.loneCount);
    this.loneCount = 0;
  }

  /** Makes ready to draw instances over what is on the layer. */
  private over(program: WebGLProgram, array: WebGLVertexArrayObject, buffer: WebGLBuffer, data: Float32Array): void {
    const { gl } = this;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.useProgram(program);
    gl.bindVertexArray(array);
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
    gl.uniform2f(this.at(program, 'size'), this.canvas.width, this.canvas.height);
    gl.enable(gl.BLEND);
    gl.blendEquation(gl.FUNC_ADD);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  /** A filled triangle, over what is on the layer. */
  triangle(corners: readonly { x: number; y: number }[], rgb: string, alpha: number): void {
    const { gl, dpr } = this, high = this.canvas.height, program = this.head;
    const at = corners.map(({ x, y }) => [x * dpr, high - y * dpr]), [[ax, ay], [bx, by], [cx, cy]] = at, area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (!area) return;
    if (area < 0) at.reverse();
    const x = Math.floor(Math.min(ax, bx, cx)) - 1, y = Math.floor(Math.min(ay, by, cy)) - 1;
    this.onto();
    gl.useProgram(program);
    gl.bindVertexArray(this.layArray);
    ['a', 'b', 'c'].forEach((name, i) => gl.uniform2f(this.at(program, name), at[i][0], at[i][1]));
    gl.uniform4f(this.at(program, 'ink'), ...(channels(rgb) as [number, number, number]), alpha);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(x, y, Math.ceil(Math.max(ax, bx, cx)) + 1 - x, Math.ceil(Math.max(ay, by, cy)) + 1 - y);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.disable(gl.SCISSOR_TEST);
  }

  /** A soft glow on its own, over what has been stroked so far. */
  glow(x: number, y: number, radius: number, alpha: number, rgb: string): void {
    this.dot({ x, y, size: 0, rgb, alpha: 1, glow: radius, glowAlpha: alpha, ring: 0, ringRgb: rgb, ringAlpha: 0, hollow: null, bare: true });
  }

  dot(d: Dot): void {
    if ((this.dotCount + 1) * DOT_FLOATS > this.dots.length) { const more = new Float32Array(this.dots.length * 2); more.set(this.dots); this.dots = more; }
    const out = this.dots;
    let k = this.dotCount++ * DOT_FLOATS;
    const ink = (rgb: string, a: number): void => { const c = channels(rgb); out[k++] = c[0]; out[k++] = c[1]; out[k++] = c[2]; out[k++] = a; };
    out[k++] = d.x; out[k++] = d.y; out[k++] = d.size; out[k++] = d.ring;
    out[k++] = d.glow; out[k++] = d.glowAlpha * d.alpha; out[k++] = 0; out[k++] = 0;
    ink(d.rgb, d.bare ? 0 : d.alpha);
    ink(d.ringRgb, d.ringAlpha * d.alpha);
    if (d.hollow) { const [rgb, a] = [d.hollow.slice(0, d.hollow.lastIndexOf(',')), Number(d.hollow.slice(d.hollow.lastIndexOf(',') + 1))]; ink(rgb, a * d.alpha); }
    else ink('0,0,0', 0);
  }

  /** Draws the points gathered so far, in their order, over what is on the layer. */
  private drawDots(): void {
    if (!this.dotCount) return;
    this.drawLone();
    this.over(this.dotProgram, this.dotArray, this.dotBuffer, this.dots.subarray(0, this.dotCount * DOT_FLOATS));
    this.gl.uniform1f(this.at(this.dotProgram, 'dpr'), this.dpr);
    this.gl.drawArraysInstanced(this.gl.TRIANGLE_STRIP, 0, 4, this.dotCount);
    this.dotCount = 0;
  }

  /** Takes away `part` of what is on the layer inside a ring, given as x, y, x, y…, whose every place its first one sees. */
  erase(ring: readonly number[], part: number): void {
    const { gl, dpr, canvas: { width, height } } = this, corners = Float32Array.from(ring, (v, i) => (i % 2 ? 1 - v * dpr / height * 2 : v * dpr / width * 2 - 1));
    this.onto();
    gl.blendFunc(gl.ZERO, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(this.veil);
    gl.bindVertexArray(this.veilArray);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.veilBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STREAM_DRAW);
    gl.uniform1f(this.at(this.veil, 'part'), part);
    gl.drawArrays(gl.TRIANGLE_FAN, 0, corners.length / 2);
  }

  /** Draws whatever is still waiting. */
  finish(): void {
    this.drawDots();
    this.drawLone();
  }

  /** Draws one thing of each kind on a small layer: the graphics card makes ready what it is told to run only when it first runs it. */
  rehearse(): void {
    const look: CurveStroke = { rgb: '255,255,255', core: 2, coreAlpha: 1, halo: 6, haloAlpha: .1 };
    this.begin(128, 128, 1);
    this.moveTo(9, 9); this.lineTo(90, 20);
    this.stroke(look);
    this.beginPath();
    this.moveTo(9, 9); this.lineTo(90, 20); this.lineTo(20, 90); this.arc(60, 60, 20, 0, 2);
    this.stroke(look);
    this.glow(60, 60, 20, .5, look.rgb);
    this.triangle([{ x: 9, y: 9 }, { x: 60, y: 9 }, { x: 9, y: 60 }], look.rgb, 1);
    this.erase([9, 9, 60, 9, 60, 60], .5);
    this.fadeEdges(64);
    this.clear();
  }

  /** Dissolves what reaches the borders, once everything is drawn, over `distance` CSS pixels. */
  fadeEdges(distance: number): void {
    const { gl, canvas: { width: w, height: h } } = this, d = Math.min(distance * this.dpr, w / 8, h / 8), band = Math.ceil(d);
    if (d < 8 * this.dpr) return;
    this.finish();
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.useProgram(this.edge);
    gl.bindVertexArray(this.layArray);
    gl.uniform3f(this.at(this.edge, 'sides'), w, h, d);
    gl.enable(gl.BLEND);
    gl.blendEquation(gl.FUNC_ADD);
    gl.blendFunc(gl.ZERO, gl.SRC_ALPHA);
    gl.enable(gl.SCISSOR_TEST);
    for (const [x, y, across, up] of [[0, 0, w, band], [0, h - band, w, band], [0, band, band, h - 2 * band], [w - band, band, band, h - 2 * band]]) {
      gl.scissor(x, y, across, up);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    gl.disable(gl.SCISSOR_TEST);
  }
}
