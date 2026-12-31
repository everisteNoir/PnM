import { isManim } from './theme';
import type { GeometryObject, PaperColours, PaperConfig, PaperKind, PnmEngine, PointPositions, Vec2 } from './types';

/** The sheets to begin with. A4, the golden one and the strip are rectangles, `ratio` as wide as high. */
export interface PaperEntry { id: string; kind: PaperKind; ratio?: number; name: string; says: string }
export const PAPERS: PaperEntry[] = [
  { id: 'square', kind: 'square', name: 'Square', says: 'The square sheet: every fold here starts from its corners, its sides and the points you put on it' },
  { id: 'a4', kind: 'rectangle', ratio: Math.SQRT2, name: 'A4', says: 'An A4 sheet: its sides are as $1$ to $\\sqrt2$, so half of it has the same shape' },
  { id: 'golden', kind: 'rectangle', ratio: (1 + Math.sqrt(5)) / 2, name: 'Golden', says: 'The golden rectangle: without its square it has the same shape again' },
  { id: 'strip', kind: 'rectangle', ratio: 8, name: 'Strip', says: 'A strip of paper: fold it again and again to divide it evenly' },
  { id: 'triangle', kind: 'triangle', name: 'Triangle', says: 'An equilateral triangle: its three corners fold together into half a turn' },
  { id: 'right_triangle', kind: 'right_triangle', name: 'Right triangle', says: 'Half a square, cut along its diagonal' },
  { id: 'pentagon', kind: 'pentagon', name: 'Pentagon', says: 'A regular pentagon' },
  { id: 'hexagon', kind: 'hexagon', name: 'Hexagon', says: 'A regular hexagon' },
  { id: 'octagon', kind: 'octagon', name: 'Octagon', says: 'A regular octagon' },
  { id: 'circle', kind: 'circle', name: 'Circle', says: 'A round sheet: bring its rim to a point again and again, and the creases go round an ellipse' },
  { id: 'drawn', kind: 'drawn', name: 'Your own', says: 'A sheet of your own, with as many corners as the one before: drag them with the Move tool' },
];
/** Which of them a sheet is; a rectangle of another proportion is none. */
export const paperEntry = (paper: PaperConfig): PaperEntry | undefined =>
  PAPERS.find((p) => p.kind === paper.kind && (p.ratio === undefined || Math.abs(p.ratio / (paper.ratio ?? 1) - 1) < 1e-3));

/** How far the folded parts of a line go when all is folded, in degrees, or nothing where they differ. */
export const creaseAngle = ({ folds = [] }: GeometryObject): number | null => { const all = new Set(folds.map((part) => part.angle ?? 180)); return all.size > 1 ? null : all.size ? [...all][0] : 180; };

/** The front and the back of the sheet as `r,g,b`: dark paper in space, plain colours on the Manim stage. Both are dark enough for bright lines. */
const SPACE: Record<PaperColours, [string, string]> = {
  blue: ['17,31,58', '46,62,98'], red: ['56,22,28', '98,58,60'], green: ['14,44,40', '44,84,76'],
  gold: ['50,38,14', '92,76,46'], violet: ['38,24,62', '72,56,104'], white: ['96,102,114', '70,75,86'],
};
const MANIM: Record<PaperColours, [string, string]> = {
  blue: ['28,64,84', '70,108,126'], red: ['94,34,26', '132,78,68'], green: ['20,78,60', '66,116,98'],
  gold: ['98,66,20', '134,106,64'], violet: ['66,50,96', '104,90,132'], white: ['128,125,118', '100,97,90'],
};
/** The same in pictures on white, as the engine has it. */
const PRINT: Record<PaperColours, [string, string]> = {
  blue: ['225,234,246', '246,249,252'], red: ['246,229,229', '252,246,246'], green: ['225,240,235', '245,250,248'],
  gold: ['245,236,214', '251,248,240'], violet: ['234,228,243', '249,246,252'], white: ['239,240,242', '251,252,252'],
};
export const paperOnWhite = (colours: PaperColours | undefined): [string, string] => PRINT[colours ?? 'blue'];
export const paperInk = (colours: PaperColours | undefined): [string, string] => (isManim() ? MANIM : SPACE)[colours ?? 'blue'];
export const COLOURS: PaperColours[] = ['blue', 'red', 'green', 'gold', 'violet', 'white'];
/** What its size is, and from where to where the slider takes it. */
export const sizeOf = (kind: PaperKind): string => (kind === 'circle' ? 'Radius' : kind === 'rectangle' ? 'Width' : 'Side');
export const SIZES: [number, number] = [2, 16];
export const RATIOS: [number, number] = [1, 12];

