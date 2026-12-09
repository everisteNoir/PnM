import { drawConstruction, setCircleGeometries, type CanvasView } from './renderer';
import type { PnmEngine, PointPositions, StraightGeometries } from './types';

/**
 * Builds a deterministic scene of roughly `count` objects (half points, half segments/circles) and
 * times full redraws while panning and zooming. Result is logged and returned as a one-line summary.
 * Open the app with `?bench=100`, `?bench=1000` or `?bench=10000`.
 */
export function runBenchmark(
  engine: PnmEngine,
  canvas: HTMLCanvasElement,
  count: number,
  readPositions: (flat: ArrayLike<number>) => PointPositions,
  readStraights: (flat: ArrayLike<number>) => StraightGeometries,
): string {
  engine.reset();
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const pointCount = Math.max(2, Math.floor(count / 2));
  const ids: number[] = [];
  const built = performance.now();
  for (let i = 0; i < pointCount; i++) ids.push(engine.add_point((random() - .5) * 40, (random() - .5) * 24));
  for (let i = 0; i + 1 < pointCount && i < count - pointCount; i++) {
    if (i % 3 === 2) engine.add_circle(ids[i], ids[i + 1]); else engine.add_segment(ids[i], ids[i + 1]);
  }
  const buildMs = performance.now() - built;

  const snapshot = engine.snapshot();
  const positions = readPositions(engine.point_positions());
  const straights = readStraights(engine.straight_geometries());
  const flat = engine.circle_geometries();
  const circles = new Map<number, { center: { x: number; y: number }; radius: number }>();
  for (let i = 0; i + 3 < flat.length; i += 4) circles.set(flat[i], { center: { x: flat[i + 1], y: flat[i + 2] }, radius: flat[i + 3] });
  setCircleGeometries(circles);
  const frames = 120;
  const times: number[] = [];
  for (let frame = 0; frame < frames; frame++) {
    const view: CanvasView = { x: Math.sin(frame / 12) * 220, y: Math.cos(frame / 15) * 140, zoom: 1 + Math.sin(frame / 20) * .5 };
    const start = performance.now();
    drawConstruction(canvas, snapshot, positions, straights, null, { showGrid: true, showAxes: true }, view);
    times.push(performance.now() - start);
  }
  times.sort((a, b) => a - b);
  const mean = times.reduce((sum, t) => sum + t, 0) / frames;
  const summary = `bench ${snapshot.objects.length} objects · canvas ${canvas.clientWidth}×${canvas.clientHeight}@${window.devicePixelRatio}x · build ${buildMs.toFixed(0)} ms · draw mean ${mean.toFixed(2)} ms · p95 ${times[Math.floor(frames * .95)].toFixed(2)} ms`;
  console.info(summary);
  return summary;
}
