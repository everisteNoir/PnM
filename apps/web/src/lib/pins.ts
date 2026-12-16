/**
 * The pushpin of a pinned point. It is pushed in when the point gets pinned, fades away, and comes back while the
 * pointer is over the point. Unpinning pulls it out again. This only keeps the timing; `renderer.ts` draws it.
 */
export interface PinDraw {
  /** How strongly the pin shows, 0..1. */
  alpha: number;
  /** How far out of the point it still is: 0 pushed in, 1 fully raised. */
  lift: number;
  /** Progress 0..1 of the ripple where the needle goes in; 0 and 1 draw nothing. */
  ring: number;
}

/** Milliseconds: the push, the stay, and the fade after a point is pinned; and the pull when it is unpinned. */
const PUSH = 260, STAY = 1100, GONE = 1600, PULL = 320;
/** Milliseconds for the pin to fade in or out under the pointer. */
const HOVER = 160;

const clamp = (v: number) => Math.min(1, Math.max(0, v));

export class Pins {
  private fixed: ReadonlySet<number> = new Set();
  private moves = new Map<number, { t0: number; out: boolean }>();
  private lit = new Map<number, number>();

  /** Takes the pinned points of the document. Only a point that was already there before is seen to be (un)pinned. */
  update(fixed: ReadonlySet<number>, existed: (id: number) => boolean, now: number): void {
    for (const id of fixed) if (!this.fixed.has(id) && existed(id)) this.moves.set(id, { t0: now, out: false });
    for (const id of this.fixed) if (!fixed.has(id)) this.moves.set(id, { t0: now, out: true });
    this.fixed = fixed;
  }

  /** Advances by `dt` with the pointer over `hover`; true while something is still moving. */
  step(now: number, dt: number, hover: number | null): boolean {
    let busy = false;
    for (const [id, move] of this.moves) {
      if (now - move.t0 >= (move.out ? PULL : GONE)) this.moves.delete(id); else busy = true;
    }
    if (hover !== null && this.fixed.has(hover) && !this.lit.has(hover)) this.lit.set(hover, 0);
    for (const [id, level] of this.lit) {
      const target = id === hover && this.fixed.has(id) ? 1 : 0;
      const next = clamp(level + (target ? dt : -dt) / HOVER);
      if (!next && !target) this.lit.delete(id); else this.lit.set(id, next);
      if (next !== target) busy = true;
    }
    return busy;
  }

  /** The pins to draw at `now`, by point. */
  draw(now: number): Map<number, PinDraw> {
    const out = new Map<number, PinDraw>();
    for (const [id, level] of this.lit) out.set(id, { alpha: level, lift: 0, ring: 0 });
    for (const [id, move] of this.moves) {
      const t = now - move.t0;
      if (move.out) {
        const k = clamp(t / PULL);
        out.set(id, { alpha: 1 - k, lift: k, ring: 0 });
        continue;
      }
      const k = clamp(t / PUSH);
      const alpha = Math.min(clamp(t / 120), 1 - clamp((t - STAY) / (GONE - STAY)));
      // It falls faster and faster until the needle goes in.
      out.set(id, { alpha: Math.max(alpha, out.get(id)?.alpha ?? 0), lift: 1 - k * k, ring: clamp((t - PUSH) / 420) });
    }
    return out;
  }
}
