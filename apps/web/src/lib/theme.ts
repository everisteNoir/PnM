/**
 * The two looks of PnM. Space is the default: a black sky with stars, glass panels and constructions of light.
 * Manim draws like the Manim animation library: a pure black stage, flat strokes in its colours, Computer
 * Modern lettering, and its kinds of motion (Create, Write, FadeOut, the `smooth` rate function).
 */
import { loadMath } from './math';

export type Theme = 'space' | 'manim';

const KEY = 'pnm-theme';
/** How long the stage dips to black while one look gives way to the other. */
export const THEME_DIP_MS = 420;

let current: Theme = 'space';
const listeners = new Set<(theme: Theme) => void>();

/** Puts the look on the page before the first paint: the one given, else the saved one. Anything else saved (the old light theme) is Space. */
export function loadTheme(given: Theme | null): Theme {
  try { current = given ?? (window.localStorage.getItem(KEY) === 'manim' ? 'manim' : 'space'); } catch { current = 'space'; }
  apply();
  return current;
}

export const theme = (): Theme => current;
export const isManim = (): boolean => current === 'manim';

/** Told whenever the look changes; the returned function stops the telling. */
export function onTheme(listener: (theme: Theme) => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

function apply(): void {
  if (current === 'manim') {
    document.documentElement.dataset.theme = 'manim';
    // Its lettering is KaTeX's Computer Modern: fetched now, and everything is told again once the faces are in.
    void loadMath()
      .then(() => Promise.all(['16px KaTeX_Main', 'italic 16px KaTeX_Math'].map((face) => document.fonts.load(face))))
      .then(() => { if (current === 'manim') for (const listener of listeners) listener(current); })
      .catch(() => { /* The fallback faces are drawn instead. */ });
  } else {
    delete document.documentElement.dataset.theme;
  }
}

/** Changes the look: the stage dips to black, the look changes while it is dark, and the stage comes back. */
export function setTheme(next: Theme): void {
  if (next === current) return;
  const veil = document.createElement('div');
  veil.className = 'theme-veil';
  veil.setAttribute('aria-hidden', 'true');
  veil.style.animationDuration = `${THEME_DIP_MS}ms`;
  document.body.append(veil);
  veil.addEventListener('animationend', () => veil.remove(), { once: true });
  window.setTimeout(() => {
    current = next;
    apply();
    try { window.localStorage.setItem(KEY, next); } catch { /* Storage may be unavailable. */ }
    for (const listener of listeners) listener(next);
  }, THEME_DIP_MS / 2);
}

/** Manim's `smooth` rate function: a sigmoid with inflection 10, rescaled to run from 0 to 1. */
export function smooth(t: number): number {
  const s = (x: number) => 1 / (1 + Math.exp(-x));
  const error = s(-5);
  return Math.min(1, Math.max(0, (s(10 * (t - .5)) - error) / (1 - 2 * error)));
}
