/**
 * Formulas in the texts of a figure. KaTeX sets a formula once, out of sight; where the browser puts its letters, lines
 * and roots is read from there, and the canvas draws them like everything else on it. That way a formula is in its
 * place in the drawing order, in the video, in Manim's Write, and in the colours of the ground.
 *
 * While a point is dragged only the digits of the values change, and all digits are equally wide: the formula is set
 * with zeros and drawn with the digits of the moment, so it is set again only when a number gets longer or shorter.
 */
import { loadMath } from './math';

type Box = [x: number, y: number, w: number, h: number];
/** Letters of one font on one base line. Lengths are in sizes of the formula, from where its base line begins. */
export interface Letters { text: string; x: number; y: number; size: number; look: string; family: string; ink?: string; /** The value they belong to, and how many digits of it come before. */ value?: [which: number, from: number] }
export interface Outline { d: string; path: Path2D; matrix: number[]; clip?: Box; ink?: string }
export interface Bar { box: Box; ink?: string }
export interface Formula { w: number; up: number; down: number; letters: Letters[]; outlines: Outline[]; bars: Bar[] }
interface Wrong { wrong: string }

/** Words or a formula, beginning at (x, y) on its base line, from the upper left corner of the text. */
export interface Run { x: number; y: number; words?: string; formula?: Formula; size: number; /** The digits of its values. */ digits?: string[] }
export interface Laid { w: number; h: number; runs: Run[]; /** False while its letters are on their way. */ ready: boolean; /** Why a formula in it cannot be read. */ wrong: string | null }

/** Formulas stand a little larger beside sans-serif words. */
export const BESIDE_SANS = 1.21;

const VALUES = /\\val\{([^}]*)\}/g;
/** Formulas kept: far more than are in one figure, with every length their numbers have. */
const MOST_KEPT = 300;
const kept = new Map<string, Formula | Wrong>();
/** The size a formula is set at out of sight: large, as the browser rounds to its own pixels there. */
const RACK_PX = 100;

let katex: Awaited<ReturnType<typeof loadMath>> | null = null;
let failed = false;
let rack: HTMLDivElement | null = null;
const faces = new Set<string>();
let listeners: (() => void)[] = [];
let plainly: (text: string) => string = (text) => text;

/** Told when a formula that was asked for can be drawn. */
export function onFormulas(listener: () => void): () => void {
  listeners.push(listener);
  return () => { listeners = listeners.filter((l) => l !== listener); };
}
const tell = () => { for (const listener of listeners) listener(); };
/** Who reads a text with formulas as plain words, for when KaTeX cannot be had. */
export function setPlainReader(read: (text: string) => string): void { plainly = read; }
export const readPlainly = (text: string): string => plainly(text);

/** A line cut into its words (`\$` read as a dollar sign) and its formulas, as the engine cuts it. */
function cut(line: string): { math: boolean; text: string }[] {
  const parts: { math: boolean; text: string }[] = [];
  let words = '', i = 0;
  while (i < line.length) {
    if ((line[i] === '\\' || line[i] === '$') && line[i + 1] === '$') { words += line[i] === '$' ? '$$' : '$'; i += 2; continue; }
    if (line[i] === '$') {
      let to = i + 1;
      while (to < line.length && line[to] !== '$') to += line[to] === '\\' ? 2 : 1;
      if (to < line.length) {
        if (words) parts.push({ math: false, text: words });
        parts.push({ math: true, text: line.slice(i + 1, to) });
        words = ''; i = to + 1;
        continue;
      }
    }
    words += line[i++];
  }
  if (words) parts.push({ math: false, text: words });
  return parts;
}

/** The formula, why it cannot be read, or nothing yet. */
function typeset(tex: string): Formula | Wrong | null {
  const shape = tex.replace(VALUES, (_, value: string) => `\\val{${value.replace(/\d/g, '0')}}`);
  const had = kept.get(shape);
  if (had) { kept.delete(shape); kept.set(shape, had); return had; }
  if (!katex) {
    void loadMath().then((loaded) => { katex = loaded; }, () => { failed = true; }).then(tell);
    return null;
  }
  let k = 0, found: Formula | Wrong | null;
  try {
    found = look(katex.renderToString(shape.replace(VALUES, (_, value: string) => `\\htmlClass{val-${k++}}{{${value}}}`), {
      output: 'html', strict: 'ignore', maxSize: 40, trust: (context) => context.command === '\\htmlClass' && /^val-\d+$/.test(context.class),
    }));
  } catch (error) {
    found = { wrong: (error as { rawMessage?: string }).rawMessage ?? String(error) };
  }
  if (!found) return null;
  if (kept.size >= MOST_KEPT) kept.delete(kept.keys().next().value!);
  kept.set(shape, found);
  return found;
}

