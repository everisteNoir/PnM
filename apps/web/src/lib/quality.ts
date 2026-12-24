/**
 * Adaptive drawing quality. A canvas only records commands, so the real cost of a frame (rasterising wide strokes)
 * shows up not as time spent in our drawing code but as how long the display takes to be ready for the next one.
 * When drawn frames keep taking longer than ~28 fps allows, the glows fade away, and so does the sky behind the
 * drawing, until the motion stops; then they fade back. The dissolve at the screen edge is never part of this.
 * Fast machines never leave full quality, however seldom they are asked to draw.
 */
import { onLight } from './ground';
import { isManim } from './theme';

const IDLE_GAP = 500; // ms between drawn frames: the earlier ones say nothing about this one
const STALL = 10000;  // longer than this is a suspended machine, not a slow drawing
const SLOW_GAP = 36;  // smoothed ms a frame may take before it counts as slow
const SLOW_FRAMES = 8; // a few slow frames, as when the plane bends, are not lag
const SLOW_MS = 300;  // ...unless together they already took this long (one huge scene can take seconds a frame)
const CALM_MS = 900;  // this long without a frame and the lag is over
const FADE_MS = 450;  // how long the glows take to go and to come back
const FULL = onLight ? .35 : 1; // on a light ground a glow is a shade in the colour of the ink, and a strong one would be a smudge

let lastEnd = 0;
let smoothed = 16;
let run = 0;
let slowMs = 0;
/** When the page last came back into view: a frame that spans a hidden page says nothing about drawing. */
let shownAt = -Infinity;
if (typeof document !== 'undefined') document.addEventListener('visibilitychange', () => { if (!document.hidden) shownAt = performance.now(); });
let lagging = false;
let from = 1;
let since = -Infinity;
let timer: ReturnType<typeof setTimeout> | undefined;
const listeners = new Set<(lagging: boolean) => void>();

/** Told when lag sets in and when it is over; the returned function stops the telling. */
export function onLag(listener: (lagging: boolean) => void): () => void {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

/** How strongly glows are drawn just now, from `FULL` (all there) to 0 (gone while the machine lags). The Manim theme
 *  has none: its strokes are flat. */
export function glow(now = performance.now()): number {
  if (isManim()) return 0;
  const t = Math.min(1, Math.max(0, (now - since) / FADE_MS));
  return FULL * (from + ((lagging ? 0 : 1) - from) * t);
}

/** True while the glows are on their way out or back, so more frames are wanted. */
export function glowMoving(now = performance.now()): boolean {
  return now - since < FADE_MS;
}

/** True while the costly passes that are not glows (hidden lines in 3D) should be skipped. */
export function lowQuality(): boolean {
  return lagging;
}

function change(next: boolean): void {
  const now = performance.now();
  from = glow(now) / FULL;
  lagging = next;
  since = now;
  for (const listener of listeners) listener(next);
}

function calm(): void {
  clearTimeout(timer);
  timer = setTimeout(() => { smoothed = 16; run = 0; slowMs = 0; change(false); }, CALM_MS);
}

/** How long one drawn frame took to be followed by the display's next one. */
function measure(at: number, took: number): void {
  // Frames that only bring the glows back are not the person's motion: a slow one must not take them away again.
  if (lagging || at - since < FADE_MS + IDLE_GAP || took > STALL || shownAt >= at || document.hidden) return;
  // Idle time is the gap from the end of the last frame, so frames that each take seconds still follow one another.
  if (at - lastEnd > IDLE_GAP) { smoothed = 16; run = 0; slowMs = 0; }
  lastEnd = at + took;
  smoothed = smoothed * .7 + took * .3;
  if (smoothed > SLOW_GAP) { run++; slowMs += took; } else { run = 0; slowMs = 0; }
  if (run >= SLOW_FRAMES || (run >= 2 && slowMs >= SLOW_MS)) { change(true); calm(); }
}

/** Call once per drawn frame with its animation timestamp. */
export function noteFrame(now: number): void {
  // It stays reduced for the rest of the motion: faster frames are the result of the reduction, not a reason to undo it.
  if (lagging) { calm(); return; }
  requestAnimationFrame((next) => measure(now, next - now));
}

/** Reduced quality at once, faded all the way (for benchmarks). */
export function forceLag(): void {
  change(true);
  since = -Infinity;
}

/** Back to full quality with no history (for tests and benchmarks). */
export function resetQuality(): void {
  clearTimeout(timer);
  if (lagging) change(false);
  lastEnd = 0; smoothed = 16; run = 0; slowMs = 0; from = 1; since = -Infinity;
}
