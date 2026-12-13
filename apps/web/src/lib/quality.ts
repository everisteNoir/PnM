/**
 * Adaptive drawing quality. A canvas only records commands, so the real cost of a frame (rasterising wide strokes)
 * shows up as the gap between animation frames, not as time spent in our drawing code. When frames keep arriving
 * slower than ~28 fps the decorative passes (the soft halo of curves and the fade at the screen edge) are skipped
 * until the motion stops; one full-quality frame is then drawn. Fast machines never leave full quality.
 */
const IDLE_GAP = 250; // ms without a frame: the motion has stopped
const SLOW_GAP = 36;  // smoothed ms between frames above which quality drops

let last = 0;
let smoothed = 16;
let slow = false;
let held = false;
let skipped = false;

/** Call once per animation frame with its timestamp. */
export function noteFrame(now: number): void {
  const gap = now - last;
  last = now;
  if (gap > IDLE_GAP) { smoothed = 16; slow = false; return; } // a new interaction starts at full quality
  smoothed = smoothed * .7 + gap * .3;
  // It stays reduced for the rest of the interaction: faster frames are the result of the reduction, not a reason to undo it.
  if (smoothed > SLOW_GAP) slow = true;
}

/** True while decorative passes should be skipped. */
export function lowQuality(): boolean {
  if (!slow || held) return false;
  skipped = true;
  return true;
}

/** True once if the last frames were drawn reduced, so a full-quality frame should follow when the motion stops. */
export function takeSkipped(): boolean {
  const was = skipped;
  skipped = false;
  return was;
}

/** Runs `draw` at full quality regardless of speed. */
export function drawFull(draw: () => void): void {
  held = true;
  try { draw(); } finally { held = false; }
}

/** Back to full quality with no history (for tests and benchmarks). */
export function resetQuality(): void {
  last = 0; smoothed = 16; slow = false; held = false; skipped = false;
}
