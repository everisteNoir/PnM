/**
 * The copies a kaleidoscope makes of the figure, drawn by WebGL. The curves of the figure are sent once, in the
 * coordinates of the document, and the graphics card moves them to every copy: a copy costs one matrix, however much
 * there is to draw. The matrices come from the engine (see `symmetry.rs` in `pnm-core`).
 */
import type { CurveStroke } from './glLayer';

/** Numbers of one copy as the engine sends them: 9 of its matrix, its size in pixels, how far away it is, and whether it is a mirror image. */
export const COPY_NUMBERS = 12;

/** The kaleidoscope of the document as it is drawn just now. */
export interface Kaleidoscope {
  /** The sign of the curvature. */
  k: number;
  /** The three mirrors of the first tile and a point inside it. */
  tile: ArrayLike<number>;
  /** The size in pixels below which there are none, and then the numbers of each, the largest first. */
  copies: Float32Array;
  /** The curves of the figure in the document's coordinates, NaN between two runs; a point is a run of one place. */
  runs: ReadonlyMap<number, Float64Array>;
  /** The insides of polygons and sectors as triangles, for the large copies and for the small ones. */
  fills: readonly [ReadonlyMap<number, Float64Array>, ReadonlyMap<number, Float64Array>];
  /** The magnification of the drawing, and the shares of the Klein disk, the half plane and the gnomonic view in it. */
  /** How many times finer than usual the curves are cut, as a power of 2, for a figure that is drawn large. */
  fine: number;
  weights: ArrayLike<number>;
  /** How far from the figure the copies have come while they spread, and how strongly the tiles are painted. */
  front: number;
  tiles: number;
  /** The largest copies as curves on the drawing, for Canvas 2D: no more than so many. */
  plainly: (most: number) => Map<number, Float64Array>;
}

/** Copies smaller than this, in CSS pixels for a unit of the plane, are never drawn; no more than so many are. */
export const LEAST_COPY = 7;
export const MOST_COPIES = 3000;
/** A copy comes in from the size below which there are none up to so many times that. */
const FULL_STRENGTH = 2.6;
/** How wide the edge of the part is that the copies have come to while they spread, in units of the plane. */
export const FRONT_BAND = 1.2;
/** Copies of this size and more are drawn with strokes of full width. */
const FULL_WIDTH = 110;
/** The finest pieces are drawn in copies down to this size; each quarter of it takes every other point away. */
export const FINEST = 90;
const LEVELS = 7;
const DECKS_WIDE = 512;

