import type { Vec2 } from './types';

/** The name of a curve, as the engine placed it: its middle, and which way the curve and the side of it that the name is on go
 *  there on the screen, right and down. While it goes to another side, `from` is how far it was from there. */
export interface CurveName { x: number; y: number; along: Vec2; away: Vec2; t0: number; from: Vec2 | null; /** Glides to the next place, however near. */ glide?: boolean; }

/** How long a name takes to its new place, or to come and go. */
export const NAME_MS = 260;
/** A name that is this many pixels from where it was a frame ago glides there. */
const NAME_JUMP = 90;
export const smoothStep = (t: number) => t * t * (3 - 2 * t);

/** Takes the places of names, `[id, x, y, along, side, ...]` with y up, after those of the frame before. One whose curve has turned
 *  over glides to its other side. `scale` is how many pixels a unit is. */
export function nextNames(last: ReadonlyMap<number, CurveName>, flat: ArrayLike<number>, scale: number): Map<number, CurveName> {
  const now = performance.now(), names = new Map<number, CurveName>();
  for (let i = 0; i < flat.length; i += 5) {
    const x = flat[i + 1], y = flat[i + 2], cos = Math.cos(flat[i + 3]), sin = Math.sin(flat[i + 3]), side = flat[i + 4];
    const along = { x: cos, y: -sin }, away = { x: -sin * side, y: -cos * side };
    const old = last.get(flat[i]);
    let t0 = old?.t0 ?? 0, from = old && now - old.t0 < NAME_MS ? old.from : null;
    if (old && (old.glide || old.away.x * away.x + old.away.y * away.y < 0 || Math.hypot(x - old.x, y - old.y) * scale > NAME_JUMP)) {
      const seen = nameSpotNow(old);
      from = { x: seen.x - x, y: seen.y - y };
      t0 = now;
    }
    names.set(flat[i], { x, y, along, away, t0, from });
  }
  return names;
}

/** Where a name is drawn now. */
export function nameSpotNow(name: CurveName): Vec2 {
  if (!name.from) return name;
  const left = 1 - smoothStep(Math.max(0, Math.min(1, (performance.now() - name.t0) / NAME_MS)));
  return { x: name.x + name.from.x * left, y: name.y + name.from.y * left };
}

export const nameGlides = (name: CurveName, now: number): boolean => !!name.from && now - name.t0 < NAME_MS;

/** A name that the 3D view writes beside a line, as the engine tells it: `inside` is a point on the side where it does not stand. */
export interface SpaceName { id: number; plane: boolean; name: string; moved: [number, number]; middle: boolean; inside: number | null; }