/** How a part of a line on the paper is folded: not at all, as a mountain or as a valley. */
export type Way = 0 | 1 | 2;
export const WAY_NAMES = ['Not folded', 'Mountain', 'Valley'] as const;
/** Whether an object is a crease, or repeats some. */
export const isCrease = ({ kind, folds }: GeometryObject): boolean => kind.type === 'fold' || kind.type === 'repeat' || !!folds?.length;
/** Whether it is a part of the sheet itself: a corner, a side, the middle or the rim. */
export const isSheet = ({ kind }: GeometryObject): boolean => kind.type.startsWith('paper_');
/** The dashes of origami drawings. */
export const WAY_DASH = ['solid', 'dash_dot', 'dashed'] as const;
/** The parts of one line that are folded one way, as strokes with NaN between them, and how much of them is there. */
export interface WayRun { way: Way; run: Float64Array; alpha: number }

/** The sheet as it is folded, seen from above (`folded_view` of the engine). */
export interface FoldedSheet {
  /** The parts of the sheet, the last on top; `back` when its back is seen, `other` for the second of two colours, and `shade` how much darker (below 0) it is. */
  faces: PaperFace[];
  /** What is seen, by object, and what lies under paper. */
  strokes: Map<number, Float64Array>;
  under: Map<number, Float64Array>;
  /** What is seen of the lines that are folded. */
  creases: Map<number, WayRun[]>;
  points: PointPositions;
  covered: Set<number>;
  /** The insides, each on one of the faces. */
  fills: { id: number; under: boolean; face: number; ring: Float64Array }[];
}
export interface PaperFace { ring: Float64Array; back: boolean; other: boolean; shade: number }
export function readFolded(list: Float64Array): FoldedSheet {
  const out: FoldedSheet = { faces: [], strokes: new Map(), under: new Map(), creases: new Map(), points: new Map(), covered: new Set(), fills: [] };
  for (let i = 0; i < list.length;) {
    const [kind, id, under, count] = list.subarray(i, i + 4), data = list.subarray(i + 4, i += 4 + count);
    if (kind === 0) out.faces.push({ ring: data.subarray(2), back: under === 1, other: data[1] === 1, shade: data[0] });
    else if (kind === 1) (under ? out.under : out.strokes).set(id, data);
    else if (kind === 2) { out.points.set(id, { x: data[0], y: data[1] } satisfies Vec2); if (under) out.covered.add(id); }
    else if (kind === 3) out.fills.push({ id, under: under === 1, face: data[0], ring: data.subarray(1) });
    // What lies under paper of a folded line is as faint as anything else there.
    else if (under) out.under.set(id, joined([out.under.get(id), data]));
    else out.creases.set(id, [...(out.creases.get(id) ?? []), { way: kind === 4 ? 1 : 2, run: data, alpha: 1 }]);
  }
  for (const [id, runs] of out.creases) { const plain = out.strokes.get(id); if (plain) runs.unshift({ way: 0, run: plain, alpha: 1 }); }
  return out;
}
/** Strokes in one list, with NaN between them. */
export function joined(runs: readonly (Float64Array | undefined)[]): Float64Array {
  const out = new Float64Array(runs.reduce((sum, run, i) => sum + (run?.length ? run.length + (i ? 2 : 0) : 0), 0));
  let at = 0;
  runs.forEach((run, i) => {
    if (!run?.length) return;
    if (i) { out.fill(NaN, at, at + 2); at += 2; }
    out.set(run, at);
    at += run.length;
  });
  return out;
}

/** Between two inks given as `r,g,b`. */
export function blended(from: string, to: string, t: number): string {
  if (from === to || t <= 0) return from;
  const b = to.split(',').map(Number);
  return from.split(',').map((v, i) => Math.round(Number(v) + (b[i] - Number(v)) * t)).join(',');
}

/** How long a part takes from one way of folding to another. */
const MARK_MS = 260;
interface Part { way: Way; ends: Float64Array }
/** The lines that are folded on the flat sheet. A part that is marked another way dissolves from what it was to what it is. */
export class Marks {
  private of: unknown;
  private from: unknown;
  private folds = '';
  private at = -Infinity;
  private now = new Map<number, Part[]>();
  private was = new Map<number, Part[]>();
  private settled: Map<number, WayRun[]> | null = null;