const PLACE = `
uniform sampler2D decks; uniform int first; uniform int count; uniform float k;
uniform vec4 frame; uniform vec3 share; uniform vec2 size; uniform vec4 fades;
vec4 rowA, rowB, rowC;
void take(int i) {
  ivec2 at = ivec2(i % ${DECKS_WIDE} * 3, i / ${DECKS_WIDE});
  rowA = texelFetch(decks, at, 0); rowB = texelFetch(decks, at + ivec2(1, 0), 0); rowC = texelFetch(decks, at + ivec2(2, 0), 0);
}
// How strong a copy is: gone where it is too small to see, and not yet there where the spreading has not come to it.
float strength() { return smoothstep(fades.x, fades.y, rowA.w) * (1.0 - smoothstep(fades.z - fades.w, fades.z, rowB.w)); }
vec2 place(vec2 p) {
  float r = k * dot(p, p);
  vec3 x = vec3(2.0 * p, 1.0 - r);
  vec2 q = vec2(dot(rowA.xyz, x), dot(rowB.xyz, x)) / (dot(rowC.xyz, x) + 1.0 + r);
  if (share.z > 0.0) {
    float below = 2.0 - share.z - share.z * dot(q, q);
    q = below > 1e-3 ? q * 2.0 / below : vec2(1e9);
  } else {
    q += q * ((1.0 - dot(q, q)) / (1.0 + dot(q, q))) * share.x;
    if (share.y > 0.0) {
      // (a z + b) / (c z + 1), the disk opened into the half plane.
      vec2 up = vec2((1.0 - share.y) * q.x - share.y * q.y, (1.0 - share.y) * q.y + share.y * q.x + share.y);
      vec2 down = vec2(1.0 - share.y * q.x, -share.y * q.y);
      q = vec2(dot(up, down), up.y * down.x - up.x * down.y) / dot(down, down);
    }
  }
  return frame.xy + vec2(q.x, -q.y) * frame.z;
}
bool far(vec2 p) { return !(abs(p.x) < 1e6 && abs(p.y) < 1e6); }
vec4 onScreen(vec2 p) { return vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0); }
const vec4 NOWHERE = vec4(2.0, 2.0, 2.0, 1.0);
float width() { return min(1.0, sqrt(rowA.w / ${FULL_WIDTH.toFixed(1)} / frame.w)); }
`;
/** The tiles and their mirrors, pixel by pixel: the place under a pixel is brought into the first tile, mirror by mirror. */
const TILE_VERTEX = `#version 300 es
in vec2 corner;
void main() { gl_Position = vec4(corner, 0.0, 1.0); }`;
const TILE_FRAGMENT = `#version 300 es
precision highp float;
uniform float k; uniform vec4 frame; uniform vec3 share; uniform vec2 size; uniform vec2 front;
uniform vec3 tile[4]; uniform vec3 ink; uniform vec3 light; uniform vec4 look;
out vec4 result;
// What \`place\` of the copies does, backwards.
vec2 back(vec2 q) {
  float s = share.z, r = length(q);
  if (s > 0.0) return r > 0.0 ? q * ((sqrt(1.0 + s * r * r * (2.0 - s)) - 1.0) / (s * r * r)) : q;
  if (share.y > 0.0) {
    vec2 up = q - vec2(0.0, share.y), down = vec2(1.0 - share.y + share.y * q.x, share.y + share.y * q.y);
    q = vec2(dot(up, down), up.y * down.x - up.x * down.y) / dot(down, down);
  } else if (share.x > .999) q = r < 1.0 ? q / (1.0 + sqrt(1.0 - r * r)) : vec2(2.0);
  else if (share.x > 0.0 && r > 0.0) {
    float t = r;
    for (int i = 0; i < 8; i++) {
      float w = 1.0 + t * t, f = t + share.x * t * (1.0 - t * t) / w - r;
      t = clamp(t - f / (1.0 + share.x * (1.0 - 4.0 * t * t - t * t * t * t) / (w * w)), 0.0, 1.0);
    }
    q *= r < 1.0 ? t / r : 2.0;
  }
  return q;
}
void main() {
  vec2 q = (vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) - frame.xy) / frame.z, p = back(vec2(q.x, -q.y));
  float grain = .7071 * length(vec4(dFdx(p), dFdy(p))), r = k * dot(p, p), n = 1.0 + r;
  result = vec4(0.0);
  // How many pixels a unit of the plane is long here.
  float unit = (k == 0.0 ? 1.0 : .5 * n) / max(grain, 1e-9) / frame.w;
  float strong = smoothstep(look.w, look.w * 3.0, unit);
  if (n <= 0.0 || strong <= 0.0) return;
  vec3 x = vec3(2.0 * p, 1.0 - r) / n, m = tile[3];
  float flat_ = k * dot(x.xy, m.xy) + x.z * m.z;
  float away = k < 0.0 ? acosh(max(1.0, flat_)) : k > 0.0 ? acos(clamp(flat_, -1.0, 1.0)) : .5 * distance(x.xy, m.xy);
  strong *= 1.0 - smoothstep(front.x - front.y, front.x, away);
  if (strong <= 0.0) return;
  int turns = 0;
  for (int i = 0; i < 90; i++) {
    int from = turns;
    for (int j = 0; j < 3; j++) {
      float d = dot(tile[j], x);
      if (d < 0.0) { x -= 2.0 * d * vec3(tile[j].xy, k * tile[j].z); turns++; }
    }
    if (turns == from) break;
  }
  float near = min(dot(tile[0], x), min(dot(tile[1], x), dot(tile[2], x))) * (k == 0.0 ? .5 : 1.0) * unit;
  bool first = turns == 0;
  float line = 1.0 - smoothstep(first ? .7 : .35, first ? 1.7 : 1.25, near);
  // Every other tile is tinted, the first one, where the figure belongs, in the colour of what is chosen.
  float tint = first ? look.z : (turns & 1) == 1 ? look.x : 0.0;
  float a = max(tint, line * (first ? min(1.0, look.y * 2.2) : look.y)) * strong;
  // The edge of what has come so far shines.
  float rim = (away - front.x + .6 * front.y) / (.1 * front.y), glow = .34 * exp(-rim * rim) * strong;
  result = vec4((first ? light : ink) * a, a) * (1.0 - glow) + vec4(light * glow, glow);
}`;
const LINE_VERTEX = `#version 300 es
in vec2 corner; in vec4 piece; in float before;
uniform vec2 radii;
${PLACE}
out vec2 at; flat out vec4 ends; flat out vec2 thick; flat out float strong; flat out float run;
void main() {
  take(first + gl_InstanceID % count);
  vec2 a = place(piece.xy), b = place(piece.zw);
  strong = strength(); thick = radii * width(); ends = vec4(a, b); run = before * rowA.w; at = a;
  gl_Position = NOWHERE;
  if (strong <= 0.0 || far(a) || far(b)) return;
  float reach = max(thick.x, thick.y) + 1.0, l = distance(a, b);
  if (any(lessThan(max(a, b), vec2(-reach))) || any(greaterThan(min(a, b), size + reach))) return;
  vec2 u = l > 1e-6 ? (b - a) / l : vec2(1.0, 0.0);
  at = mix(a, b, corner.x * .5 + .5) + (u * corner.x + vec2(-u.y, u.x) * corner.y) * reach;
  gl_Position = onScreen(at);
}`;
const LINE_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 ends; flat in vec2 thick; flat in float strong; flat in float run;
uniform vec4 dash;
out vec4 cover;
void main() {
  vec2 d = ends.zw - ends.xy, q = at - ends.xy;
  float t = clamp(dot(q, d) / max(dot(d, d), 1e-12), 0.0, 1.0), period = dash.x + dash.y + dash.z + dash.w;
  float on = 1.0;
  if (period > 0.0) {
    float s = mod(run + t * length(d), period);
    on = s < dash.x || (s > dash.x + dash.y && s < period - dash.w) ? 1.0 : 0.0;
  }
  // The halo of a dashed line runs on, fainter, and only its core is broken.
  cover = vec4(clamp(thick + .5 - length(q - d * t), 0.0, 1.0) * strong * vec2(period > 0.0 ? .5 : 1.0, on), 0.0, 1.0);
}`;
const FILL_VERTEX = `#version 300 es
in vec2 corner;
uniform vec4 ink;
${PLACE}
flat out vec4 colour; out float lost;
void main() {
  take(first + gl_InstanceID);
  vec2 p = place(corner);
  float a = ink.a * strength();
  colour = vec4(ink.rgb * a, a);
  // A triangle with a corner at infinity is left out as a whole.
  lost = far(p) ? 1.0 : 0.0;
  gl_Position = a <= 0.0 ? NOWHERE : onScreen(far(p) ? vec2(0.0) : p);
}`;
const FILL_FRAGMENT = `#version 300 es
precision mediump float;
flat in vec4 colour; in float lost; out vec4 result;
void main() { if (lost > 0.0) discard; result = colour; }`;
const DOT_VERTEX = `#version 300 es
in vec2 corner; in vec4 piece; in float before;
uniform vec4 ink; uniform float glow;
${PLACE}
out vec2 at; flat out vec3 look; flat out vec4 colour;
void main() {
  // piece: the place, the radius of the disc, how strong it is.
  take(first + gl_InstanceID % count);
  vec2 p = place(piece.xy);
  float w = width(), strong = strength() * piece.w * smoothstep(12.0, 40.0, rowA.w / frame.w);
  look = vec3(piece.z * w * w, piece.z * w * w * 4.6, glow); colour = vec4(ink.rgb, strong);
  at = corner * (look.y + 1.0);
  gl_Position = strong <= 0.0 || far(p) ? NOWHERE : onScreen(p + at);
}`;
export const DOT_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec3 look; flat in vec4 colour;
out vec4 result;
void main() {
  float away = length(at), t = away / look.y;
  float halo = look.z * (t < .25 ? mix(1.0, .35, t * 4.0) : max(0.0, .35 * (1.0 - t) / .75)), disc = clamp(look.x + .5 - away, 0.0, 1.0);
  float a = (disc + halo * (1.0 - disc)) * colour.a;
  result = vec4(colour.rgb * a, a);
}`;

