import { isTone, MANIM_GOLD, MANIM_INK } from './palette';
import { fadeEdgesWithMask } from './edgeFade';
import { hiddenInTriangle, pieces, type Cover } from './hiddenLines';
import { glow, glowMoving, lowQuality, noteFrame, onLag } from './quality';
import { isManim, smooth as manimSmooth } from './theme';

/** An orbit viewer for the 3D objects of a document (Canvas 2D, no extra dependencies). */

export interface Vec3 { x: number; y: number; z: number; }
export type SpaceItem = {
  /** Live 3D object this was drawn from; imported static geometry has none. */
  id?: number;
  label?: string;
  hidden?: boolean;
  color?: string;
  opacity: number;
  /** 0 is always drawn; a finer layer (1, 2) only when the object is large on screen. */
  detail?: number;
  kind:
    | { type: 'point'; data: { position: Vec3 } }
    | { type: 'label'; data: { position: Vec3 } }
    | { type: 'cone'; data: { tip: Vec3; direction: Vec3 } }
    | { type: 'polyline'; data: { runs: Vec3[][] } }
    | { type: 'polygon'; data: { ring: Vec3[] } };
};
export interface SpaceData { items: SpaceItem[]; }

interface Camera { yaw: number; pitch: number; zoom: number; perspective: boolean; }
/** What is under the pointer on the globe: screen position, the nearest point and curve of the figure, and the plane position of the spot. */
export interface GlobeHit { x: number; y: number; point: number | null; curve: number | null; world: { x: number; y: number } | null }
interface Screen { x: number; y: number; depth: number; }
interface Drawable { kind: 'point' | 'line' | 'polygon'; pts: Screen[]; depth: number; fade: number; open?: [boolean, boolean]; id?: number; color?: string; opacity: number; label?: string; textOnly?: boolean; dashed?: boolean; bare?: boolean; own?: Drawable; dashPhase?: number; thin?: boolean; head?: boolean; dim?: number; }

/** Lets a tool take over pointer input; return true from `down` to keep the viewer from orbiting. */
export interface PointerHandler {
  down?(event: PointerEvent, x: number, y: number): boolean;
  move?(event: PointerEvent, x: number, y: number): void;
  up?(event: PointerEvent, x: number, y: number): void;
}

const BORN_MS = 750;
/** On-screen radius (px) from which each finer grid layer of a sphere fades in; it is fully in 30% further. */
const DETAIL_FROM = [0, 110, 240];
const DIE_MS = 480;
const smooth = (t: number) => t * t * (3 - 2 * t);
/** How objects come and go: Manim's Create (one second) and FadeOut on its own rate in the Manim theme. */
const rate = (t: number) => (isManim() ? manimSmooth(t) : smooth(t));
const bornMs = () => (isManim() ? 1000 : BORN_MS);

export class Viewer3D {
  private ctx: CanvasRenderingContext2D;
  private camera: Camera = { yaw: 0.9, pitch: 0.45, zoom: 1, perspective: true };
  private data: SpaceData = { items: [] };
  private extent = 5;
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
  /** On-screen cue for point dragging: the horizontal plane it slides in, or the vertical axis it moves along. */
  private guide: { kind: 'plane' | 'axis'; at: Vec3 } | null = null;