/** Puts the formula on the rack and reads where everything in it is; nothing yet while a font is on its way. */
function look(markup: string): Formula | null {
  if (!rack) {
    rack = document.createElement('div');
    rack.setAttribute('aria-hidden', 'true');
    rack.style.cssText = 'position:fixed;left:0;top:0;width:100000px;height:2000px;contain:strict;visibility:hidden;pointer-events:none;white-space:nowrap;letter-spacing:0;color:#010203;padding-top:800px';
    document.body.append(rack);
  }
  rack.innerHTML = markup;
  const root = rack.querySelector<HTMLElement>('.katex')!, html = rack.querySelector<HTMLElement>('.katex-html')!;
  root.style.fontSize = `${RACK_PX}px`;
  const texts: Text[] = [], walker = document.createTreeWalker(html, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) if (node.data.replace(/\u200b/g, '')) texts.push(node);
  const styles = texts.map((text) => getComputedStyle(text.parentElement!));
  const missing = [...new Set(styles.map((s) => `${s.fontStyle} ${s.fontWeight} 16px ${s.fontFamily}`))].filter((face) => !faces.has(face) && !document.fonts.check(face));
  if (missing.length) {
    // A face that cannot be had is drawn with the next one of its family.
    void Promise.allSettled(missing.map((face) => document.fonts.load(face))).then(() => { missing.forEach((face) => faces.add(face)); tell(); });
    return null;
  }
  // An empty box stands on the base line of what follows it.
  const probe = (before: Node) => {
    const box = document.createElement('span');
    box.style.cssText = 'display:inline-block;width:0;height:0;vertical-align:baseline';
    before.parentNode!.insertBefore(box, before);
    return box;
  };
  const start = probe(html.firstChild!), probes = texts.map(probe);
  const origin = start.getBoundingClientRect(), x0 = origin.left, y0 = origin.bottom, em = (v: number) => v / RACK_PX;
  const boxOf = (r: { left: number; top: number; right: number; bottom: number }): Box => [em(r.left - x0), em(r.top - y0), em(r.right - r.left), em(r.bottom - r.top)];
  const plain = getComputedStyle(root).color, inkOf = (style: CSSStyleDeclaration) => (style.color === plain ? undefined : style.color);
  const counted = new Map<number, number>();
  const letters = texts.map((node, i): Letters => {
    const at = probes[i].getBoundingClientRect(), style = styles[i], text = node.data.replace(/\u200b/g, '');
    const which = /\bval-(\d+)/.exec(node.parentElement!.closest('[class*="val-"]')?.className ?? '')?.[1];
    let value: Letters['value'];
    if (which !== undefined) {
      const from = counted.get(+which) ?? 0;
      value = [+which, from];
      counted.set(+which, from + (text.match(/\d/g)?.length ?? 0));
    }
    return { text, x: em(at.right - x0), y: em(at.bottom - y0), size: em(parseFloat(style.fontSize)), look: `${style.fontStyle} ${style.fontWeight}`, family: style.fontFamily, ink: inkOf(style), value };
  });
  const bars: Bar[] = [];
  for (const node of html.querySelectorAll('[class*="line"], [class*="box"], [class*="rule"], [class*="separator"], [class*="sout"], .angl')) {
    const style = getComputedStyle(node), r = node.getBoundingClientRect(), ink = inkOf(style);
    if (style.backgroundColor !== 'rgba(0, 0, 0, 0)') bars.push({ box: boxOf(r), ink: style.backgroundColor });
    const width = (side: 'Top' | 'Right' | 'Bottom' | 'Left') => (style[`border${side}Style`] === 'none' ? 0 : parseFloat(style[`border${side}Width`]));
    const [top, right, bottom, left] = [width('Top'), width('Right'), width('Bottom'), width('Left')];
    if (top) bars.push({ box: boxOf({ left: r.left, right: r.right, top: r.top, bottom: r.top + top }), ink });
    if (bottom) bars.push({ box: boxOf({ left: r.left, right: r.right, top: r.bottom - bottom, bottom: r.bottom }), ink });
    if (left) bars.push({ box: boxOf({ left: r.left, right: r.left + left, top: r.top, bottom: r.bottom }), ink });
    if (right) bars.push({ box: boxOf({ left: r.right - right, right: r.right, top: r.top, bottom: r.bottom }), ink });
  }
  const outlines: Outline[] = [];
  for (const node of html.querySelectorAll<SVGPathElement | SVGLineElement>('svg path, svg line')) {
    const m = node.getScreenCTM();
    if (!m) continue;
    let d = node.getAttribute('d') ?? '';
    if (node instanceof SVGLineElement) {
      const [x1, y1, x2, y2] = [node.x1, node.y1, node.x2, node.y2].map((v) => v.baseVal.value), half = parseFloat(getComputedStyle(node).strokeWidth) / 2 || 1;
      const long = Math.hypot(x2 - x1, y2 - y1) || 1, nx = (-(y2 - y1) / long) * half, ny = ((x2 - x1) / long) * half;
      d = `M${x1 + nx} ${y1 + ny}L${x2 + nx} ${y2 + ny}L${x2 - nx} ${y2 - ny}L${x1 - nx} ${y1 - ny}z`;
    }
    const svg = node.ownerSVGElement!, within = svg.getBoundingClientRect(), whole = node.getBoundingClientRect();
    const seen = { left: within.left, top: within.top, right: within.right, bottom: within.bottom };
    for (let up = svg.parentElement; up && up !== html; up = up.parentElement) {
      if (getComputedStyle(up).overflowX !== 'hidden') continue;
      const r = up.getBoundingClientRect();
      seen.left = Math.max(seen.left, r.left); seen.top = Math.max(seen.top, r.top); seen.right = Math.min(seen.right, r.right); seen.bottom = Math.min(seen.bottom, r.bottom);
    }
    const cuts = whole.left < seen.left - 1 || whole.right > seen.right + 1 || whole.top < seen.top - 1 || whole.bottom > seen.bottom + 1;
    outlines.push({ d, path: new Path2D(d), matrix: [em(m.a), em(m.b), em(m.c), em(m.d), em(m.e - x0), em(m.f - y0)], clip: cuts ? boxOf(seen) : undefined, ink: inkOf(getComputedStyle(svg)) });
  }
  let up = 0, down = 0, w = 0;
  for (const base of html.querySelectorAll(':scope > .katex-base')) {
    w = Math.max(w, em(base.getBoundingClientRect().right - x0));
    const strut = base.querySelector(':scope > .katex-strut')?.getBoundingClientRect();
    if (strut) { up = Math.max(up, em(y0 - strut.top)); down = Math.max(down, em(strut.bottom - y0)); }
  }
  rack.textContent = '';
  return { w, up, down, letters, outlines, bars };
}

