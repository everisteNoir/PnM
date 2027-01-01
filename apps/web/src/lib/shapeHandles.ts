import type { Vec2 } from './types';

/** A place by which the unit circle of a normed plane or the domain of a Hilbert geometry is shaped. */
interface Mark { x: number; y: number; kind: number; /** How far it has come, and how brightly it answers the pointer, 0..1. */ come: number; near: number }

/** The engine's number for the middle of a side, which becomes a corner when it is pulled out. */
const SIDE = 1;
/** And for the middle of a unit circle, which is dragged off to raise a wind. */
const WIND = 3;
/** How far below its place that one hangs while a point of the figure lies there. */
const LIFT = 30, LIFT_MS = 90;
/** Pixels from which a mark begins to light up, and how far it may have moved from one frame to the next to be the same one. */
const LIGHT = 90, SAME = 40;
const COME_MS = 240, GO_MS = 170, LIGHT_MS = 70;

type Place = (at: Vec2) => Vec2;
const far = (a: Vec2, b: Vec2): number => Math.hypot(a.x - b.x, a.y - b.y);

/** Faint dots on the shape of the plane that light up as the pointer comes near. The engine says where they are and what a
 *  drag does; this keeps only how they show. */
export class ShapeHandles {
  /** Where the one that is held is, also while it is no corner. */
  held: Vec2 | null = null;
  private marks: Mark[] = [];
  private gone: Mark[] = [];
  private level = 0;
  /** How far the middle hangs below its place, 0..1. */
  private lift = 0;

  /** Whether anything of it is to be seen. */
  get shown(): boolean { return this.level > 0; }
  /** How strongly the shape itself is marked: more with a mark that is lit. */
  get strength(): number { return this.level * (.35 + .45 * Math.max(0, ...this.marks.map((m) => m.near))); }

  /** Leaves the marks to fade where they are; the next ones are others. */
  leave(): void {
    this.gone.push(...this.marks);
    this.marks = [];
  }

  /** Where a mark is seen. */
  private spot(mark: Mark, screen: Place): Vec2 {
    const at = screen(mark);
    return mark.kind === WIND ? { x: at.x, y: at.y + LIFT * this.lift } : at;
  }

  /** Takes the places `[x, y, kind, ...]` of this frame, and lets the marks come, go and light up. `covered`: whether a point of
   *  the figure lies at a place on the screen. Returns whether one still moves. */
  step(places: ArrayLike<number>, dt: number, show: boolean, pointer: Vec2 | null, reach: number, screen: Place, covered: (at: Vec2) => boolean): boolean {
    const old = this.marks, fresh: Mark[] = [];
    for (let i = 0; i < places.length; i += 3) fresh.push({ x: places[i], y: places[i + 1], kind: places[i + 2], come: 0, near: 0 });
    const kept = fresh.length === old.length && fresh.every((m, i) => m.kind === old[i].kind), left = new Set(old);
    for (const [i, mark] of fresh.entries()) {
      const at = screen(mark), was = kept ? old[i] : [...left].filter((m) => m.kind === mark.kind && far(screen(m), at) < SAME).sort((a, b) => far(screen(a), at) - far(screen(b), at))[0];
      if (!was) continue;
      left.delete(was);
      mark.come = was.come;
      mark.near = was.near;
    }
    this.marks = fresh;
    this.gone.push(...left);
    let busy = false;
    const to = show ? 1 : 0;
    if (this.level !== to) { this.level = to ? Math.min(1, this.level + dt / COME_MS) : Math.max(0, this.level - dt / GO_MS); busy = true; }
    const wind = fresh.find((m) => m.kind === WIND);
    if (wind && !this.held) {
      const goal = covered(screen(wind)) ? 1 : 0;
      if (Math.abs(goal - this.lift) < .01 || !this.level) this.lift = goal;
      else { this.lift += (goal - this.lift) * (1 - Math.exp(-dt / LIFT_MS)); busy = true; }
    }
    const taken = show && pointer && !this.held ? this.at(pointer, reach, screen) : null;
    for (const [i, mark] of fresh.entries()) {
      if (mark.come < 1) { mark.come = Math.min(1, mark.come + dt / COME_MS); busy = true; }
      const off = pointer && show ? far(this.spot(mark, screen), pointer) : Infinity;
      const goal = this.held ? (far(screen(mark), screen(this.held)) < 1 ? 1 : 0) : i === taken ? 1 : .6 * Math.max(0, 1 - off / LIGHT) ** 2;
      if (Math.abs(goal - mark.near) < .01) mark.near = goal;
      else { mark.near += (goal - mark.near) * (1 - Math.exp(-dt / LIGHT_MS)); busy = true; }
    }
    for (const mark of this.gone) mark.come -= dt / GO_MS;
    this.gone = this.gone.filter((m) => m.come > 0);
    return busy || this.gone.length > 0;
  }

  /** The number of the mark within reach of a place on the screen. A corner is taken before the middle of a side beside it. */
  at(place: Vec2, reach: number, screen: Place): number | null {
    let best: number | null = null, least = reach;
    for (const [i, mark] of this.marks.entries()) {
      const off = far(this.spot(mark, screen), place) + (mark.kind === SIDE ? 3 : 0);
      if (off < least) { least = off; best = i; }
    }
    return best;
  }

