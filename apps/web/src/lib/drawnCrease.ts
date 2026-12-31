import { eased } from './motion';
import type { Crease, PnmEngine, Vec2 } from './types';
import type { SpaceItem, Vec3 } from './viewer3d';

/** One end of a crease that is drawn: where the pointer was and how far it caught, and the place it was caught at by what. */
export interface End { raw: Vec2; reach: number; at: Vec2; kind: number | null }
/** What an end is caught by, by the number the engine gives it. */
const WORDS = ['corner', 'point', 'crossing', 'midpoint', 'edge'];
/** Where a crease goes over the paper, and the way from it to the part that turns. */
export interface Chord { middle: Vec2; to: Vec2 }

/** What an arrow is to show: over which line the paper goes, from where it is now (`share` of the way) to where it lands, and
 *  whether it goes under the rest. */
export interface Turn { chord: Chord; share: number; mountain: boolean }

/** The small arrow of a fold, with the slim head of the vectors: it begins at the paper that turns and grows to where it lands, and
 *  the paper takes it up on its way. For a mountain its head is hollow. One at a time: that of the other side comes when it is gone. */
export class FoldArrow {
  private now: (Turn & { tip: number; light: number }) | null = null;

  /** One frame of it; whether it is still on its way. */
  step(dt: number, to: Turn | null): boolean {
    const was = this.now;
    if (to && (!was || was.chord.to.x * to.chord.to.x + was.chord.to.y * to.chord.to.y > .3)) {
      this.now = { ...to, tip: Math.min(1, (was?.tip ?? 0) + dt / 300), light: Math.min(1, (was?.light ?? 0) + dt / 140) };
      return !was || was.tip < 1 || was.light < 1 || was.share !== to.share;
    }
    if (was && (was.light -= dt / 180) <= 0) this.now = null;
    return !!was;
  }

  /** Its way from the paper to its tip: a part of a circle, on the plane beside the straight way, in space over the crease and beside it. */
  private run(size: number, flat: boolean, high: number): Vec3[] {
    const { chord: { middle, to }, share, tip } = this.now!, end = eased(tip), bend = to.x >= 0 ? 1 : -1, open = Math.PI / 4;
    if (end <= share) return [];
    return Array.from({ length: 25 }, (_, i) => {
      const turned = (2 * (share + ((end - share) * i) / 24) - 1) * open, out = (-size * Math.sin(turned)) / Math.sin(open), arch = (size * (Math.cos(turned) - Math.cos(open))) / Math.sin(open);
      return { x: middle.x + to.x * out - to.y * bend * arch, y: middle.y + to.y * out + to.x * bend * arch, z: high + (flat ? 0 : arch) };
    });
  }

  /** `high` is how high over the table it begins in space. */
  paint(context: CanvasRenderingContext2D, screen: (at: Vec3) => Vec2 | null, px: (n: number) => number, accent: string, plain: boolean, high: number | null = null): void {
    const run = this.now ? this.run(px(high === null ? 30 : 38), high === null, high ?? 0).flatMap((p) => screen(p) ?? []) : [];
    if (run.length === 25) paintArrow(context, run, `rgb(${accent})`, plain, eased(this.now!.light), this.now!.mountain);
  }
}

