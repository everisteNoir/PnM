import { isManim } from './theme';
import type { PaperColours, PaperConfig, PaperKind, PointPositions, Vec2 } from './types';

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

/** The front and the back of the sheet as `r,g,b`: dark paper in space, plain colours on the Manim stage. Both are dark enough for bright lines. */
const SPACE: Record<PaperColours, [string, string]> = {
  blue: ['17,31,58', '46,62,98'], red: ['56,22,28', '98,58,60'], green: ['14,44,40', '44,84,76'],
  gold: ['50,38,14', '92,76,46'], violet: ['38,24,62', '72,56,104'], white: ['34,38,46', '66,71,82'],
};
const MANIM: Record<PaperColours, [string, string]> = {
  blue: ['28,64,84', '70,108,126'], red: ['94,34,26', '132,78,68'], green: ['20,78,60', '66,116,98'],
  gold: ['98,66,20', '134,106,64'], violet: ['66,50,96', '104,90,132'], white: ['62,60,56', '104,100,92'],
};
export const paperInk = (colours: PaperColours | undefined): [string, string] => (isManim() ? MANIM : SPACE)[colours ?? 'blue'];
export const COLOURS: PaperColours[] = ['blue', 'red', 'green', 'gold', 'violet', 'white'];
/** What its size is, and from where to where the slider takes it. */
export const sizeOf = (kind: PaperKind): string => (kind === 'circle' ? 'Radius' : kind === 'rectangle' ? 'Width' : 'Side');
export const SIZES: [number, number] = [2, 16];
export const RATIOS: [number, number] = [1, 12];

/** The sheet as it is folded, seen from above (`folded_view` of the engine). */
export interface FoldedSheet {
  /** The parts of the sheet, the last on top; `back` when its back is seen. */
  faces: { ring: Float64Array; back: boolean }[];
  /** What is seen, by object, and what lies under paper. */
  strokes: Map<number, Float64Array>;
  under: Map<number, Float64Array>;
  points: PointPositions;
  covered: Set<number>;
  fills: { id: number; under: boolean; ring: Float64Array }[];
}
export function readFolded(list: Float64Array): FoldedSheet {
  const out: FoldedSheet = { faces: [], strokes: new Map(), under: new Map(), points: new Map(), covered: new Set(), fills: [] };
  for (let i = 0; i < list.length;) {
    const [kind, id, under, count] = list.subarray(i, i + 4), data = list.subarray(i + 4, i += 4 + count);
    if (kind === 0) out.faces.push({ ring: data, back: under === 1 });
    else if (kind === 1) (under ? out.under : out.strokes).set(id, data);
    else if (kind === 2) { out.points.set(id, { x: data[0], y: data[1] } satisfies Vec2); if (under) out.covered.add(id); }
    else out.fills.push({ id, under: under === 1, ring: data });
  }
  return out;
}