  constructor(private canvas: HTMLCanvasElement) {
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('Canvas 2D is not available');
    this.ctx = ctx;
    fadeEdgesWithMask(canvas); // what reaches the borders dissolves; the compositor does it, not every frame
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
      e.preventDefault();
      this.zoomBy(Math.exp(-e.deltaY * 0.0012));
    };
    canvas.addEventListener('pointerdown', down);
    canvas.addEventListener('pointermove', move);
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('pointercancel', up);
    canvas.addEventListener('wheel', wheel, { passive: false });
    this.disposers.push(
      () => canvas.removeEventListener('pointerdown', down),
      () => canvas.removeEventListener('pointermove', move),
      () => canvas.removeEventListener('pointerup', up),
      () => canvas.removeEventListener('pointercancel', up),
      () => canvas.removeEventListener('wheel', wheel),
    );
  }

  /** `animate` false (a freshly opened document) shows everything at once; otherwise new objects draw themselves in. */
  setData(data: SpaceData, animate = true): void {
    const before = this.data;
    this.data = data;
    const now = performance.now();
    const live = new Set<number>();
    let far = 1;
    // What has mostly faded past the horizon runs on out of the view and is not fitted.
    const see = (p: Vec3) => { if (this.seen(p.z) >= 0.5) far = Math.max(far, Math.hypot(p.x, p.y, p.z)); };
    for (const item of data.items) {
      if (item.id !== undefined) {
        live.add(item.id);
        if (animate && !this.known.has(item.id)) this.born.set(item.id, now);
      }
      if (item.hidden) continue;
      // Lines and planes reach far beyond the points; fit to the points and finite shapes only.
      if (item.kind.type === 'point' || item.kind.type === 'label') see(item.kind.data.position);
      else if (item.kind.type === 'polygon') item.kind.data.ring.forEach(see);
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
    else if (this.extent < far * 0.99 || this.extent > far * 2.5 || !animate) this.extent = Math.max(far, this.minExtent);
    this.kick();
  }

  /** On a surface that goes on forever, the heights between which it fades out; `null` when all of it is there. */
  horizon: { from: number; to: number } | null = null;
  /** How strongly something at this height shows. */
  private seen(z: number): number {
    const h = this.horizon;
    return !h || z <= h.from ? 1 : z >= h.to ? 0 : smooth((h.to - z) / (h.to - h.from));
  }
  /** A line that runs up past the horizon, cut into stretches of one strength each, finest where it fades. */
  private faded(run: Vec3[], place: (v: Vec3) => Screen | null, fraction: number): { pts: Screen[]; dim: number }[] {
    const STEPS = 12;
    const points: Vec3[] = [run[0]];
    const levels: number[] = [];
    for (let i = 1; i < run.length; i++) {
      const a = run[i - 1], b = run[i];
      const n = Math.max(1, Math.ceil(Math.abs(this.seen(a.z) - this.seen(b.z)) * STEPS));
      for (let k = 1; k <= n; k++) {
        const at = { x: a.x + (b.x - a.x) * k / n, y: a.y + (b.y - a.y) * k / n, z: a.z + (b.z - a.z) * k / n };
        levels.push(Math.round(this.seen((points[points.length - 1].z + at.z) / 2) * STEPS) / STEPS);
        points.push(at);
      }
    }
    const out: { pts: Screen[]; dim: number }[] = [];
    const upto = Math.ceil(levels.length * fraction);
    for (let start = 0, i = 1; i <= upto; i++) {
      if (i < upto && levels[i] === levels[start]) continue;
      if (levels[start] > 0) {
        const pts = points.slice(start, i + 1).map(place);
        if (pts.every((q) => q)) out.push({ pts: pts as Screen[], dim: levels[start] });
      }
      start = i;
    }
    return out;
  }

  /** The scene size to fit whatever is shown, while one surface turns into another; `null` fits the scene. */
  held: number | null = null;
  /** The scene size fitted now. */
  get fitted(): number { return this.extent; }
  /** The smallest scene size the view fits (the globe is a unit sphere and fills the window more than a room of solids). */
  minExtent = 3;
  /** On a globe only the near side can be hovered, as in `pickGlobe`. */
  globe = false;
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
  reset(): void { this.camera = { yaw: 0.9, pitch: 0.45, zoom: 1, perspective: this.camera.perspective }; this.spin = false; this.onview(1); this.kick(); }

  /** World units per screen pixel on the ground plane near the origin (for drag speeds). */
  get unitsPerPixel(): number {
    const { width, height } = this.size();
    return this.extent / (Math.min(width, height) * 0.42 * this.camera.zoom);
  }
  get pitch(): number { return this.camera.pitch; }

  /** The viewing ray through a screen position: a point it starts from and its direction, in world terms. */
  ray(px: number, py: number): { eye: Vec3; look: Vec3 } {
    this.prepare();
    const c = this.pc;
    const sx = (px - c.width / 2) / c.unit, sy = (c.height / 2 - py) / c.unit;
    // View space is (across, depth, up); this is the inverse of `project`.
    const turn = (x: number, depth: number, up: number): Vec3 => {
      const y1 = depth * c.cp + up * c.sp;
      return { x: x * c.cy - y1 * c.sy, y: x * c.sy + y1 * c.cy, z: up * c.cp - depth * c.sp };
    };
    return c.perspective
      ? { eye: turn(0, -c.distance, 0), look: turn(sx, c.distance, sy) }
      : { eye: turn(sx, -c.distance, sy), look: turn(0, 1, 0) };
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
    return Number.isFinite(x) && Number.isFinite(y) && Math.hypot(x, y) < this.extent * 60 ? { x, y, z: z0 } : null;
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
    return Number.isFinite(z) && Math.abs(z) < this.extent * 60 ? z : null;
  }

  /** The live object nearest the screen position: points win over curves and faces. */
  pick(px: number, py: number, tolerance = 10): number | null {
    let best: { id: number; d: number; rank: number } | null = null;
    this.forEachDrawable((d) => {
      if (d.id === undefined || d.fade < 1 || (d.dim ?? 1) < 0.2) return;
      let dist = Infinity;
      if (d.kind === 'point') dist = Math.hypot(px - d.pts[0].x, py - d.pts[0].y);
      else {
        const pts = d.kind === 'polygon' ? [...d.pts, d.pts[0]] : d.pts;
        for (let i = 1; i < pts.length; i++) dist = Math.min(dist, segDistance(px, py, pts[i - 1], pts[i]));
      }
      if (dist > tolerance) return;
      const rank = d.kind === 'point' ? 0 : d.kind === 'line' ? 1 : 2;
      if (!best || rank < best.rank || (rank === best.rank && dist < best.d)) best = { id: d.id, d: dist, rank };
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
    const sx = (px - c.width / 2) / c.unit, sy = (c.height / 2 - py) / c.unit;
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
    const sx = (px - c.width / 2) / c.unit, sy = (c.height / 2 - py) / c.unit;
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
      if (d.id === undefined || d.id < 0 || d.fade < 1 || (d.dim ?? 1) < 0.2 || d.kind === 'polygon') return;
      if (d.kind === 'point') {
        if (d.pts[0].depth > near) return;
        const dist = Math.hypot(px - d.pts[0].x, py - d.pts[0].y);
        if (dist <= pointTolerance && (!point || dist < point.d)) point = { id: d.id, d: dist };
        return;
      }
      let dist = Infinity;
      for (let i = 1; i < d.pts.length; i++) if (d.pts[i - 1].depth <= near && d.pts[i].depth <= near) dist = Math.min(dist, segDistance(px, py, d.pts[i - 1], d.pts[i]));
      if (dist <= curveTolerance && (!curve || dist < curve.d)) curve = { id: d.id, d: dist };
    });
    return { point: (point as { id: number } | null)?.id ?? null, curve: (curve as { id: number } | null)?.id ?? null };
  }

  /** Flat export of the current view as SVG: white background, dark ink, no glow. */
  toSvg(): string {
    const { width, height } = this.size();
    const body: string[] = [];
    const pts = (a: Screen[]) => a.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ');
    this.forEachDrawable((d) => {
      const color = ink(d.color);
      if (d.kind === 'polygon') body.push(`<polygon points="${pts(d.pts)}" fill="${color}" fill-opacity="${Math.min(.3, d.opacity * .5)}" stroke="${color}" stroke-opacity=".5"/>`);
      else if (d.kind === 'line') body.push(`<polyline points="${pts(d.pts)}" fill="none" stroke="${color}" stroke-width="1.4" stroke-opacity="${Math.max(.05, d.opacity) * (d.dim ?? 1)}"/>`);
      else if (d.textOnly) body.push(`<text x="${d.pts[0].x.toFixed(1)}" y="${d.pts[0].y.toFixed(1)}" font-size="12" text-anchor="middle" fill="${color}">${(d.label ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;')}</text>`);
      else body.push(`<circle cx="${d.pts[0].x.toFixed(1)}" cy="${d.pts[0].y.toFixed(1)}" r="3.5" fill="${color}"/>${d.label ? `<text x="${(d.pts[0].x + 7).toFixed(1)}" y="${(d.pts[0].y - 7).toFixed(1)}" font-size="12" font-family="sans-serif">${d.label.replace(/[<>&]/g, '')}</text>` : ''}`);
    }, false);
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}"><rect width="${width}" height="${height}" fill="#fff"/>${body.join('')}</svg>`;
  }

  /** The same flat picture as a PNG (twice the canvas size). */
  toPng(): Promise<Blob> {
    const svg = this.toSvg();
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

  /** Camera constants for one frame, so projecting thousands of points does no trig or layout reads. */
  private pc = { width: 800, height: 600, sy: 0, cy: 1, sp: 0, cp: 1, unit: 1, distance: 1, perspective: true };

  private prepare(): void {
    const { width, height } = this.size();
    const { yaw, pitch, zoom, perspective } = this.camera;
    this.pc = {
      width, height, sy: Math.sin(yaw + this.swing), cy: Math.cos(yaw + this.swing), sp: Math.sin(pitch), cp: Math.cos(pitch),
      unit: (Math.min(width, height) * 0.42 / this.extent) * zoom, distance: this.extent * 3.2, perspective,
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

  private project(p: Vec3): Screen | null {
    const c = this.pc;
    const x1 = p.x * c.cy + p.y * c.sy;
    const y1 = -p.x * c.sy + p.y * c.cy;
    const depth = y1 * c.cp - p.z * c.sp;
    const up = y1 * c.sp + p.z * c.cp;
    let k = 1;
    if (c.perspective) {
      const toward = c.distance + depth;
      if (toward < c.distance * 0.01) return null;
      k = c.distance / toward;
    }
    return { x: c.width / 2 + x1 * c.unit * k, y: c.height / 2 - up * c.unit * k, depth };
  }

  /** Distance in front of the camera (perspective) minus the nearest distance that is still drawn; linear in the point. */
  private ahead(p: Vec3): number {
    const c = this.pc;
    if (!c.perspective) return 1;
    const depth = (-p.x * c.sy + p.y * c.cy) * c.cp - p.z * c.sp;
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

  private forEachDrawable(visit: (d: Drawable) => void, animated = true, occlude = false): void {
    this.prepare();
    let list: Drawable[] = [];
    const now = performance.now();
    const now2 = now;
    const items = this.dying.size && animated ? [...this.data.items, ...[...this.dying.values()].flatMap((d) => d.items)] : this.data.items;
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
        else if (k.type === 'polyline') k.data.runs.forEach((run) => run.forEach((v) => add(item.id!, v)));
      }
      for (const [id, count] of pieces) if (count < 4) parts.delete(id);
    }
    // How large each solid with finer layers is on screen, taken from its base layer (which comes first).
    const reach = new Map<number, { x0: number; x1: number; y0: number; y1: number }>();
    const swell = (id: number | undefined, born: number, fade: number) => {
      const g = id === undefined || (born >= 1 && fade >= 1) ? undefined : parts.get(id);
      if (!g || !g.n) return null;
      const c = { x: g.x / g.n, y: g.y / g.n, z: g.z / g.n };
      // Manim's FadeOut only fades; Space lets a deleted solid shrink a little as it goes.
      const size = born < 1 ? born : isManim() ? 1 : 0.7 + 0.3 * fade;
      return { shown: born < 1 ? fade * born : fade, map: (v: Vec3): Vec3 => ({ x: c.x + (v.x - c.x) * size, y: c.y + (v.y - c.y) * size, z: c.z + (v.z - c.z) * size }) };
    };
    for (const item of items) {
      if (item.hidden && !this.showHidden) continue;
      let fade = 1;
      if (item.id !== undefined && this.dying.has(item.id)) fade = 1 - rate(Math.min(1, (now2 - this.dying.get(item.id)!.t0) / DIE_MS));
      let t = 1;
      if (animated && item.id !== undefined && this.born.has(item.id)) t = rate(Math.min(1, (now - this.born.get(item.id)!) / bornMs()));
      const k = item.kind;
      if (k.type === 'point' || k.type === 'label') {
        const p = this.project(k.data.position), dim = this.seen(k.data.position.z);
        if (p && dim > 0) list.push({ kind: 'point', pts: [p], depth: p.depth, fade, dim, id: item.id, color: item.color, opacity: item.opacity * t, label: item.label, textOnly: k.type === 'label' });
      } else if (k.type === 'cone') {
        list.push(...this.coneFaces(k.data.tip, k.data.direction, fade, item));
      } else if (k.type === 'polyline') {
        const sw = swell(item.id, t, fade);
        const thin = item.opacity < 0.3; // a faint grid on a surface (a sphere's meridians): hairlines, never dashed
        let showing = 1;
        if (item.id !== undefined) {
          if (!item.detail) {
            const box = { x0: Infinity, x1: -Infinity, y0: Infinity, y1: -Infinity };
            for (const run of k.data.runs) for (const v of run) { const p = this.project(v); if (p) { box.x0 = Math.min(box.x0, p.x); box.x1 = Math.max(box.x1, p.x); box.y0 = Math.min(box.y0, p.y); box.y1 = Math.max(box.y1, p.y); } }
            reach.set(item.id, box);
          } else {
            const box = reach.get(item.id);
            const radius = box ? Math.max(box.x1 - box.x0, box.y1 - box.y0) / 2 : 0;
            const from = DETAIL_FROM[Math.min(item.detail, DETAIL_FROM.length - 1)];
            showing = Math.min(1, Math.max(0, (radius - from) / (from * 0.3)));
            if (showing <= 0) continue;
          }
        }
        const shown = (sw ? sw.shown : fade) * showing;
        const place = (v: Vec3): Screen | null => this.project(sw ? sw.map(v) : v);
        for (const run of k.data.runs) {
          const above = this.horizon?.from;
          if (above !== undefined && run.some((v) => v.z > above)) {
            for (const piece of this.faded(run, place, sw ? 1 : t)) list.push({ kind: 'line', ...piece, depth: piece.pts.reduce((a, p) => a + p.depth, 0) / piece.pts.length, fade: shown, id: item.id, color: item.color, opacity: item.opacity, thin });
            continue;
          }
          if (run.length === 2) {
            // Lines, rays and segments are cut to the screen, so they can be as long as they like.
            const cut = this.visibleSegment(run[0], run[1]);
            if (!cut) continue;
            list.push({ kind: 'line', pts: t < 1 ? truncate(cut.pts, t) : cut.pts, open: cut.open, depth: (cut.pts[0].depth + cut.pts[1].depth) / 2, fade: fade * showing, id: item.id, color: item.color, opacity: item.opacity, thin });
            continue;
          }
          const pts = run.map(place);
          if (pts.some((p) => !p)) continue;
          let ok = pts as Screen[];
          if (t < 1 && !sw) ok = truncate(ok, t);
          if (ok.length < 2) continue;
          list.push({ kind: 'line', pts: ok, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, fade: shown, id: item.id, color: item.color, opacity: item.opacity, thin });
        }
      } else {
        const sw = swell(item.id, t, fade);
        const ok = this.visibleRing(sw ? k.data.ring.map(sw.map) : k.data.ring);
        const dim = this.seen(k.data.ring.reduce((a, v) => a + v.z, 0) / k.data.ring.length);
        if (!ok || dim <= 0) continue;
        list.push({ kind: 'polygon', dim, pts: ok, depth: ok.reduce((a, p) => a + p.depth, 0) / ok.length, fade: sw ? sw.shown : fade, id: item.id, color: item.color, opacity: item.opacity * (sw ? 1 : t) });
      }
    }
    // Painter's order: far first, so near faces cover far ones and points stay on top.
    const rank = (d: Drawable) => (d.head ? 3 : d.kind === 'polygon' ? 0 : d.kind === 'line' ? 1 : 2);
    list.sort((a, b) => rank(a) - rank(b) || b.depth - a.depth);
    if (this.technical && occlude) list = this.withFaceEdges(list);
    if (occlude) list = this.dimBehindFaces(list);
    list.forEach(visit);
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
    const key = (a: Screen, b: Screen) => {
      const k = (p: Screen) => `${Math.round(p.x * 2)},${Math.round(p.y * 2)}`;
      const x = k(a), y = k(b);
      return x < y ? `${x}|${y}` : `${y}|${x}`;
    };
    const seen = new Set<string>();
    for (const d of list) if (d.kind === 'line') for (let i = 1; i < d.pts.length; i++) seen.add(key(d.pts[i - 1], d.pts[i]));
    const out: Drawable[] = [];
    for (const d of list) {
      if (d.kind !== 'polygon' || d.opacity < 0.3) { out.push(d); continue; }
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
    const rank = (d: Drawable) => (d.head ? 3 : d.kind === 'polygon' ? 0 : d.kind === 'line' ? 1 : 2);
    return out.sort((a, b) => rank(a) - rank(b) || b.depth - a.depth);
  }

  private dimBehindFaces(list: Drawable[]): Drawable[] {
    const c = this.pc;
    const near = (p: Screen) => (c.perspective ? 1 / (c.distance + p.depth) : -p.depth);
    const eps = c.perspective ? (0.004 * this.extent) / (c.distance * c.distance) : 0.004 * this.extent;
    type Face = { minX: number; maxX: number; minY: number; maxY: number; tris: number[][]; keep: number; src: Drawable; stamp: number; nmax: number };
    const faces: Face[] = [];
    let items = 0;
    for (const d of list) {
      if (d.kind !== 'polygon') { items += d.pts.length; continue; }
      const alpha = Math.min(0.28, d.opacity * 0.5) * d.fade;
      if (alpha < (this.technical ? 0.005 : 0.02) || d.pts.length < 3 || d.pts.length > 8) continue;
      // The fan below is only right for a convex outline.
      let sign = 0, convex = true;
      for (let i = 0; i < d.pts.length && convex; i++) {
        const a = d.pts[i], b = d.pts[(i + 1) % d.pts.length], e = d.pts[(i + 2) % d.pts.length];
        const cross = (b.x - a.x) * (e.y - b.y) - (b.y - a.y) * (e.x - b.x);
        if (Math.abs(cross) < 1e-9) continue;
        if (sign === 0) sign = Math.sign(cross); else if (Math.sign(cross) !== sign) convex = false;
      }
      if (!convex) continue;
      const tris: number[][] = [];
      const first = d.pts[0];
      for (let i = 1; i + 1 < d.pts.length; i++) {
        const b = d.pts[i], e = d.pts[i + 1];
        const det = (b.y - e.y) * (first.x - e.x) + (e.x - b.x) * (first.y - e.y);
        if (Math.abs(det) < 1e-9) continue;
        tris.push([first.x, first.y, b.x, b.y, e.x, e.y, near(first), near(b), near(e), det]);
      }
      if (!tris.length) continue;
      faces.push({
        minX: Math.min(...d.pts.map((p) => p.x)), maxX: Math.max(...d.pts.map((p) => p.x)),
        minY: Math.min(...d.pts.map((p) => p.y)), maxY: Math.max(...d.pts.map((p) => p.y)),
        tris, keep: 1 - 1.4 * alpha, src: d, stamp: 0,
        nmax: Math.max(...d.pts.map(near)),
      });
    }
    if (!faces.length || faces.length * items > 1_500_000) return list;

    // Faces are bucketed on a coarse screen grid, so a vertex is only tested against the few faces over its cell.
    const CELL = 48;
    const cols = Math.ceil(c.width / CELL) + 1, rows = Math.ceil(c.height / CELL) + 1;
    const grid: Face[][] = Array.from({ length: cols * rows }, () => []);
    for (const face of faces) {
      const x0 = Math.max(0, Math.floor(face.minX / CELL)), x1 = Math.min(cols - 1, Math.floor(face.maxX / CELL));
      const y0 = Math.max(0, Math.floor(face.minY / CELL)), y1 = Math.min(rows - 1, Math.floor(face.maxY / CELL));
      for (let gy = y0; gy <= y1; gy++) for (let gx = x0; gx <= x1; gx++) grid[gy * cols + gx].push(face);
    }
    const factor = (x: number, y: number, n: number): number => {
      const gx = Math.floor(x / CELL), gy = Math.floor(y / CELL);
      if (gx < 0 || gy < 0 || gx >= cols || gy >= rows) return 1;
      let f = 1;
      for (const face of grid[gy * cols + gx]) {
        if (x < face.minX || x > face.maxX || y < face.minY || y > face.maxY) continue;
        for (const t of face.tris) {
          const u = ((t[3] - t[5]) * (x - t[4]) + (t[4] - t[2]) * (y - t[5])) / t[9];
          const v = ((t[5] - t[1]) * (x - t[4]) + (t[0] - t[4]) * (y - t[5])) / t[9];
          const w = 1 - u - v;
          if (u < -1e-6 || v < -1e-6 || w < -1e-6) continue;
          if (u * t[6] + v * t[7] + w * t[8] > n + eps) f *= face.keep;
          break;
        }
      }
      return f;
    };

    const out: Drawable[] = [];
    const covers: Cover[] = [];
    let stamp = 0;
    for (const d of list) {
      if (d.kind === 'polygon') { out.push(d); continue; }
      if (d.kind === 'point') {
        const f = factor(d.pts[0].x, d.pts[0].y, near(d.pts[0]));
        out.push(f < 1 ? { ...d, fade: d.fade * f } : d);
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
          if (face.nmax < nmin || face.src === d.own) return;
          if (hix < face.minX || lox > face.maxX || hiy < face.minY || loy > face.maxY) return;
          for (const t of face.tris) hiddenInTriangle(a.x, a.y, b.x, b.y, na, nb, t, eps, face.keep, covers);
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
        const parts = pieces(covers, this.technical && !d.thin, d.thin ? 0.5 : undefined);
        if (parts.length === 1 && parts[0].level === 1) { out.push(d); continue; }
        for (const part of parts) {
          const at = (t: number): Screen => {
            const n = na + (nb - na) * t;
            return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, depth: c.perspective ? 1 / n - c.distance : -n };
          };
          const hidden = this.technical && !d.thin && part.level < 0.5;
          const ends: [boolean, boolean] | undefined = d.open ? [part.t0 <= 0 && d.open[0], part.t1 >= 1 && d.open[1]] : undefined;
          out.push({ ...d, pts: [at(part.t0), at(part.t1)], fade: hidden ? d.fade : d.fade * part.level, open: ends, dashed: hidden, dashPhase: part.t0 * len });
        }
        continue;
      }
      const pts = d.pts;
      const f = pts.map((p) => { const v = factor(p.x, p.y, near(p)); return d.thin ? (v < 1 ? 0.5 : 1) : this.technical ? (v < 1 ? 0 : 1) : v; });
      if (f.every((v) => v === 1)) { out.push(d); continue; }
      let start = 0;
      for (let i = 1; i <= pts.length; i++) {
        if (i < pts.length && Math.abs(f[i] - f[start]) < 0.04) continue;
        const piece = pts.slice(start, i < pts.length ? i + 1 : i);
        if (piece.length >= 2) {
          const level = f.slice(start, i).reduce((s, v) => s + v, 0) / (i - start);
          const ends: [boolean, boolean] | undefined = d.open && d.pts.length === 2 ? [start === 0 && d.open[0], i >= pts.length && d.open[1]] : d.open;
          const hidden = this.technical && !d.thin && level < 0.5;
          out.push({ ...d, pts: d.pts.length === 2 ? [piece[0], piece[piece.length - 1]] : piece, fade: hidden ? d.fade : d.fade * level, open: ends, dashed: hidden });
        }
        start = i;
      }
    }
    return out;
  }

  private draw(now: number): void {
    this.frame = 0;
    noteFrame(now);
    const { width, height } = this.size();
    const dpr = Math.min(1.5, window.devicePixelRatio || 1);
    if (this.canvas.width !== Math.round(width * dpr) || this.canvas.height !== Math.round(height * dpr)) {
      this.canvas.width = Math.round(width * dpr);
      this.canvas.height = Math.round(height * dpr);
    }
    const ctx = this.ctx;
    if (this.swingT0) {
      const p = Math.min(1, (now - this.swingT0) / 1100);
      this.swing = -0.7 * (1 - smooth(p));
      if (p >= 1) this.swingT0 = 0;
    }
    this.prepare();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    if (this.spin) this.camera.yaw += Math.min(48, this.last ? now - this.last : 16) * 0.00035;
    this.last = now;
    for (const [id, t0] of this.born) if (now - t0 > bornMs()) this.born.delete(id);
    for (const [id, d] of this.dying) if (now - d.t0 > DIE_MS) this.dying.delete(id);
    const step = Math.min(.1, Math.max(.016, (now - (this.lastP || now)) / 450));
    this.lastP = now;
    let moving = false;
    const ease = (p: number, on: boolean) => { const q = on ? Math.min(1, p + step) : Math.max(0, p - step); if (q !== (on ? 1 : 0)) moving = true; return q; };
    this.gridP = ease(this.gridP, this.ground);
    this.axesP = ease(this.axesP, this.axes);
    if (this.gridP > 0) this.drawGround(ctx, smooth(this.gridP));
    if (this.axesP > 0) this.drawAxes(ctx, smooth(this.axesP));
    this.drawGuide(ctx);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    const crowded = this.data.items.length > 200;
    const reduced = lowQuality(); // a slow machine that is moving: skip what is costly
    const light = glow(); // the glows fade away while it lags and fade back after (and are never there in the Manim theme)
    const manim = isManim();
    // Manim: flat strokes as wide as in 2D, plain dots, TeX lettering, and yellow for what is touched.
    ctx.font = manim ? 'italic 16px KaTeX_Math, "Latin Modern Math", serif' : '11px system-ui, sans-serif';
    this.forEachDrawable((d) => {
      const strong = d.id !== undefined && (d.id === this.selected || this.marked.has(d.id));
      const lit = strong || (d.id !== undefined && d.id === this.hover);
      const rgb = manim && lit ? MANIM_GOLD : hexToRgb(d.color) ?? (manim ? MANIM_INK : '255,255,255');
      const shown = d.fade * (d.dim ?? 1);
      ctx.globalAlpha = shown;
      // Round ends would overlap where the stretches of a fading line meet and show as beads.
      ctx.lineCap = shown < 1 ? 'butt' : 'round';
      if (d.kind === 'polygon') {
        ctx.beginPath();
        d.pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
        ctx.closePath();
        // A solid face (a vector's head) is filled opaque and needs no outline; the others are translucent glass.
        const solid = d.opacity >= 0.9;
        ctx.fillStyle = solid ? `rgb(${rgb})` : `rgba(${rgb},${Math.min(0.28, d.opacity * 0.5) * (lit ? 1.6 : 1)})`;
        ctx.fill();
        // Faint faces (a sphere's many facets) get a faint edge; ordinary ones keep theirs.
        if (!solid && !d.bare && d.opacity >= 0.3) { // the faint facets of a sphere have no outline: its grid lines carry the shape
          ctx.strokeStyle = `rgba(${rgb},${lit ? .85 : Math.min(.35, d.opacity * .9)})`;
          ctx.lineWidth = lit ? 1.8 : 1;
          ctx.stroke();
        }
      } else if (d.kind === 'line') {
        ctx.beginPath();
        d.pts.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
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
        if (d.dashed) { ctx.setLineDash([6, 5]); ctx.lineDashOffset = d.dashPhase ?? 0; }
        if ((!crowded || lit) && light > .01 && !d.dashed && !(d.thin && !lit)) {
          ctx.strokeStyle = ink((lit ? .3 : .12) * Math.max(.2, d.opacity) * light);
          ctx.lineWidth = lit ? 9 : 6;
          ctx.stroke();
        }
        ctx.strokeStyle = ink(Math.max(.05, d.opacity));
        ctx.lineWidth = manim ? (lit ? 3.4 : d.thin ? 1 : 2.6) : lit ? 2.2 : d.thin ? 0.7 : 1.4;
        ctx.stroke();
        if (d.dashed) { ctx.setLineDash([]); ctx.lineDashOffset = 0; }
      } else {
        const p = d.pts[0];
        if (d.textOnly) {
          // A measurement: only its number, standing where the engine put it.
          ctx.globalAlpha = shown;
          ctx.fillStyle = `rgba(${rgb},${.95 * Math.min(1, d.opacity)})`;
          ctx.textAlign = 'center';
          ctx.fillText(d.label ?? '', p.x, p.y);
          ctx.textAlign = 'start';
          return;
        }
        const size = lit ? 40 : 26;
        ctx.globalAlpha = shown * Math.min(1, Math.max(0, d.opacity));
        if (light > .01) {
          ctx.globalAlpha = shown * Math.min(1, Math.max(0, d.opacity)) * light;
          ctx.drawImage(this.halo(rgb), p.x - size / 2, p.y - size / 2, size, size);
        }
        ctx.globalAlpha = shown;
        ctx.beginPath();
        ctx.arc(p.x, p.y, (manim ? (strong ? 5.6 : 4.8) : strong ? 4.2 : 3.1) * (0.4 + 0.6 * Math.min(1, d.opacity)), 0, Math.PI * 2);
        ctx.fillStyle = `rgba(${rgb},${Math.min(1, d.opacity)})`;
        ctx.fill();
        if (d.fade < 1 && !manim) {
          // Like in 2D, a point exhales a ring as it goes.
          ctx.beginPath();
          ctx.arc(p.x, p.y, 6 + 26 * (1 - d.fade), 0, Math.PI * 2);
          ctx.strokeStyle = `rgba(255,255,255,${.5 * d.fade})`;
          ctx.lineWidth = 1;
          ctx.stroke();
        }
        if (lit && !manim) {
          ctx.beginPath();
          ctx.arc(p.x, p.y, 7.5, 0, Math.PI * 2);
          ctx.strokeStyle = 'rgba(255,255,255,.8)';
          ctx.lineWidth = 1;
          ctx.stroke();
        }
        if (d.label) {
          ctx.fillStyle = `rgba(255,255,255,${.7 * Math.min(1, d.opacity)})`;
          ctx.fillText(d.label, p.x + 9, p.y - 9);
        }
      }
    }, true, !reduced || this.technical); // a technical drawing keeps its dashes while moving: they are what it is for
    ctx.globalAlpha = 1;
    if (this.spin || this.born.size || this.dying.size || moving || this.swingT0 || glowMoving()) this.kick();
  }

  private lastP = 0;
  private swing = 0;
  private swingT0 = 0;
  /** Entering 3D from 2D: the camera swings in and every object draws itself again. */
  intro(): void {
    const now = performance.now();
    this.swingT0 = now;
    this.swing = -0.7;
    for (const id of this.known) this.born.set(id, now);
    this.kick();
  }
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

  /** A faint grid on the plane z = 0, so heights read at a glance. */
  private drawGround(ctx: CanvasRenderingContext2D, grow: number): void {
    // About thirty lines each way, however large the scene; each line dissolves towards both ends.
    const full = Math.max(1, this.extent) * 2.4;
    const half = full * (.35 + .65 * grow);
    const raw = (half * 2) / 36;
    const mag = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 5, 10].map((m) => m * mag).find((v) => v >= raw) ?? raw;
    const last = Math.floor(half / step);
    ctx.save();
    ctx.lineWidth = 1;
    ctx.lineCap = 'butt';
    // The Manim floor is faint cream, a little stronger than the faint white floor of Space.
    const manim = isManim();
    const peak = (manim ? .16 : .08) * grow;
    const ink = manim ? MANIM_INK : '255,255,255';
    // Every line dissolves towards its ends, and lines far from the middle are fainter. A gradient per line is slow to
    // rasterise, so each line is cut into five pieces whose opacity is rounded to one of a few levels, and all the pieces of
    // one level are stroked together: the same dissolve (steps of 1% opacity, invisible) at a handful of strokes per frame.
    const LEVELS = 8;
    const edges = [0, .12, .3, .7, .88, 1];
    const profile = [.2, .6, 1, .6, .2];
    const bands = Array.from({ length: LEVELS + 1 }, () => new Path2D());
    for (let i = -last; i <= last; i++) {
      const v = i * step;
      const level = Math.max(0, 1 - Math.abs(v) / half);
      if (peak * level < .004) continue;
      const lines: [Vec3, Vec3][] = [[{ x: v, y: -half, z: 0 }, { x: v, y: half, z: 0 }], [{ x: -half, y: v, z: 0 }, { x: half, y: v, z: 0 }]];
      for (const [a, b] of lines) {
        const at = edges.map((t) => this.project({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, z: 0 }));
        for (let k = 0; k < profile.length; k++) {
          const p = at[k], q = at[k + 1];
          const band = Math.round(level * profile[k] * LEVELS);
          if (!p || !q || band <= 0) continue;
          bands[band].moveTo(p.x, p.y);
          bands[band].lineTo(q.x, q.y);
        }
      }
    }
    for (let band = 1; band <= LEVELS; band++) {
      ctx.strokeStyle = `rgba(${ink},${(peak * band) / LEVELS})`;
      ctx.stroke(bands[band]);
    }
    ctx.restore();
  }

  private drawGuide(ctx: CanvasRenderingContext2D): void {
    const g = this.guide;
    if (!g) return;
    ctx.save();
    if (g.kind === 'plane') {
      // A plane with no visible edge: dashed grid lines that fade out with distance from the point, so it reads as unbounded.
      const h = this.extent * 2.2;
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
            ctx.strokeStyle = `rgba(150,205,255,${.5 * alpha * alpha})`;
            ctx.beginPath();
            ctx.moveTo(p.x, p.y);
            ctx.lineTo(q.x, q.y);
            ctx.stroke();
          }
        }
      }
      ctx.setLineDash([]);
      const label = this.project({ x: g.at.x + this.extent * 0.5, y: g.at.y + this.extent * 0.5, z: g.at.z });
      if (label) {
        ctx.fillStyle = 'rgba(170,215,255,.85)';
        ctx.font = '11px system-ui, sans-serif';
        ctx.fillText(`plane z = ${Math.round(g.at.z * 100) / 100}`, label.x, label.y);
      }
    } else {
      const a = this.project({ x: g.at.x, y: g.at.y, z: g.at.z - this.extent * 1.4 });
      const b = this.project({ x: g.at.x, y: g.at.y, z: g.at.z + this.extent * 1.4 });
      if (a && b) {
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.strokeStyle = 'rgba(255,200,120,.85)';
        ctx.lineWidth = 1.6;
        ctx.setLineDash([6, 4]);
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.fillStyle = 'rgba(255,215,150,.95)';
        ctx.font = '11px system-ui, sans-serif';
        ctx.fillText(`Oz · z = ${Math.round(g.at.z * 100) / 100}`, b.x + 6, b.y + 4);
      }
    }
    ctx.restore();
  }

  private drawAxes(ctx: CanvasRenderingContext2D, grow: number): void {
    const length = this.extent * 1.1 * grow;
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
      ctx.strokeStyle = `rgba(255,255,255,${.28 * grow})`;
      ctx.stroke();
      ctx.fillStyle = `rgba(255,255,255,${.45 * grow})`;
      ctx.fillText(name, p.x + 4, p.y - 4);
    }
    ctx.restore();
  }
}