let widths: CanvasRenderingContext2D | null = null;

/**
 * Lays out a text with formulas: `shown` is what it says now, `source` what was written, which a formula that cannot be read
 * shows. The words are in `font`, of `px`, on lines at least `line` apart; the formulas are of `size`.
 */
export function lay(shown: string, source: string, font: string, px: number, line: number, size: number): Laid {
  widths ??= document.createElement('canvas').getContext('2d')!;
  widths.font = font;
  const runs: Run[] = [], written = source.split('\n');
  // The base line of words whose middle is that of their line.
  const above = line / 2 + .35 * px;
  let w = 0, top = 0, ready = true, wrong: string | null = null;
  shown.split('\n').forEach((text, row) => {
    const parts = cut(text), sources = cut(written[row] ?? '');
    let x = 0, up = above, down = line - above;
    const mine: Run[] = [];
    parts.forEach((part, i) => {
      const found = part.math && !failed ? typeset(part.text) : undefined;
      if (found === null) ready = false;
      if (found && !('wrong' in found)) {
        mine.push({ x, y: 0, formula: found, size, digits: [...part.text.matchAll(VALUES)].map((m) => m[1].replace(/\D/g, '')) });
        x += found.w * size; up = Math.max(up, found.up * size + 2); down = Math.max(down, found.down * size + 2);
        return;
      }
      if (found) wrong ??= found.wrong;
      const words = !part.math ? part.text : found ? `$${sources[i]?.text ?? part.text}$` : plainly(`$${part.text}$`);
      // Spaces before the words are kept by their place, as an SVG does not write them.
      const bare = words.trimStart();
      x += widths!.measureText(words.slice(0, words.length - bare.length)).width;
      if (bare) mine.push({ x, y: 0, words: bare, size: px });
      x += widths!.measureText(bare).width;
    });
    for (const run of mine) run.y = top + up;
    runs.push(...mine);
    w = Math.max(w, x); top += up + down;
  });
  return { w, h: top, runs, ready, wrong };
}

