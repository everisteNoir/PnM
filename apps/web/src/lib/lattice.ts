/**
 * The picture of a finite plane while it changes. The engine says where every curve is, and that jumps: a line has other
 * points as soon as one of its two is a step farther. Here what was there fades, what is there now comes, points glide to
 * their new place, and the square grows and shrinks with its prime. It knows no geometry of its own.
 */
import type { Vec2 } from './types';

/** What the picture is on its way to: the prime, and for each curve its points and its strokes as the engine packs them. */
export interface LatticeFigure { p: number; dots: ReadonlyMap<number, Float64Array>; strokes: ReadonlyMap<number, Float64Array>; }
/** A point or a stroke of a curve, and how strongly it is there now (0..1). */
export interface LatticeDot extends Vec2 { level: number; }
export interface LatticeStroke { run: Float64Array; level: number; }
/** The points stand one after another along a line, as its strokes come to them. */
export interface LatticeCurve { dots: ReadonlyMap<number, LatticeDot>; strokes: ReadonlyMap<string, LatticeStroke>; }

/** Milliseconds in which about two thirds of the way are done: for what fades, for a point that glides, for the square. */
const FADES = 70, GLIDES = 45, GROWS = 130;
/** The curve of a tool whose second point is still being chosen, among those of the document. */
export const CHOOSING = -1;
const EMPTY: LatticeCurve = { dots: new Map(), strokes: new Map() };

/** The points and strokes of a curve, all of them there. */
export function wholeCurve({ dots, strokes }: LatticeFigure, id: number): LatticeCurve {
  const at = dots.get(id) ?? [], run = strokes.get(id), places = new Map<number, LatticeDot>();
  for (let i = 0; i + 1 < at.length; i += 2) places.set(at[i] * 1000 + at[i + 1], { x: at[i], y: at[i + 1], level: 1 });
  return { dots: places, strokes: new Map(run?.length ? [[run.join(), { run, level: 1 }]] : []) };
}

export class Lattice {
  /** Half the side of the square as it is shown. */
  side = 0;
  curves: ReadonlyMap<number, LatticeCurve> = new Map();
  /** Where the points are drawn, and the numbers beside them. */
  places: Map<number, Vec2> = new Map();
  anchors: Map<number, Vec2> = new Map();
  /** The place a tool would put a point on, and how strongly it is marked. */
  aim: LatticeDot | null = null;
  private seen: unknown[] = [];
  private moving = false;

  /** Goes on towards the figure for `dt` milliseconds; returns whether it is still on its way. `kept` says which curves the document has. */
  follow(figure: LatticeFigure, kept: (id: number) => boolean, places: ReadonlyMap<number, Vec2>, anchors: ReadonlyMap<number, Vec2>, aim: Vec2 | null, dt: number): boolean {
    const now = [figure, places, anchors, aim?.x, aim?.y];
    if (!this.moving && now.every((what, i) => what === this.seen[i])) return false;
    this.seen = now;
    const part = (ms: number) => 1 - Math.exp(-dt / ms), fading = part(FADES), gliding = part(GLIDES);
    let moving = false;
    const towards = (from: number, to: number, share: number): number => {
      if (Math.abs(to - from) < .01) return to;
      moving = true;
      return from + (to - from) * share;
    };
    const glide = (from: Vec2, to: Vec2): Vec2 => ({ x: towards(from.x, to.x, gliding), y: towards(from.y, to.y, gliding) });
    const glideAll = (shown: ReadonlyMap<number, Vec2>, wanted: ReadonlyMap<number, Vec2>) => new Map([...wanted].map(([id, to]) => [id, glide(shown.get(id) ?? to, to)]));
    const blend = <Key, Thing extends { level: number }>(shown: ReadonlyMap<Key, Thing>, wanted: ReadonlyMap<Key, Thing>): Map<Key, Thing> => {
      const next = new Map<Key, Thing>();
      for (const [key, thing] of wanted) next.set(key, { ...thing, level: towards(shown.get(key)?.level ?? 0, 1, fading) });
      for (const [key, thing] of shown) {
        const level = wanted.has(key) ? 0 : towards(thing.level, 0, fading);
        if (level > 0) next.set(key, { ...thing, level });
      }
      return next;
    };
    this.side = towards(this.side, figure.p / 2, part(GROWS));
    const curves = new Map<number, LatticeCurve>();
    for (const id of new Set([...figure.dots.keys(), ...this.curves.keys()])) {
      // A curve that was deleted fades as every other object does, and a new one is drawn in like them.
      if (id !== CHOOSING && !kept(id)) continue;
      const wanted = wholeCurve(figure, id), shown = this.curves.get(id) ?? (id === CHOOSING ? EMPTY : wanted);
      const curve = { dots: blend(shown.dots, wanted.dots), strokes: blend(shown.strokes, wanted.strokes) };
      if (curve.dots.size) curves.set(id, curve);
    }
    this.curves = curves;
    this.places = glideAll(this.places, places);
    this.anchors = glideAll(this.anchors, anchors);
    const from = this.aim ?? (aim && { ...aim, level: 0 });
    this.aim = from && { ...glide(from, aim ?? from), level: towards(from.level, aim ? 1 : 0, fading) };
    if (!aim && this.aim?.level === 0) this.aim = null;
    this.moving = moving;
    return moving;
  }
}
