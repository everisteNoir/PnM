/**
 * Exact visibility of a straight edge behind projected faces. Pure functions on numbers, no camera and no canvas.
 *
 * On screen an edge is the segment P(t) = a + (b - a) t, t in [0, 1]. For a perspective view the quantity that is affine
 * along it (and across a planar face) is the nearness 1 / (distance + depth), so both the edge's nearness and a
 * triangle's nearness are linear in t. Where the edge lies inside a triangle the hidden part is therefore one interval,
 * found by solving linear inequalities: no sampling, no missed crossings, and the split points are exact.
 */

/** A projected triangle: x0 y0 x1 y1 x2 y2, the nearness at its three corners, and the barycentric determinant. */
export type Tri = number[];

/** A stretch of an edge, in the edge's own parameter, covered by something that dims it by `keep` (0 = fully hidden). */
export interface Cover { t0: number; t1: number; keep: number; }

/** A piece of an edge with one level of visibility: 1 is fully shown, 0 is fully hidden. */
export interface Piece { t0: number; t1: number; level: number; }

const INSIDE = 1e-6; // barycentric slack, as for a point test

/**
 * Appends to `out` the part of the edge a -> b (nearness na -> nb) that lies inside `tri` and behind it by more than
 * `eps`. The edge is hidden where the face is nearer to the camera than the edge.
 */
export function hiddenInTriangle(ax: number, ay: number, bx: number, by: number, na: number, nb: number, tri: Tri, eps: number, keep: number, out: Cover[]): void {
  const dx = bx - ax, dy = by - ay;
  const det = tri[9];
  // u, v, w are affine in t: value at the start plus slope.
  const u0 = ((tri[3] - tri[5]) * (ax - tri[4]) + (tri[4] - tri[2]) * (ay - tri[5])) / det;
  const u1 = ((tri[3] - tri[5]) * dx + (tri[4] - tri[2]) * dy) / det;
  const v0 = ((tri[5] - tri[1]) * (ax - tri[4]) + (tri[0] - tri[4]) * (ay - tri[5])) / det;
  const v1 = ((tri[5] - tri[1]) * dx + (tri[0] - tri[4]) * dy) / det;
  const w0 = 1 - u0 - v0, w1 = -u1 - v1;
  let lo = 0, hi = 1;
  const clip = (c0: number, c1: number): boolean => {
    // Keep c0 + c1 t >= -INSIDE.
    if (Math.abs(c1) < 1e-12) return c0 >= -INSIDE;
    const bound = (-INSIDE - c0) / c1;
    if (c1 > 0) { if (bound > lo) lo = bound; } else if (bound < hi) hi = bound;
    return lo < hi;
  };
  if (!clip(u0, u1) || !clip(v0, v1) || !clip(w0, w1)) return;
  // Hidden where the face's nearness exceeds the edge's: g(t) = g0 + g1 t > 0.
  const g0 = u0 * tri[6] + v0 * tri[7] + w0 * tri[8] - na - eps;
  const g1 = u1 * tri[6] + v1 * tri[7] + w1 * tri[8] - (nb - na);
  if (Math.abs(g1) < 1e-15) {
    if (g0 > 0) out.push({ t0: lo, t1: hi, keep });
    return;
  }
  const root = -g0 / g1;
  if (g1 > 0) { if (Math.max(lo, root) < hi) out.push({ t0: Math.max(lo, root), t1: hi, keep }); }
  else if (lo < Math.min(hi, root)) out.push({ t0: lo, t1: Math.min(hi, root), keep });
}

/**
 * Turns the covered stretches of one edge into consecutive pieces with a single level each. Where covers overlap their
 * `keep` factors multiply; with `strict` (a technical drawing) any cover makes the piece fully hidden. Neighbouring
 * pieces with nearly the same level are merged. With `flat`, anything covered gets that one level however many faces
 * cover it (a grid drawn on a surface should not pulse from facet to facet).
 */
export function pieces(covers: Cover[], strict: boolean, flat?: number): Piece[] {
  if (!covers.length) return [{ t0: 0, t1: 1, level: 1 }];
  // A sweep over the ends of the covers: O(k log k) however many faces lie over the edge.
  const events: number[][] = [];
  for (const c of covers) {
    const t0 = Math.min(1, Math.max(0, c.t0)), t1 = Math.min(1, Math.max(0, c.t1));
    if (t1 - t0 < 1e-9) continue;
    const log = Math.log(Math.max(1e-3, c.keep));
    events.push([t0, log, 1], [t1, -log, -1]);
  }
  events.sort((a, b) => a[0] - b[0]);
  const out: Piece[] = [];
  let at = 0, sum = 0, count = 0;
  const emit = (t1: number): void => {
    if (t1 - at < 1e-9) return;
    const level = count === 0 ? 1 : flat !== undefined ? flat : strict ? 0 : Math.exp(sum);
    const last = out[out.length - 1];
    if (last && Math.abs(last.level - level) < 0.04) last.t1 = t1;
    else out.push({ t0: at, t1, level });
    at = t1;
  };
  for (const [t, log, n] of events) { emit(t); sum += log; count += n; }
  emit(1);
  return out.length ? out : [{ t0: 0, t1: 1, level: 1 }];
}
