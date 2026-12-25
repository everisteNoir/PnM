/**
 * Texts with formulas for a picture that is saved: words with their places, and everything else as outlines, so that the
 * file needs no font. The TrueType files of KaTeX's fonts are only fetched here.
 */
import { BESIDE_SANS, formulasReady, lay, said, type Laid } from './formula';
import type { PnmEngine } from './types';

const FILES = import.meta.glob('../../node_modules/katex/dist/fonts/*.ttf', { query: '?url', import: 'default', eager: true }) as Record<string, string>;
const urls = new Map(Object.entries(FILES).map(([path, url]) => [path.slice(path.lastIndexOf('/') + 1, -4), url]));
const fonts = new Map<string, Promise<Uint8Array | null>>();

/** The size of the words in a picture, and how far apart their lines are. */
const PX = 15, LINE = 18, INSET = 6;

export interface FormulaText { id: number; shown: string; source: string }
export interface Shape { d: string; matrix: number[]; clip?: number[]; color?: string }
/** Mirrors `pnm_core::typeset::Typeset`: lengths in sizes of the letters, from the lower left corner, y downwards. */
export interface Typeset { id: number; words: { text: string; x: number; y: number; /** The size of letters that the fonts of formulas do not have. */ serif?: number }[]; shapes: Shape[]; /** Its size, for the page alone. */ w: number; h: number }

/** The file of a font: `KaTeX_Main-BoldItalic`. */
function fileOf(look: string, family: string): string {
  const bold = /\b([6-9]\d\d|bold)\b/.test(look), italic = /italic/.test(look);
  return `${family.split(',')[0].replace(/["']/g, '').trim()}-${bold && italic ? 'BoldItalic' : bold ? 'Bold' : italic ? 'Italic' : 'Regular'}`;
}

function fontFile(name: string): Promise<Uint8Array | null> {
  const url = urls.get(name);
  if (!url) return Promise.resolve(null);
  let font = fonts.get(name);
  if (!font) { font = fetch(url).then(async (r) => (r.ok ? new Uint8Array(await r.arrayBuffer()) : null), () => null); fonts.set(name, font); }
  return font;
}

const hex = (ink?: string) => {
  const n = ink?.match(/[\d.]+/g)?.slice(0, 3).map(Number);
  return n?.length === 3 ? `#${n.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}` : undefined;
};

/** Lays out the texts as they read now, with their words in `family`. */
export async function typesetTexts(engine: PnmEngine, texts: FormulaText[], family = 'Helvetica, Arial, sans-serif'): Promise<Typeset[]> {
  const all = () => texts.map((t) => lay(t.shown, t.source, `${PX}px ${family}`, PX, LINE, PX * BESIDE_SANS));
  let laid: Laid[] = all();
  await formulasReady(() => { laid = all(); return laid.every((l) => l.ready); });
  // The letters of each font at once.
  const wanted = new Map<string, Set<string>>();
  for (const { runs } of laid) for (const { formula, digits } of runs) for (const l of formula?.letters ?? []) {
    const file = fileOf(l.look, l.family);
    wanted.set(file, (wanted.get(file) ?? new Set()).add(said(l, digits)));
  }
  const drawn = new Map<string, string>();
  await Promise.all([...wanted].map(async ([file, words]) => {
    const font = await fontFile(file), list = [...words];
    if (font) engine.letter_outlines(font, list).forEach((d, i) => drawn.set(`${file} ${list[i]}`, d));
  }));
  return laid.map(({ runs, w, h }, i) => {
    const words: Typeset['words'] = [], shapes: Shape[] = [];
    for (const run of runs) {
      const x = (INSET + run.x) / PX, y = (run.y - h) / PX, s = run.size / PX;
      if (!run.formula) { words.push({ text: run.words!, x, y }); continue; }
      for (const { box: [bx, by, bw, bh], ink } of run.formula.bars) shapes.push({ d: 'M0 0H1V1H0z', matrix: [bw * s, 0, 0, bh * s, x + bx * s, y + by * s], color: hex(ink) });
      for (const l of run.formula.letters) {
        const text = said(l, run.digits), d = drawn.get(`${fileOf(l.look, l.family)} ${text}`) ?? '?';
        // Letters KaTeX has no font for, such as ệ, stay letters.
        if (d === '?') words.push({ text, x: x + l.x * s, y: y + l.y * s, serif: l.size * s });
        else if (d) shapes.push({ d, matrix: [l.size * s, 0, 0, l.size * s, x + l.x * s, y + l.y * s], color: hex(l.ink) });
      }
      for (const { d, matrix: [a, b, c, e, f, g], clip, ink } of run.formula.outlines) {
        shapes.push({ d, matrix: [a * s, b * s, c * s, e * s, x + f * s, y + g * s], clip: clip && [x + clip[0] * s, y + clip[1] * s, clip[2] * s, clip[3] * s], color: hex(ink) });
      }
    }
    return { id: texts[i].id, words, shapes, w: w / PX, h: h / PX };
  });
}

const near = (v: number) => +v.toFixed(4);
/** A laid-out text as SVG, beginning at x with its lower edge at y, its words `px` large. */
export function asSvg(text: Typeset, x: number, y: number, px: number, ink: string): string {
  x -= (INSET / PX) * px;
  const at = `translate(${near(x)} ${near(y)}) scale(${px})`;
  const words = text.words.map((w) => `<text x="${near(x + w.x * px)}" y="${near(y + w.y * px)}" font-size="${near(px * (w.serif ?? 1))}" font-family="${w.serif ? 'Times New Roman, Times, serif' : 'Helvetica, Arial, sans-serif'}" fill="${ink}">${w.text.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</text>`);
  const shapes = text.shapes.map(({ d, matrix, clip, color }, i) => {
    const name = `formula-${text.id}-${i}`, path = `<path transform="matrix(${matrix.map(near).join(' ')})" d="${d}"/>`;
    return `<g fill="${color ?? ink}"${clip ? ` clip-path="url(#${name})"` : ''}>${clip ? `<clipPath id="${name}"><rect x="${near(clip[0])}" y="${near(clip[1])}" width="${near(clip[2])}" height="${near(clip[3])}"/></clipPath>` : ''}${path}</g>`;
  });
  return `${words.join('')}<g transform="${at}">${shapes.join('')}</g>`;
}
/** What the engine is told of them. */
export const forEngine = (texts: Typeset[]): string | undefined => (texts.length ? JSON.stringify(texts.map(({ id, words, shapes }) => ({ id, words, shapes }))) : undefined);