/** An arrow along places of the screen: in Space a trace of light that grows towards its head, in Manim a plain stroke. */
export function paintArrow(context: CanvasRenderingContext2D, run: Vec2[], ink: string, plain: boolean, light: number, hollow: boolean): void {
  const long = run.reduce((sum, p, i) => sum + (i ? Math.hypot(p.x - run[i - 1].x, p.y - run[i - 1].y) : 0), 0), head = Math.min(plain ? 15 : 13, long * .6);
  if (!head) return;
  // The head points along the last stretch, as long as it is itself, and the stroke ends in it.
  const tip = run[run.length - 1], first = Math.max(1, run.findIndex((p) => Math.hypot(tip.x - p.x, tip.y - p.y) < head)), from = run[first - 1], angle = Math.atan2(tip.y - from.y, tip.x - from.x);
  const back = (turn: number, far = head): Vec2 => ({ x: tip.x - far * Math.cos(angle + turn), y: tip.y - far * Math.sin(angle + turn) });
  const body = [...run.slice(0, first), back(0, head * .86)];
  const shape = (wide: number) => {
    const off = body.map((p, i) => {
      const a = body[Math.max(0, i - 1)], b = body[Math.min(body.length - 1, i + 1)], l = Math.hypot(b.x - a.x, b.y - a.y) || 1, w = (wide / 2) * (plain ? 1 : .15 + (.85 * i) / (body.length - 1));
      return { x: (-(b.y - a.y) / l) * w, y: ((b.x - a.x) / l) * w };
    });
    context.beginPath();
    body.forEach((p, i) => (i ? context.lineTo(p.x + off[i].x, p.y + off[i].y) : context.moveTo(p.x + off[i].x, p.y + off[i].y)));
    for (let i = body.length - 1; i >= 0; i--) context.lineTo(body[i].x - off[i].x, body[i].y - off[i].y);
    context.closePath();
    context.fill();
  };
  context.save();
  context.fillStyle = context.strokeStyle = ink;
  context.lineJoin = 'round';
  if (!plain) for (const wide of [13, 7]) { context.globalAlpha = .1 * light; shape(wide); }
  context.globalAlpha = light;
  shape(plain ? 3 : 2.4);
  const [a, b] = [back(-.38), back(.38)];
  context.beginPath();
  context.moveTo(tip.x, tip.y);
  context.lineTo(a.x, a.y);
  context.lineTo(b.x, b.y);
  context.closePath();
  if (hollow) { context.lineWidth = plain ? 2 : 1.4; context.stroke(); } else context.fill();
  context.restore();
}

/** The place where a point comes to lie: a dot of the same ink. */
export function paintPlace(context: CanvasRenderingContext2D, at: Vec2, ink: string, plain: boolean, light: number): void {
  context.save();
  context.fillStyle = ink;
  for (const [radius, share] of plain ? [[5.5, 1]] : [[11, .1], [7, .2], [4, 1]]) {
    context.globalAlpha = share * light;
    context.beginPath();
    context.arc(at.x, at.y, radius, 0, 2 * Math.PI);
    context.fill();
  }
  context.restore();
}

/** A crease that is drawn across the paper as it lies: from one place to another, each caught by what is there, and then the side is
 *  chosen that is to turn. Everything about it comes and goes gently. */
export class DrawnCrease {
  from: End | null = null;
  line: { crease: Crease; ends: Vec2[]; chord: Chord; a: End; b: End } | null = null;
  /** Whether the line is drawn and a side is still to be chosen, and the one the pointer is at. */
  choosing = false;
  side: 1 | -1 | null = null;
  /** What the pointer is caught by. */
  private spot: End | null = null;
  /** What is still seen of the last ones, and how much. */
  private seen: { line: DrawnCrease['line']; from: End | null; spot: End | null } = { line: null, from: null, spot: null };
  private light = { line: 0, from: 0, spot: 0 };

  catch(engine: PnmEngine, at: Vec2, reach: number): End {
    const [x, y, kind] = reach > 0 ? engine.caught(at.x, at.y, reach) : [];
    return { raw: at, reach, at: x === undefined ? at : { x, y }, kind: kind ?? null };
  }
  /** Where the pointer is, before or between the two ends. */
  point(spot: End | null): void { this.spot = spot; }
  begin(from: End): void { this.from = from; this.line = null; this.choosing = false; this.side = null; }
  /** Draws the line on to another place; whether it goes across the paper from there. */
  draw(engine: PnmEngine, b: End, least: number): boolean {
    const a = this.from!, far = Math.hypot(b.at.x - a.at.x, b.at.y - a.at.y) > least;
    const [nx, ny, d, ...ends] = far ? engine.drawn_crease(a.at.x, a.at.y, b.at.x, b.at.y, []) : [];
    this.spot = b;
    this.line = d === undefined ? null : { crease: [nx, ny, d], ends: [{ x: ends[0], y: ends[1] }, { x: ends[2], y: ends[3] }], chord: { middle: { x: (ends[0] + ends[2]) / 2, y: (ends[1] + ends[3]) / 2 }, to: { x: nx, y: ny } }, a, b };
    return !!this.line;
  }
  choose(): void { this.choosing = true; this.from = this.spot = null; this.side = null; }
  clear(): void { this.from = this.line = this.spot = this.side = null; this.choosing = false; }
  /** The side of the line a place is on. */
  sideAt(at: Vec2): 1 | -1 { const [nx, ny, d] = this.line!.crease; return nx * at.x + ny * at.y >= d ? 1 : -1; }
  /** A place on a side of the line. */
  toward(side: 1 | -1): number[] { const [nx, ny, d] = this.line!.crease; return [nx * (d + side), ny * (d + side)]; }
  /** The line as it is folded over from one of its sides. */
  chordTo(side: 1 | -1): Chord { const { middle, to } = this.line!.chord; return { middle, to: { x: side * to.x, y: side * to.y } }; }

