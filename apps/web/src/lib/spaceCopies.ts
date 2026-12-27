/**
 * The copies of a kaleidoscope on a surface in space. There are tens of thousands of short pieces, too many to turn one by
 * one on every frame: they are sent to the graphics card when the figure changes, and turning the view changes only a few
 * numbers there.
 */

import { compiled, DOT_FRAGMENT, type Made } from './copies';

/** An object in all its copies of about the same size: its ID (0 for the mirrors), that size beside the figure, how strongly
 *  they show, whether they are points, and which places of the buffer are theirs. */
export interface CopyGroup { id: number; size: number; strength: number; points: boolean; from: number; count: number }
/** What the engine gives: the places of all the copies, four numbers each. The fourth is 1 where a curve runs on to a place from the one
 *  before. */
export interface SpaceCopies { groups: CopyGroup[]; places: Float32Array }

export function readCopies(numbers: Float32Array): SpaceCopies {
  const groups: CopyGroup[] = [], n = numbers[0] ?? 0;
  for (let i = 0, from = 0; i < n; i++) {
    const [id, size, strength, points, count] = numbers.subarray(1 + 5 * i, 6 + 5 * i);
    groups.push({ id, size, strength, points: points > 0, from, count });
    from += count;
  }
  return { groups, places: numbers.subarray(1 + 5 * n) };
}

/** The curves and points of a group as runs of places. */
export function runsOf({ places }: SpaceCopies, { from, count, points }: CopyGroup): { x: number; y: number; z: number }[][] {
  const runs: { x: number; y: number; z: number }[][] = [];
  for (let i = 4 * from; i < 4 * (from + count); i += 4) {
    if (points || !places[i + 3]) runs.push([]);
    runs[runs.length - 1].push({ x: places[i], y: places[i + 1], z: places[i + 2] });
  }
  return runs;
}

/** How space is seen, in CSS pixels. */
export interface SpaceView {
  /** The sine and cosine of the turn about the upright axis, and of the tilt. */
  turn: [number, number, number, number];
  /** The middle of the screen, the pixels of a unit and the distance of the eye, 0 when it looks along parallels. */
  view: [number, number, number, number];
  /** Between which distances from the centre (1) or heights (2) all fades, or not at all (0). */
  fade: [number, number, number];
  /** How deep the surface is where it is nearest, for each square of the screen. */
  front: { columns: number; rows: number; depth: Float32Array } | null;
  /** Without it, whether the surface is the unit sphere; and how strongly the far side is seen. */
  sphere: boolean; behind: number;
}

const SPACE = `
uniform vec4 turn; uniform vec4 view; uniform vec3 fade; uniform vec2 size; uniform float dpr;
// The place on the screen, in pixels, and how deep it is.
vec3 shown(vec3 p) {
  vec2 q = vec2(p.x * turn.y + p.y * turn.x, p.y * turn.y - p.x * turn.x);
  float depth = q.y * turn.w - p.z * turn.z, up = q.y * turn.z + p.z * turn.w;
  float s = view.z * (view.w > 0.0 ? view.w / max(view.w + depth, view.w * .01) : 1.0);
  return vec3((view.x + q.x * s) * dpr, (view.y - up * s) * dpr, depth);
}
float seen(vec3 p) { return fade.z == 0.0 ? 1.0 : 1.0 - smoothstep(fade.x, fade.y, fade.z > 1.0 ? p.z : length(p)); }
vec4 onScreen(vec2 p) { return vec4(p.x / size.x * 2.0 - 1.0, 1.0 - p.y / size.y * 2.0, 0.0, 1.0); }`;
const BEHIND = `
uniform sampler2D front; uniform vec4 veil; uniform vec2 screen; uniform float horizon;
float through(float depth, vec2 at) {
  if (veil.z == 1.0) return 1.0 - (1.0 - veil.w) * smoothstep(.06, .22, depth - texelFetch(front, ivec2(at / screen * veil.xy), 0).r);
  return veil.z == 2.0 ? 1.0 - (1.0 - veil.w) * smoothstep(0.0, .3, depth + horizon) : 1.0;
}`;
const LINE_VERTEX = `#version 300 es
in vec2 corner; in vec3 a; in vec4 b;
uniform vec2 radii; uniform vec2 look;
${SPACE}
out vec2 at; flat out vec4 ends; flat out vec2 thick; flat out vec4 deep;
void main() {
  vec3 p = shown(a), q = shown(b.xyz);
  thick = radii * look.x; ends = vec4(p.xy, q.xy); deep = vec4(p.z, q.z, vec2(seen(a), seen(b.xyz)) * look.y * b.w);
  float reach = max(thick.x, thick.y) + 1.0, l = distance(p.xy, q.xy);
  vec2 u = l > 1e-6 ? (q.xy - p.xy) / l : vec2(1.0, 0.0);
  at = mix(p.xy, q.xy, corner.x * .5 + .5) + (u * corner.x + vec2(-u.y, u.x) * corner.y) * reach;
  gl_Position = deep.z + deep.w > 0.0 ? onScreen(at) : vec4(2.0, 2.0, 2.0, 1.0);
}`;
const LINE_FRAGMENT = `#version 300 es
precision highp float;
in vec2 at; flat in vec4 ends; flat in vec2 thick; flat in vec4 deep;
${BEHIND}
out vec4 cover;
void main() {
  vec2 d = ends.zw - ends.xy, q = at - ends.xy;
  float t = clamp(dot(q, d) / max(dot(d, d), 1e-12), 0.0, 1.0);
  cover = vec4(clamp(thick + .5 - length(q - d * t), 0.0, 1.0) * mix(deep.z, deep.w, t) * through(mix(deep.x, deep.y, t), at), 0.0, 1.0);
}`;
const DOT_VERTEX = `#version 300 es
precision highp float;
in vec2 corner; in vec3 a;
uniform vec4 ink; uniform vec3 radii; uniform vec2 part;
${SPACE}
${BEHIND}
out vec2 at; flat out vec3 look; flat out vec4 colour;
void main() {
  vec3 p = shown(a);
  bool on = p.x >= 0.0 && p.y >= 0.0 && p.x < size.x && p.y < size.y;
  float strong = on ? part.y * seen(a) * through(p.z, p.xy) : 0.0;
  look = vec3(radii.xy * part.x, radii.z); colour = vec4(ink.rgb, strong);
  at = corner * (look.y + 1.0);
  gl_Position = strong > 0.0 ? onScreen(p.xy + at) : vec4(2.0, 2.0, 2.0, 1.0);
}`;