export interface Made { program: WebGLProgram; at: (name: string) => WebGLUniformLocation | null }
/** Has the graphics card make the programs of these pairs of shaders, with their inputs in the order named, and gives what waits for
 * them: null when one of them cannot be. */
export function compiled(gl: WebGL2RenderingContext, sources: readonly (readonly [string, string])[], inputs: readonly string[]): () => Made[] | null {
  const programs = sources.map(([vertex, fragment]) => {
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    inputs.forEach((name, i) => gl.bindAttribLocation(program, i, name));
    gl.linkProgram(program);
    return program;
  });
  return () => {
    if (programs.some((program) => !gl.getProgramParameter(program, gl.LINK_STATUS))) return null;
    return programs.map((program) => {
      const known = new Map<string, WebGLUniformLocation | null>();
      return { program, at: (name) => { if (!known.has(name)) known.set(name, gl.getUniformLocation(program, name)); return known.get(name)!; } };
    });
  };
}

/** The programs and buffers for the copies, on the context of a curve layer. */
export class CopyPainter {
  private readonly line: Made;
  private readonly fillProgram: Made;
  private readonly dotProgram: Made;
  private readonly tileProgram: Made;
  private readonly whole: WebGLVertexArrayObject;
  private readonly instanced: WebGLVertexArrayObject;
  private readonly plain: WebGLVertexArrayObject;
  private readonly pieces: WebGLBuffer;
  private readonly corners: WebGLBuffer;
  private readonly texture: WebGLTexture;
  private sent: Float32Array | null = null;
  /** Where the copies of each level of detail begin; they are ordered by size. */
  private levels: number[] = [];
  private now: Kaleidoscope | null = null;
  private frame: [number, number, number, number] = [0, 0, 1, 1];

