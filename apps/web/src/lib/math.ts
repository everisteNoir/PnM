/**
 * Mathematical notation, typeset with KaTeX. Text marks its formulas with `$…$`.
 *
 * KaTeX is kept off the startup path: it is a chunk of its own, fetched the first time a formula is shown or
 * when the browser is next idle, whichever comes first. Only the woff2 fonts are shipped (every browser PnM
 * runs in reads them), with `font-display: swap`, and each formula is typeset once and remembered.
 */
import type katexModule from 'katex';

type Katex = typeof katexModule;

/** The woff2 font files, by name, as the URLs the bundle serves them at. */
const FONTS = import.meta.glob('../../node_modules/katex/dist/fonts/*.woff2', { query: '?url', import: 'default', eager: true }) as Record<string, string>;

let katex: Katex | null = null;
let loading: Promise<Katex> | null = null;
/** Typeset formulas by their source; a formula KaTeX cannot read keeps its source, in `null`. */
const typeset = new Map<string, string | null>();
/** At most this many formulas are remembered: the guide and the panels use a few hundred. */
const MOST_REMEMBERED = 2000;

/** KaTeX's style sheet with each font reduced to its woff2 file. */
function styleSheet(css: string): string {
  const url = new Map(Object.entries(FONTS).map(([path, href]) => [path.slice(path.lastIndexOf('/') + 1), href]));
  return css.replace(/src:url\(fonts\/([^)]+\.woff2)\)[^;}]*/g, (whole, file: string) => {
    const href = url.get(file);
    return href ? `src:url(${href}) format("woff2")` : whole;
  });
}

/** Fetches KaTeX and its style once; later calls share the same promise. */
export function loadMath(): Promise<Katex> {
  loading ??= Promise.all([import('katex'), import('katex/dist/katex-swap.min.css?raw')]).then(([module, css]) => {
    const style = document.createElement('style');
    style.dataset.katex = '';
    style.textContent = styleSheet(css.default);
    document.head.append(style);
    katex = module.default;
    return katex;
  });
  return loading;
}

/**
 * Starts fetching KaTeX once the page has loaded, a little after, when the browser has nothing else to do, so
 * that it never competes with the engine starting up and the first formula is still ready when shown. Then comes `also`.
 */
export function prefetchMath(also: () => void): void {
  const idle = (window as Window & { requestIdleCallback?: (run: () => void, options?: { timeout: number }) => number }).requestIdleCallback;
  const run = (): void => { void loadMath(); also(); };
  const later = () => setTimeout(() => (idle ? idle(run, { timeout: 4000 }) : run()), 1500);
  if (document.readyState === 'complete') later();
  else window.addEventListener('load', later, { once: true });
}

export function mathReady(): boolean {
  return katex !== null;
}

/** The HTML of the formula `tex`, or `null` before KaTeX is loaded or when it cannot read it. */
export function renderMath(tex: string): string | null {
  if (!katex) return null;
  const known = typeset.get(tex);
  if (known !== undefined) return known;
  let html: string | null;
  try {
    html = katex.renderToString(tex, { throwOnError: false, strict: 'ignore', trust: false, output: 'htmlAndMathml' });
  } catch {
    html = null;
  }
  if (typeset.size >= MOST_REMEMBERED) typeset.clear();
  typeset.set(tex, html);
  return html;
}

export interface MathPart { math: boolean; text: string }

const parsed = new Map<string, MathPart[]>();

/** `text` cut into plain runs and formulas: a formula is between two `$`; `\$` is a dollar sign. */
export function mathParts(text: string): MathPart[] {
  const known = parsed.get(text);
  if (known) return known;
  const parts: MathPart[] = [];
  let run = '';
  let math = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '\\' && text[i + 1] === '$' && !math) { run += '$'; i++; continue; }
    if (c === '$') {
      if (run) parts.push({ math, text: run });
      run = '';
      math = !math;
      continue;
    }
    run += c;
  }
  // An unclosed formula is shown as written.
  if (run) parts.push(math ? { math: false, text: `$${run}` } : { math, text: run });
  if (parsed.size >= MOST_REMEMBERED) parsed.clear();
  parsed.set(text, parts);
  return parts;
}

export function hasMath(text: string): boolean {
  return text.includes('$');
}

const SYMBOLS: Record<string, string> = {
  infty: '∞', cdot: '·', le: '≤', leq: '≤', ge: '≥', geq: '≥', ne: '≠', pi: 'π', kappa: 'κ', sigma: 'σ', tau: 'τ',
  phi: 'φ', varphi: 'φ', theta: 'θ', alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', Delta: 'Δ', ell: 'ℓ', to: '→',
  sqrt: '√', pm: '±', times: '×', sim: '~', ln: 'ln', sinh: 'sinh', cosh: 'cosh', arccos: 'arccos', arcosh: 'arcosh',
  quad: ' ', qquad: '  ', lvert: '|', rvert: '|', lVert: '‖', rVert: '‖', Vert: '‖', mid: '|', frac: '', tfrac: '', dfrac: '',
  left: '', right: '', mathrm: '', text: '', operatorname: '', bar: '', top: 'ᵀ', approx: '≈', partial: '∂',
};

/**
 * A plain reading of `tex`, for the moment before KaTeX arrives and for places that take no markup (a
 * tooltip, an accessible name): `\infty` becomes ∞, `^2` becomes ², braces go.
 */
export function plainMath(tex: string): string {
  const sup: Record<string, string> = { '0': '⁰', '1': '¹', '2': '²', '3': '³', '4': '⁴', n: 'ⁿ', '-': '⁻', T: 'ᵀ' };
  const sub: Record<string, string> = { '0': '₀', '1': '₁', '2': '₂', '3': '₃' };
  return tex
    .replace(/\\([a-zA-Z]+)\s?/g, (_, name: string) => SYMBOLS[name] ?? name)
    .replace(/\\([,;!: ])/g, ' ')
    .replace(/\^\{?([0-9nT-])\}?/g, (_, c: string) => sup[c] ?? `^${c}`)
    .replace(/_\{([^}]*)\}|_(.)/g, (_, group: string | undefined, one: string | undefined) => [...(group ?? one ?? '')].map((c) => sub[c] ?? c).join(''))
    .replace(/[{}]/g, '');
}

/** `text` with its formulas read plainly, for attributes. */
export function plainText(text: string): string {
  return hasMath(text) ? mathParts(text).map((part) => (part.math ? plainMath(part.text) : part.text)).join('') : text;
}
