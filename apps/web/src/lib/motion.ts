import { cubicInOut, cubicOut } from 'svelte/easing';
import { slide } from 'svelte/transition';

interface GlideOptions { y?: number; from?: number; duration?: number; }

/**
 * Enter/leave motion shared by every panel, chip and popover: fades and scales (and slides when `y`
 * is not 0) with the app's easing. It uses the individual `scale` and `translate` properties, so it
 * never fights a `transform` the element is positioned with; pass `y: 0` for elements that already
 * use `translate` to centre themselves.
 */
export function glide(node: Element, { y = 10, from = 0.96, duration = 260 }: GlideOptions = {}) {
  // An element centred with `translate: -50% 0` keeps that while it slides; replacing it would shift it sideways
  // for the length of the transition and drop it back at the end.
  const [x = '0px', rest = '0px'] = y ? getComputedStyle(node).translate.split(' ') : [];
  const base = x === 'none' ? '0px' : x;
  return {
    duration,
    easing: cubicOut,
    css: (t: number, u: number) => `opacity:${t};scale:${from + (1 - from) * t};${y ? `translate:${base} calc(${rest} + ${u * y}px);` : ''}`,
  };
}

/** Opens or closes a place in a row: what stands beside it slides along instead of jumping. `gap` is the
 * space the row puts between its places, which closes with it. */
export function unfold(node: Element, { duration = 320, gap = 0 }: { duration?: number; gap?: number } = {}) {
  const width = (node as HTMLElement).offsetWidth;
  const style = getComputedStyle(node);
  const [left, right] = [parseFloat(style.paddingLeft), parseFloat(style.paddingRight)];
  return {
    duration,
    easing: cubicOut,
    css: (t: number, u: number) => `width:${t * width}px;padding-inline:${t * left}px ${t * right}px;margin-right:${-u * gap}px;min-width:0;opacity:${t};scale:${.5 + .5 * t};${t < 1 ? 'overflow:clip;' : ''}`,
  };
}

/** Opens or closes the second half of a panel whose halves stand side by side: the first one gets its room, and it is seen only
 * while there is enough of it. Where they stand one above the other it slides. */
export function beside(node: Element) {
  if (getComputedStyle(node.parentElement!).display !== 'flex') return slide(node, { duration: 320 });
  const style = getComputedStyle(node), [margin, padding] = [parseFloat(style.marginLeft), parseFloat(style.paddingLeft)];
  return {
    duration: 420,
    easing: cubicInOut,
    css: (t: number) => `flex-basis:calc(${t} * (50% - ${margin}px));margin-left:${t * margin}px;padding-left:${t * padding}px;border-left-width:${t}px;opacity:${Math.max(0, 2 * t - 1)};`,
  };
}

/** Grows out of the foot of the element, or shrinks back into it: the curvature panel and the pill it folds into. */
export function grow(node: Element, { duration = 260, from = 0.4 }: { duration?: number; from?: number } = {}) {
  return {
    duration,
    easing: cubicOut,
    css: (t: number) => `opacity:${t};scale:${from + (1 - from) * t};transform-origin:50% 100%;`,
  };
}

/** How long the picture of before takes to fade into the one that has replaced it. */
export const CROSSFADE_MS = 420;

/** Slow, fast, slow: how the plane travels to a curvature. */
export const eased = (t: number) => t * t * (3 - 2 * t);