  private constructor(private readonly gl: WebGL2RenderingContext, programs: Made[]) {
    [this.line, this.fillProgram, this.dotProgram, this.tileProgram] = programs;
    const square = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, square);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    this.pieces = gl.createBuffer();
    this.corners = gl.createBuffer();
    this.instanced = gl.createVertexArray();
    this.whole = gl.createVertexArray();
    for (const array of [this.whole, this.instanced]) {
      gl.bindVertexArray(array);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    }
    this.plain = gl.createVertexArray();
    gl.bindVertexArray(this.plain);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    this.texture = gl.createTexture();
  }

  /** Begins to make it; what is given waits for it, and is null where the graphics card cannot take the matrices as a picture of
   * floating-point numbers. */
  static make(gl: WebGL2RenderingContext): () => CopyPainter | null {
    const ready = compiled(gl, [[LINE_VERTEX, LINE_FRAGMENT], [FILL_VERTEX, FILL_FRAGMENT], [DOT_VERTEX, DOT_FRAGMENT], [TILE_VERTEX, TILE_FRAGMENT]], ['corner', 'piece', 'before']);
    return () => { const made = ready(); return made && new CopyPainter(gl, made); };
  }

  /** Takes the kaleidoscope of this frame; the origin of the plane is at `(cx, cy)`, and a unit is `scale` pixels long. */
  begin(now: Kaleidoscope, cx: number, cy: number, scale: number, dpr: number): void {
    const { gl } = this;
    this.now = now;
    this.frame = [cx * dpr, cy * dpr, scale * now.weights[0] * dpr, dpr];
    if (this.sent === now.copies) return;
    this.sent = now.copies;
    const count = (now.copies.length - 1) / COPY_NUMBERS, rows = Math.max(1, Math.ceil(count / DECKS_WIDE));
    const data = new Float32Array(rows * DECKS_WIDE * 12);
    this.levels = [0];
    for (let i = 0; i < count; i++) {
      const from = 1 + i * COPY_NUMBERS, to = i * 12, size = now.copies[from + 9];
      for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) data[to + 4 * r + c] = now.copies[from + 3 * r + c];
      data[to + 3] = size * dpr; data[to + 7] = now.copies[from + 10];
      const level = Math.min(LEVELS - 1, Math.max(0, now.fine + Math.ceil(Math.log(FINEST / size) / Math.log(4))));
      while (this.levels.length <= level) this.levels.push(i);
    }
    while (this.levels.length <= LEVELS) this.levels.push(count);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, DECKS_WIDE * 3, rows, 0, gl.RGBA, gl.FLOAT, data);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  }

  get count(): number { return this.levels[LEVELS] ?? 0; }

  private use(made: Made): void {
    const { gl, now, frame } = this, dpr = frame[3];
    gl.useProgram(made.program);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    gl.uniform1f(made.at('k'), now!.k);
    gl.uniform4f(made.at('frame'), ...frame);
    gl.uniform3f(made.at('share'), now!.weights[1], now!.weights[2], now!.weights[3]);
    gl.uniform2f(made.at('size'), gl.drawingBufferWidth, gl.drawingBufferHeight);
    const least = now!.copies[0] * dpr;
    gl.uniform4f(made.at('fades'), least, least * FULL_STRENGTH, now!.front, FRONT_BAND);
  }

  /** Instances for the copies `from` to `to`: `data` holds 5 numbers for each piece. */
  private instances(made: Made, data: Float32Array, from: number, to: number): void {
    const { gl } = this, copies = to - from, pieces = data.length / 5;
    if (copies <= 0 || !pieces) return;
    gl.bindVertexArray(this.instanced);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.pieces);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
    for (const [index, size, offset] of [[1, 4, 0], [2, 1, 16]]) {
      gl.enableVertexAttribArray(index);
      gl.vertexAttribPointer(index, size, gl.FLOAT, false, 20, offset);
      // Each piece serves every copy before the next one comes.
      gl.vertexAttribDivisor(index, copies);
    }
    gl.uniform1i(made.at('first'), from);
    gl.uniform1i(made.at('count'), copies);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, pieces * copies);
  }

  /** The tiles, every other one tinted, and the mirrors between them; the first in the colour `light`. */
  tiles(ink: readonly number[], light: readonly number[], look: { tint: number; line: number; first: number }): void {
    const { gl, now } = this, made = this.tileProgram, strong = now!.tiles;
    if (strong <= 0) return;
    this.use(made);
    gl.bindVertexArray(this.whole);
    gl.uniform3fv(made.at('tile'), Float32Array.from(now!.tile));
    gl.uniform3f(made.at('ink'), ink[0], ink[1], ink[2]);
    gl.uniform3f(made.at('light'), light[0], light[1], light[2]);
    gl.uniform2f(made.at('front'), now!.front, FRONT_BAND);
    gl.uniform4f(made.at('look'), look.tint * strong, look.line * strong, look.first * strong, 6);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  /** The curves `of` in every copy, as coverage of the stroke `style`; see `CurveLayer.stroke`. */
  lines(of: { id: number; part: number }[], style: CurveStroke): void {
    const { gl, frame } = this, dpr = frame[3], made = this.line, dash = style.dash ?? [];
    this.use(made);
    gl.uniform2f(made.at('radii'), style.haloAlpha > 0 ? style.halo / 2 * dpr : 0, style.core / 2 * dpr);
    gl.uniform4f(made.at('dash'), (dash[0] ?? 0) * dpr, (dash[1] ?? 0) * dpr, (dash[2] ?? 0) * dpr, (dash[3] ?? 0) * dpr);
    for (let level = 0; level < LEVELS; level++) {
      const from = this.levels[level], to = this.levels[level + 1];
      if (to > from) this.instances(made, this.cut(of, 2 ** level), from, to);
    }
  }

  /** The pieces of some curves, every `skip` points one, each as far as its `part` from 0 to 1. */
  private cut(of: { id: number; part: number }[], skip: number): Float32Array {
    const out: number[] = [], { k } = this.now!;
    for (const { id, part } of of) {
      const run = this.now!.runs.get(id);
      if (!run || part <= 0) continue;
      const last = Math.floor((run.length / 2 - 1) * Math.min(1, part));
      let from = 0, before = 0;
      for (let i = 1; i <= last; i++) {
        if (Number.isNaN(run[2 * i])) { from = i + 1; before = 0; i = from; continue; }
        if ((i - from) % skip && i < last && !Number.isNaN(run[2 * i + 2])) continue;
        const x0 = run[2 * from], y0 = run[2 * from + 1], x1 = run[2 * i], y1 = run[2 * i + 1];
        out.push(x0, y0, x1, y1, before);
        before += Math.hypot(x1 - x0, y1 - y0) * (k ? 2 / Math.max(1e-3, 1 + k * (x0 * x0 + y0 * y0)) : 1);
        from = i;
      }
    }
    return new Float32Array(out);
  }

  /** The inside of a polygon or a sector in every copy. */
  fill(id: number, rgb: readonly number[], alpha: number): void {
    const { gl } = this, made = this.fillProgram, fine = this.levels[1 + this.now!.fine];
    if (!this.count) return;
    this.use(made);
    gl.bindVertexArray(this.plain);
    gl.uniform4f(made.at('ink'), rgb[0], rgb[1], rgb[2], alpha);
    this.now!.fills.forEach((fills, small) => {
      const triangles = fills.get(id), from = small ? fine : 0, to = small ? this.count : fine;
      if (!triangles?.length || to <= from) return;
      gl.bindBuffer(gl.ARRAY_BUFFER, this.corners);
      gl.bufferData(gl.ARRAY_BUFFER, Float32Array.from(triangles), gl.STREAM_DRAW);
      gl.uniform1i(made.at('first'), from);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, triangles.length / 2, to - from);
    });
  }

  /** Points of one colour in every copy that is large enough: for each its number, radius and strength. */
  dots(of: { id: number; radius: number; alpha: number }[], rgb: readonly number[], glow: number): void {
    const { gl, frame } = this, made = this.dotProgram, out: number[] = [];
    for (const { id, radius, alpha } of of) {
      const at = this.now!.runs.get(id);
      if (at?.length === 2) out.push(at[0], at[1], radius * frame[3], alpha, 0);
    }
    this.use(made);
    gl.uniform4f(made.at('ink'), rgb[0], rgb[1], rgb[2], 1);
    gl.uniform1f(made.at('glow'), glow);
    this.instances(made, new Float32Array(out), 0, this.count);
  }
}