export class SpacePainter {
  private readonly array: WebGLVertexArrayObject;
  private readonly map: WebGLTexture;
  /** What each buffer holds: the copies that are seen, and those that fade away. */
  private readonly held = new Map<SpaceCopies, WebGLBuffer>();

  private constructor(private readonly gl: WebGL2RenderingContext, private readonly line: Made, private readonly dot: Made) {
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    this.array = gl.createVertexArray();
    gl.bindVertexArray(this.array);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    for (const i of [1, 2]) { gl.enableVertexAttribArray(i); gl.vertexAttribDivisor(i, 1); }
    this.map = gl.createTexture();
  }

  static make(gl: WebGL2RenderingContext): SpacePainter | null {
    const made = compiled(gl, [[LINE_VERTEX, LINE_FRAGMENT], [DOT_VERTEX, DOT_FRAGMENT]], ['corner', 'a', 'b'])();
    return made && new SpacePainter(gl, made[0], made[1]);
  }

  /** Takes how space is seen on this frame and the copies that are drawn. */
  begin(space: SpaceView, copies: readonly SpaceCopies[], dpr: number): void {
    const { gl } = this, { front } = space;
    const free = [...this.held].filter(([of]) => !copies.includes(of)).map(([of, buffer]) => { this.held.delete(of); return buffer; });
    for (const of of copies) {
      if (this.held.has(of)) continue;
      const buffer = free.pop() ?? gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, of.places, gl.DYNAMIC_DRAW);
      this.held.set(of, buffer);
    }
    for (const buffer of free) gl.deleteBuffer(buffer);
    gl.bindTexture(gl.TEXTURE_2D, this.map);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, front?.columns ?? 1, front?.rows ?? 1, 0, gl.RED, gl.FLOAT, front?.depth ?? new Float32Array(1));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    const width = gl.drawingBufferWidth, height = gl.drawingBufferHeight;
    // The horizon of a sphere lies nearer than its middle, by how near the eye is.
    const nearer = space.sphere && space.view[3] > 0 ? 1 / space.view[3] : 0;
    for (const made of [this.line, this.dot]) {
      gl.useProgram(made.program);
      gl.uniform4f(made.at('turn'), ...space.turn);
      gl.uniform4f(made.at('view'), ...space.view);
      gl.uniform3f(made.at('fade'), ...space.fade);
      gl.uniform2f(made.at('size'), width, height);
      gl.uniform2f(made.at('screen'), width, height);
      gl.uniform1f(made.at('dpr'), dpr);
      gl.uniform1f(made.at('horizon'), nearer);
      gl.uniform4f(made.at('veil'), front?.columns ?? 1, front?.rows ?? 1, front ? 1 : space.sphere ? 2 : 0, space.behind);
    }
  }

  private draw(made: Made, of: SpaceCopies, groups: readonly CopyGroup[], look: string, strength: number): void {
    const { gl } = this;
    gl.bindTexture(gl.TEXTURE_2D, this.map);
    gl.bindVertexArray(this.array);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.held.get(of)!);
    for (const { size, strength: own, points, from, count } of groups) {
      gl.uniform2f(made.at(look), Math.sqrt(size), own * strength);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 16, 16 * from);
      // A piece of a curve goes from each place to the next.
      gl.vertexAttribPointer(2, 4, gl.FLOAT, false, 16, 16 * (points ? from : from + 1));
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, points ? count : count - 1);
    }
  }

  /** Some curves, as coverage of a stroke with these radii of the halo and the core, in pixels. */
  lines(of: SpaceCopies, groups: readonly CopyGroup[], halo: number, core: number): void {
    const { gl, line } = this;
    gl.useProgram(line.program);
    gl.uniform2f(line.at('radii'), halo, core);
    this.draw(line, of, groups, 'look', 1);
  }

  /** Some points of one colour: the radii of the disc and of the glow round it, and how strong that is. */
  dots(of: SpaceCopies, groups: readonly CopyGroup[], rgb: readonly number[], disc: number, reach: number, glow: number, strength: number): void {
    const { gl, dot } = this;
    gl.useProgram(dot.program);
    gl.uniform4f(dot.at('ink'), rgb[0], rgb[1], rgb[2], 1);
    gl.uniform3f(dot.at('radii'), disc, reach, glow);
    this.draw(dot, of, groups, 'part', strength);
  }
}