  /** One frame of what comes and goes; whether any of it is still on its way. */
  step(dt: number): boolean {
    const { light, seen } = this, was = JSON.stringify(light);
    const toward = (now: number, goal: number, ms: number) => (goal > now ? Math.min(goal, now + dt / ms) : Math.max(goal, now - dt / ms));
    // The word of a place is there while the pointer is at it, and goes before another one comes.
    const other = this.spot && seen.spot && this.spot.kind !== seen.spot.kind && light.spot > 0;
    if (this.line) seen.line = this.line;
    if (this.from) seen.from = this.from;
    if (this.spot && !other) seen.spot = this.spot;
    light.line = toward(light.line, this.line ? 1 : 0, this.line ? 90 : 200);
    light.from = toward(light.from, this.from ? 1 : 0, 140);
    light.spot = toward(light.spot, this.spot && this.spot.kind !== null && !other ? 1 : 0, 90);
    return !!other || JSON.stringify(light) !== was;
  }

  /** What is seen of it: strokes on the paper, dashed or not, and the word beside a place. */
  private parts(px: (n: number) => number, high: number): { strokes: { run: Vec3[]; light: number; dashed?: boolean; size: number }[]; word: { at: Vec2; text: string; light: number } | null } {
    const { light, seen } = this, strokes: { run: Vec3[]; light: number; dashed?: boolean; size: number }[] = [];
    const lay = (p: Vec2): Vec3 => ({ x: p.x, y: p.y, z: high });
    const ring = (at: Vec2, r: number): Vec3[] => Array.from({ length: 25 }, (_, i) => lay({ x: at.x + px(r) * Math.cos((i * Math.PI) / 12), y: at.y + px(r) * Math.sin((i * Math.PI) / 12) }));
    if (seen.line && light.line > 0) strokes.push({ run: seen.line.ends.map(lay), light: eased(light.line), dashed: true, size: 1.8 });
    if (seen.from && light.from > 0) strokes.push({ run: ring(seen.from.at, 5), light: eased(light.from), size: 1.6 });
    const spot = seen.spot && light.spot > 0 ? seen.spot : null;
    if (spot) strokes.push({ run: ring(spot.at, 8 - 2 * eased(light.spot)), light: eased(light.spot), size: 1.6 });
    return { strokes, word: spot && spot.kind !== null ? { at: spot.at, text: WORDS[spot.kind], light: eased(light.spot) } : null };
  }

  paint(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, px: (n: number) => number, accent: string, font: string): void {
    const { strokes, word } = this.parts(px, 0);
    paintStrokes(context, screen, strokes, accent);
    if (!word) return;
    const at = screen(word.at);
    context.save();
    context.globalAlpha = word.light;
    context.font = font;
    context.fillStyle = `rgb(${accent})`;
    // The names of the points are on the other side.
    context.textAlign = 'right';
    context.fillText(word.text, at.x - 12, at.y - 10);
    context.restore();
  }
  items(px: (n: number) => number, color: string, high: number): SpaceItem[] {
    const { strokes, word } = this.parts(px, high), out = strokes.map((s) => strokeItem(s, color));
    if (word) out.push({ color, opacity: word.light, label: word.text, kind: { type: 'label', data: { position: { x: word.at.x - px(26), y: word.at.y + px(14), z: high } } } });
    return out;
  }
}

type Stroke = { run: Vec3[]; light: number; dashed?: boolean; size: number };
function paintStrokes(context: CanvasRenderingContext2D, screen: (at: Vec2) => Vec2, strokes: readonly Stroke[], accent: string): void {
  context.save();
  context.lineCap = context.lineJoin = 'round';
  for (const { run, light, dashed, size } of strokes) {
    context.beginPath();
    run.forEach((p, i) => { const at = screen(p); if (i) context.lineTo(at.x, at.y); else context.moveTo(at.x, at.y); });
    context.setLineDash(dashed ? [7, 6] : []);
    context.strokeStyle = `rgba(${accent},${light})`;
    context.lineWidth = size;
    context.stroke();
  }
  context.restore();
}
const strokeItem = ({ run, light, dashed, size }: Stroke, color: string): SpaceItem => ({ color, opacity: light, dashed, size: size / 1.6, kind: { type: 'polyline', data: { runs: [run] } } });
