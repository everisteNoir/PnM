import { cubicOut } from 'svelte/easing';

interface GlideOptions { y?: number; from?: number; duration?: number; }

/**
 * Enter/leave motion shared by every panel, chip and popover: fades and scales (and slides when `y`
 * is not 0) with the app's easing. It uses the individual `scale` and `translate` properties, so it
 * never fights a `transform` the element is positioned with; pass `y: 0` for elements that already
 * use `translate` to centre themselves.
 */
export function glide(_node: Element, { y = 10, from = 0.96, duration = 260 }: GlideOptions = {}) {
  return {
    duration,
    easing: cubicOut,
    css: (t: number, u: number) => `opacity:${t};scale:${from + (1 - from) * t};${y ? `translate:0 ${u * y}px;` : ''}`,
  };
}

/** Opens or closes a place in a row: what stands beside it slides along instead of jumping. `gap` is the
 * space the row puts between its places, which closes with it. */
export function unfold(node: Element, { duration = 320, gap = 0 }: { duration?: number; gap?: number } = {}) {
  const width = (node as HTMLElement).offsetWidth;
  return {
    duration,
    easing: cubicOut,
    css: (t: number, u: number) => `width:${t * width}px;margin-right:${-u * gap}px;min-width:0;opacity:${t};scale:${.5 + .5 * t};${t < 1 ? 'overflow:clip;' : ''}`,
  };
}