/** What letters say now. */
export const said = (letters: Letters, digits: string[] = []): string => {
  if (!letters.value) return letters.text;
  let [which, i] = letters.value;
  return letters.text.replace(/\d/g, (zero) => digits[which]?.[i++] ?? zero);
};

/** Draws a laid-out text with its upper left corner at (x, y), in the colours and line width set; `outline` draws only the outlines. */
export function paint(context: CanvasRenderingContext2D, laid: Laid, x: number, y: number, font: string, outline = false): void {
  context.save();
  context.textAlign = 'left';
  context.textBaseline = 'alphabetic';
  const write = (text: string, tx: number, ty: number) => (outline ? context.strokeText(text, tx, ty) : context.fillText(text, tx, ty));
  const ink = context.fillStyle, thick = context.lineWidth;
  for (const run of laid.runs) {
    const left = x + run.x, base = y + run.y, { size, formula } = run;
    if (!formula) { context.font = font; write(run.words!, left, base); continue; }
    for (const { box: [bx, by, bw, bh], ink: own } of formula.bars) {
      // A line thinner than a pixel is drawn as one, as KaTeX does.
      const h = Math.max(1, bh * size), w = Math.max(1, bw * size);
      if (own) context.fillStyle = own;
      if (outline) context.strokeRect(left + bx * size, base + (by + bh / 2) * size - h / 2, w, h);
      else context.fillRect(left + bx * size, base + (by + bh / 2) * size - h / 2, w, h);
      if (own) context.fillStyle = ink;
    }
    for (const letters of formula.letters) {
      if (letters.ink) context.fillStyle = letters.ink;
      context.font = `${letters.look} ${letters.size * size}px ${letters.family}`;
      write(said(letters, run.digits), left + letters.x * size, base + letters.y * size);
      if (letters.ink) context.fillStyle = ink;
    }
    for (const { path, matrix: [a, b, c, d, e, f], clip, ink: own } of formula.outlines) {
      context.save();
      if (own) context.fillStyle = own;
      context.translate(left, base);
      context.scale(size, size);
      if (clip) { context.beginPath(); context.rect(...clip); context.clip(); }
      context.transform(a, b, c, d, e, f);
      if (outline) { context.lineWidth = thick / (size * Math.hypot(a, b)); context.stroke(path); } else context.fill(path);
      context.restore();
    }
  }
  context.restore();
}

/** Texts with formulas by their number: what was written. */
let sources: ReadonlyMap<number, string> = new Map();
export function setFormulaTexts(texts: ReadonlyMap<number, string>): void { sources = texts; }
/** What was written in the text `id`, if it has formulas. */
export const formulaSource = (id: number): string | undefined => sources.get(id);
/** By text and font, as a text can stand on the plane and in space. */
const laidOut = new Map<string, { key: string; laid: Laid }>();

/** The text `id` laid out as it reads now, or nothing if it has no formulas. */
export function laidText(id: number, shown: string, font: string, px: number, line: number, size: number): Laid | null {
  const source = sources.get(id);
  if (source === undefined) return null;
  const place = `${id} ${font}`, key = `${shown}\n${source}`, had = laidOut.get(place);
  if (had && had.key === key && had.laid.ready) return had.laid;
  const laid = lay(shown, source, font, px, line, size);
  laidOut.set(place, { key, laid });
  return laid;
}

/** The formulas of these texts, once all of them can be drawn. Waits `most` milliseconds. */
export async function formulasReady(settled: () => boolean, most = 3000): Promise<void> {
  if (settled()) return;
  await new Promise<void>((resolve) => {
    const stop = onFormulas(() => { if (settled()) done(); });
    const done = () => { stop(); clearTimeout(timer); resolve(); };
    const timer = setTimeout(done, most);
  });
}
