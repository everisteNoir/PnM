/** Moving points with the arrow keys, in the plane and in space. */

/** Which way each arrow goes on the screen, with y down. */
export const ARROWS: Record<string, { x: number; y: number }> = { ArrowLeft: { x: -1, y: 0 }, ArrowRight: { x: 1, y: 0 }, ArrowUp: { x: 0, y: -1 }, ArrowDown: { x: 0, y: 1 } };
/** How many pixels an arrow goes, and with Shift held. */
const FAR = 10, NEAR = 1;
/** How long a step takes to be seen. */
const STEP_MS = 90;

/** What the arrows move: a point or several, whose place is so many numbers. */
export interface Held {
  /** Where it is now. */
  at(): number[];
  /** The place `dx`, `dy` pixels from `from` on the screen; the same place where there is none. */
  beside(from: number[], dx: number, dy: number): number[];
  /** Puts it there, or as near as it can be. */
  put(place: number[]): void;
  /** It is let go at `place`. */
  done(place: number[]): void;
  /** Its places are not on one sheet, so that nothing lies between two of them. */
  jumps?: boolean;
}

/** From the first press of an arrow until none is held is one move, which one undo takes back. */
export class KeyMoves {
  private held: Held | null = null;
  private down = new Set<string>();
  private from: number[] = [];
  private goal: number[] = [];
  private start = 0;
  private frame = 0;

  /** `take` finds what is to be moved and opens an undo step for it; `fail` is told why something cannot go further. */
  constructor(private take: () => Held | null, private fail: (error: unknown) => void) {}

  /** An arrow is pressed or goes on being held. False where there is nothing to move. */
  press(key: string, fine: boolean): boolean {
    // How far what is seen still is from where it is to be.
    const rest = this.frame ? this.seen().map((v, i) => v - this.goal[i]) : [];
    if (this.held && !this.down.size) this.end();
    else if (this.frame) this.put(this.goal);
    this.held ??= this.take();
    if (!this.held) return false;
    const { held } = this, way = ARROWS[key], far = fine ? NEAR : FAR;
    this.down.add(key);
    // The next step goes from where the last one led, which on a curve is not where it was sent.
    const here = held.at();
    this.from = here.map((v, i) => v + (rest[i] ?? 0));
    this.goal = held.beside(here, way.x * far, way.y * far);
    this.start = performance.now();
    cancelAnimationFrame(this.frame);
    this.frame = requestAnimationFrame(this.step);
    return true;
  }

  /** An arrow is let go. What it moved comes to rest first. */
  release(key: string): void {
    this.down.delete(key);
    if (!this.down.size && this.held && !this.frame) this.end();
  }

  /** Something else happens now: what was on its way is there. */
  settle(): void { if (this.held) this.end(); }

  private seen(): number[] {
    const t = this.held!.jumps ? 1 : Math.min(1, (performance.now() - this.start) / STEP_MS);
    return this.goal.map((v, i) => this.from[i] + (v - this.from[i]) * t);
  }

  private step = (): void => {
    if (performance.now() - this.start < STEP_MS && !this.held!.jumps) {
      this.put(this.seen(), false);
      this.frame = requestAnimationFrame(this.step);
      return;
    }
    this.frame = 0;
    this.put(this.goal);
    if (!this.down.size) this.end();
  };

  private put(place: number[], tell = true): void {
    try { this.held!.put(place); } catch (error) { if (tell) this.fail(error); }
  }

  private end(): void {
    cancelAnimationFrame(this.frame);
    if (this.frame) this.put(this.goal);
    this.frame = 0;
    this.down.clear();
    const held = this.held!;
    this.held = null;
    held.done(this.goal);
  }
}

const COME_MS = 220, GO_MS = 160;
/** The ring round the point the keyboard is at. It closes in on the point, and fades where it is left. */
export class KeyRing {
  id: number | null = null;
  private since = 0;
  private last: { x: number; y: number } | null = null;
  private left: { x: number; y: number; since: number }[] = [];

  set(id: number | null): void {
    if (id === this.id) return;
    const now = performance.now();
    if (this.last) this.left.push({ ...this.last, since: now });
    this.id = id;
    this.last = null;
    this.since = now;
  }

  /** Draws it round the point, where that is on the screen. Returns whether it still moves by itself. */
  draw(context: CanvasRenderingContext2D, at: { x: number; y: number } | null, rgb: string): boolean {
    const now = performance.now();
    this.last = this.id === null ? null : at;
    this.left = this.left.filter((ring) => now - ring.since < GO_MS);
    const come = 1 - (1 - Math.min(1, (now - this.since) / COME_MS)) ** 3;
    const rings = [...this.left.map((ring) => ({ ...ring, r: 13, alpha: 1 - (now - ring.since) / GO_MS })), ...(this.last ? [{ ...this.last, r: 27 - 14 * come, alpha: come }] : [])];
    context.save();
    context.lineWidth = 2.4;
    for (const { x, y, r, alpha } of rings) {
      context.strokeStyle = `rgba(${rgb},${alpha})`;
      context.beginPath();
      context.arc(x, y, r, 0, Math.PI * 2);
      context.stroke();
    }
    context.restore();
    return this.left.length > 0 || (this.last !== null && come < 1);
  }
}
