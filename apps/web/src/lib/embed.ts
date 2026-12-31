import { MAX_IMPORT_BYTES } from './files';
import type { Theme } from './theme';

/**
 * What the address asks for: a figure to open (`src`, or `#figure=` with all of it packed), the bare page for an iframe
 * (`embed=1`) and how the figure is first shown (`view`, `grid`, `axes`, `theme`, `fold`, `crease`, `arrows`, `dual`, and `bg`,
 * `scale` and `controls` in an iframe). Read once, as the page loads. See docs/EMBEDDING.md.
 */
const query = new URLSearchParams(window.location.search);

/** Shown inside another page: only the figure, its sliders and a few buttons; nothing is kept on the device. */
export const embedded = query.get('embed') === '1';
/** The address of the figure to open. */
export const source = query.get('src');
/** The figure itself, packed: what stands after the `#` of an address stays in the browser. */
const packed = /[#&]figure=([\w-]+)/.exec(window.location.hash)?.[1] ?? null;
/** Opened by a link: neither the landing page nor the draft from last time comes first. */
export const linked = embedded || source !== null || packed !== null;

const given = (name: string): string | null => (linked ? query.get(name) : null);
const onOff = (name: string): boolean | null => (given(name) === '1' ? true : given(name) === '0' ? false : null);
const within = (name: string, least: number, most: number): number | null => { const value = parseFloat(given(name) ?? ''); return value >= least && value <= most ? value : null; };
const look = given('theme');
const ground = embedded ? given('bg') : null;
/** How the figure is first shown; `null` where the address says nothing. */
export const asked = {
  space: given('view') === '3d',
  grid: onOff('grid'),
  axes: onOff('axes'),
  theme: look === 'space' || look === 'manim' ? (look as Theme) : null,
  /** How far paper with creases is folded, along which crease if it is one alone, and whether arrows show the way. */
  fold: within('fold', 0, 1) ?? 0,
  crease: within('crease', 1, 2 ** 32 - 1),
  arrows: given('arrows') === '1',
  /** Whether an iframe has the panel of the geometry, with its sliders and switches; without a word paper has it. */
  controls: embedded ? onOff('controls') : null,
  /** Whether a projective figure has its dual beside it. */
  dual: given('dual') === '1',
  /** The colour of the page around the frame, as `#rrggbb`. The script in index.html paints it before this is there. */
  ground: ground && /^[0-9a-f]{6}$/i.test(ground) ? `#${ground}` : null,
};
/** How much larger than its own pixels the page around the frame shows it, as a slide that fills the screen does. */
const enlarged = (embedded && within('scale', 1, 3)) || 1;
/** The pixels of the screen in one of the page. */
export const pixelRatio = (): number => (window.devicePixelRatio || 1) * enlarged;

/** Embedded, the wheel scrolls the page around the frame, and zooms the figure only with Ctrl or Cmd held. */
export const scrollsPage = (event: WheelEvent): boolean => embedded && !event.ctrlKey && !event.metaKey;

/** All that comes out of a stream, up to the size of the largest file that is opened. */
async function collect(stream: ReadableStream<Uint8Array> | null): Promise<BlobPart[]> {
  const parts: BlobPart[] = [];
  const reader = stream?.getReader();
  for (let size = 0; reader; ) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_IMPORT_BYTES) {
      void reader.cancel();
      throw new Error(`The file is too large (maximum ${MAX_IMPORT_BYTES / (1024 * 1024)} MiB)`);
    }
    parts.push(value as BlobPart);
  }
  return parts;
}

/** The figure the address names or holds. */
export async function linkedFigure(): Promise<File> {
  if (packed === null) {
    if (!source) throw new Error('The link names no figure (src)');
    return fetchFigure(source);
  }
  let parts: BlobPart[];
  try {
    const bytes = Uint8Array.from(atob(packed.replaceAll('-', '+').replaceAll('_', '/')), (letter) => letter.charCodeAt(0));
    parts = await collect(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')));
  } catch { throw new Error('The figure in this link is not whole: copy the link again'); }
  return new File(parts, 'figure.pnm.json');
}

/** The line of HTML that puts a figure on another page. Its address holds the whole figure, so no file has to lie anywhere. */
export async function embedCode(json: string, shown: Record<string, string>): Promise<string> {
  const bytes = new Uint8Array(await new Response(new Blob([json]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer());
  const text = btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join('')).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
  const options = new URLSearchParams({ embed: '1', ...shown }).toString().replaceAll('&', '&amp;');
  return `<iframe src="${window.location.origin}${window.location.pathname}?${options}#figure=${text}" title="A figure made with PnM" width="100%" height="420" style="border: 0"></iframe>`;
}

/** Fetches the figure at `address`; what is wrong with it is told in the error. */
async function fetchFigure(address: string): Promise<File> {
  let url: URL;
  try { url = new URL(address); } catch { throw new Error('Its address is not a full web address'); }
  const local = url.hostname === 'localhost' || url.hostname === '127.0.0.1';
  if (url.protocol !== 'https:' && !(local && url.protocol === 'http:')) throw new Error('Only https addresses can be opened');
  let response: Response;
  try {
    response = await fetch(url, { credentials: 'omit' });
  } catch {
    throw new Error(`${url.host} cannot be reached, or does not let other sites read this file (CORS)`);
  }
  if (!response.ok) throw new Error(`${url.host} answered with error ${response.status}`);
  const parts = await collect(response.body);
  let name = url.pathname.slice(url.pathname.lastIndexOf('/') + 1);
  try { name = decodeURIComponent(name); } catch { /* A stray % is part of the name. */ }
  return new File(parts, name || 'figure.json');
}

/** The figure has become the reader's own and is in the draft: reloading the page brings that back, not the link. */
export function forgetLink(): void {
  const url = new URL(window.location.href);
  if (!url.searchParams.has('src') && packed === null) return;
  url.hash = '';
  for (const name of ['src', 'view', 'grid', 'axes', 'theme', 'fold', 'crease', 'arrows', 'dual']) url.searchParams.delete(name);
  window.history.replaceState(window.history.state, '', url);
}