  moving(time: number): boolean { return time - this.at < MARK_MS; }

  read(engine: PnmEngine, objects: readonly GeometryObject[], positions: PointPositions, time: number): Map<number, WayRun[]> {
    const folds = this.from === objects ? this.folds : JSON.stringify(objects.flatMap((o) => (o.folds?.length || o.kind.type === 'repeat' ? [o.id, o.folds, o.hidden, o.kind.type === 'repeat' && o.kind.data] : [])));
    this.from = objects;
    if (this.of !== positions || folds !== this.folds) {
      if (folds !== this.folds) { this.was = this.now; this.at = time; }
      this.of = positions;
      this.folds = folds;
      this.now = new Map();
      this.settled = null;
      const list = folds === '[]' ? [] : engine.folded_parts();
      for (let i = 0; i < list.length;) {
        const id = list[i], way = list[i + 1] as Way, end = (i += 3) + list[i - 1], parts = this.now.get(id) ?? [];
        for (; i < end; i += 4) parts.push({ way, ends: list.slice(i, i + 4) as Float64Array });
        this.now.set(id, parts);
      }
    }
    const t = (time - this.at) / MARK_MS;
    if (t >= 1) return (this.settled ??= new Map([...this.now].map(([id, parts]) => [id, gathered(parts.map((p) => ({ ...p, alpha: 1 })))])));
    const come = t * t * (3 - 2 * t), out = new Map<number, WayRun[]>();
    for (const id of new Set([...this.now.keys(), ...this.was.keys()])) {
      if (!objects.some((o) => o.id === id)) continue;
      const now = this.now.get(id), was = this.was.get(id) ?? [];
      out.set(id, gathered((now ?? was).flatMap((part) => {
        const [from, to] = now ? [wayBefore(was, part), part.way] : [part.way, 0 as Way];
        return from === to ? [{ way: to, ends: part.ends, alpha: 1 }] : [{ way: from, ends: part.ends, alpha: 1 - come }, { way: to, ends: part.ends, alpha: come }];
      })));
    }
    return out;
  }
}
/** How the place of a part was folded before: the old part whose ends are the least way round by its middle. */
function wayBefore(was: readonly Part[], { ends }: Part): Way {
  const x = (ends[0] + ends[2]) / 2, y = (ends[1] + ends[3]) / 2;
  let best = Infinity, way: Way = 0;
  for (const { way: own, ends: [ax, ay, bx, by] } of was) {
    const round = Math.hypot(x - ax, y - ay) + Math.hypot(bx - x, by - y) - Math.hypot(bx - ax, by - ay);
    if (round < best) { best = round; way = own; }
  }
  return way;
}
function gathered(parts: readonly (Part & { alpha: number })[]): WayRun[] {
  const out = new Map<string, { way: Way; alpha: number; runs: Float64Array[] }>();
  for (const { way, ends, alpha } of parts) {
    const key = `${way}|${alpha}`, group = out.get(key);
    if (group) group.runs.push(ends); else out.set(key, { way, alpha, runs: [ends] });
  }
  return [...out.values()].map(({ way, alpha, runs }) => ({ way, alpha, run: joined(runs) }));
}

/** What the engine says of a corner that is checked: the creases round it by their direction in radians and their way, the two
 * sums of every other angle in degrees, and what comes of them. */
export interface CornerCheck { id: number; x: number; y: number; rays: [number, Way][]; sums: [number, number]; mountains: number; valleys: number; verdict: Verdict }
export type Verdict = 'flat' | 'possible' | 'border' | 'nothing' | 'odd' | 'angles' | 'count' | 'order';
export const foldsFlat = (verdict: Verdict): boolean => verdict === 'flat' || verdict === 'possible';
export const VERDICTS: Record<Verdict, string> = {
  flat: 'The paper folds flat round this point',
  possible: 'The angles allow the paper to fold flat here: mark the creases with Mountain / valley',
  border: 'This point is on the edge of the paper, where any creases fold flat',
  nothing: 'No crease comes to this point',
  odd: 'An odd number of creases cannot fold flat',
  angles: 'Every other angle must add up to 180°',
  count: 'The mountains and the valleys must differ by two',
  order: 'A smallest angle here has two creases of the same kind, so its neighbours run into each other',
};
