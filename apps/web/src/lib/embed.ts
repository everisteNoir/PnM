import { MAX_IMPORT_BYTES } from './files';
import type { Theme } from './theme';

/**
 * What the address asks for: a figure to open (`src`), the bare page for an iframe (`embed=1`) and how the figure is
 * first shown (`view`, `grid`, `axes`, `theme`, and `bg` in an iframe). Read once, as the page loads. See docs/EMBEDDING.md.
 */
const query = new URLSearchParams(window.location.search);

/** Shown inside another page: only the figure, its sliders and three buttons; nothing is kept on the device. */
export const embedded = query.get('embed') === '1';
/** The address of the figure to open. */
export const source = query.get('src');
/** Opened by a link: neither the landing page nor the draft from last time comes first. */
export const linked = embedded || source !== null;

const given = (name: string): string | null => (linked ? query.get(name) : null);
const onOff = (name: string): boolean | null => (given(name) === '1' ? true : given(name) === '0' ? false : null);
const look = given('theme');
const ground = embedded ? given('bg') : null;
/** How the figure is first shown; `null` where the address says nothing. */
export const asked = {
  space: given('view') === '3d',
  grid: onOff('grid'),
  axes: onOff('axes'),
  theme: look === 'space' || look === 'manim' ? (look as Theme) : null,
  /** The colour of the page around the frame, as `#rrggbb`. The script in index.html paints it before this is there. */
  ground: ground && /^[0-9a-f]{6}$/i.test(ground) ? `#${ground}` : null,
};

/** Embedded, the wheel scrolls the page around the frame, and zooms the figure only with Ctrl or Cmd held. */
export const scrollsPage = (event: WheelEvent): boolean => embedded && !event.ctrlKey && !event.metaKey;

/** Fetches the figure at `address`; what is wrong with it is told in the error. */
export async function fetchFigure(address: string): Promise<File> {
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
  const parts: BlobPart[] = [];
  const reader = response.body?.getReader();
  for (let size = 0; reader; ) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_IMPORT_BYTES) {
      void reader.cancel();
      throw new Error(`The file is too large (maximum ${MAX_IMPORT_BYTES / (1024 * 1024)} MiB)`);
    }
    parts.push(value);
  }
  let name = url.pathname.slice(url.pathname.lastIndexOf('/') + 1);
  try { name = decodeURIComponent(name); } catch { /* A stray % is part of the name. */ }
  return new File(parts, name || 'figure.json');
}

/** The figure has become the reader's own and is in the draft: reloading the page brings that back, not the link. */
export function forgetLink(): void {
  const url = new URL(window.location.href);
  if (!url.searchParams.has('src')) return;
  for (const name of ['src', 'view', 'grid', 'axes', 'theme']) url.searchParams.delete(name);
  window.history.replaceState(window.history.state, '', url);
}