function segDistance(px: number, py: number, a: Screen, b: Screen): number {
  const dx = b.x - a.x, dy = b.y - a.y, l2 = dx * dx + dy * dy;
  const t = l2 === 0 ? 0 : Math.min(1, Math.max(0, ((px - a.x) * dx + (py - a.y) * dy) / l2));
  return Math.hypot(px - (a.x + dx * t), py - (a.y + dy * t));
}

/** The first `fraction` of a polyline by length. */
function truncate(pts: Screen[], fraction: number): Screen[] {
  if (fraction >= 1) return pts;
  let total = 0;
  for (let i = 1; i < pts.length; i++) total += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
  let left = total * fraction;
  const out = [pts[0]];
  for (let i = 1; i < pts.length && left > 0; i++) {
    const seg = Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
    if (seg <= left) { out.push(pts[i]); left -= seg; continue; }
    const t = left / seg;
    out.push({ x: pts[i - 1].x + (pts[i].x - pts[i - 1].x) * t, y: pts[i - 1].y + (pts[i].y - pts[i - 1].y) * t, depth: pts[i].depth });
    break;
  }
  return out;
}

/** Light-background ink: the item's colour, or near-black when it is white (the dark theme default). */
function ink(color?: string): string {
  return color && /^#[0-9a-f]{6}$/i.test(color) && color.toLowerCase() !== '#ffffff' && !isTone(color) ? color : '#111111';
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