  /** Where a mark is. */
  place(index: number): Vec2 { return { x: this.marks[index].x, y: this.marks[index].y }; }
  isSide(index: number): boolean { return this.marks[index].kind === SIDE; }
  isWind(index: number): boolean { return this.marks[index].kind === WIND; }
  /** Lets the middle come up to its place as it is dragged away from it: the part of the way it still hangs below. */
  settle(share: number): void { this.lift = Math.min(this.lift, share); }

  /** `from`: the place that the circle is about, which the wind blows from. */
  draw(context: CanvasRenderingContext2D, screen: Place, rgb: string, finger: boolean, from: Vec2): void {
    context.save();
    context.lineCap = 'round';
    for (const mark of [...this.gone, ...this.marks]) {
      if (mark.kind === WIND) this.drawWind(context, screen(from), screen(mark), this.spot(mark, screen), rgb, this.level * Math.max(0, mark.come), mark.near);
      const { x, y } = this.spot(mark, screen), side = mark.kind === SIDE, come = this.level * Math.max(0, mark.come), near = mark.near;
      const size = (side ? 2.2 : 3.6) + (finger ? .8 : 0) + (side ? 4.8 : 2.2) * near;
      context.fillStyle = `rgba(${rgb},${come * ((finger ? .62 : .42) + (finger ? .38 : .58) * near)})`;
      context.beginPath();
      context.arc(x, y, size * (.4 + .6 * come), 0, 2 * Math.PI);
      context.fill();
      if (near < .02) continue;
      context.strokeStyle = `rgba(${rgb},${.55 * near * come})`;
      context.lineWidth = 1.4;
      context.beginPath();
      context.arc(x, y, size + 2 + 4 * near, 0, 2 * Math.PI);
      context.stroke();
      if (!side) continue;
      const arm = 3.6 * near;
      context.strokeStyle = `rgba(8,10,16,${near * come})`;
      context.lineWidth = 1.6;
      context.beginPath();
      context.moveTo(x - arm, y);
      context.lineTo(x + arm, y);
      context.moveTo(x, y - arm);
      context.lineTo(x, y + arm);
      context.stroke();
    }
    // A corner that would be gone if it were let go here is an empty ring.
    if (this.held && !this.marks.some((m) => far(m, this.held!) < 1e-9)) {
      const { x, y } = screen(this.held);
      context.strokeStyle = `rgba(${rgb},${.8 * this.level})`;
      context.lineWidth = 1.6;
      context.beginPath();
      context.arc(x, y, 6, 0, 2 * Math.PI);
      context.stroke();
    }
    context.restore();
  }

  /** The wind as an arrow that grows with it, and a thread to the mark while that hangs below. */
  private drawWind(context: CanvasRenderingContext2D, from: Vec2, to: Vec2, spot: Vec2, rgb: string, come: number, near: number): void {
    // The arrow ends at the ring of the mark.
    const [x, y] = [to.x - from.x, to.y - from.y], length = Math.hypot(x, y), rim = 7 + 2 * near, grown = Math.min(1, Math.max(0, length - rim) / 26);
    context.strokeStyle = `rgba(${rgb},${come * (.55 + .45 * near)})`;
    context.lineWidth = 1.6;
    context.beginPath();
    if (length > rim) {
      const [ux, uy] = [x / length, y / length], barb = 9 * grown, tip = { x: to.x - rim * ux, y: to.y - rim * uy };
      context.moveTo(from.x, from.y);
      context.lineTo(tip.x, tip.y);
      for (const side of [-1, 1]) {
        context.moveTo(tip.x - barb * (ux - .55 * side * uy), tip.y - barb * (uy + .55 * side * ux));
        context.lineTo(tip.x, tip.y);
      }
    }
    if (this.lift > 0) { context.moveTo(to.x, to.y); context.lineTo(spot.x, spot.y); }
    context.stroke();
    // At rest it is the middle of a circle: a dot in a ring.
    context.lineWidth = 1.2;
    context.beginPath();
    context.arc(spot.x, spot.y, 6.5 + 2 * near, 0, 2 * Math.PI);
    context.stroke();
  }
}

/** The two arrows that an affine plane is counted along, from the origin to their tips on the screen. */
export function drawFrame(context: CanvasRenderingContext2D, tips: Vec2[], from: Vec2, rgb: string, alpha: number): void {
  context.save();
  context.lineCap = context.lineJoin = 'round';
  context.strokeStyle = `rgba(${rgb},${alpha})`;
  context.lineWidth = 2;
  for (const tip of tips) {
    const way = Math.atan2(tip.y - from.y, tip.x - from.x);
    context.beginPath();
    context.moveTo(from.x, from.y);
    context.lineTo(tip.x, tip.y);
    for (const side of [-1, 1]) {
      context.moveTo(tip.x, tip.y);
      context.lineTo(tip.x - 10 * Math.cos(way + side * .42), tip.y - 10 * Math.sin(way + side * .42));
    }
    context.stroke();
  }
  context.restore();
}
