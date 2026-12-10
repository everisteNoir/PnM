import { drawConstruction, hitTestCurve, invalidateImplicit, setCircleGeometries, setFunctionSampler, setImplicitSampler, type CanvasView } from './renderer';
import { noteFrame, resetQuality } from './quality';
import type { PnmEngine, PointPositions, StraightGeometries } from './types';

interface Stats { mean: number; p50: number; p95: number; }
function stats(times: number[]): Stats {
  const sorted = [...times].sort((a, b) => a - b);
  const at = (q: number) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * q))];
  return { mean: times.reduce((sum, t) => sum + t, 0) / times.length, p50: at(.5), p95: at(.95) };
}
const fmt = (s: Stats) => `mean ${s.mean.toFixed(2)} / p50 ${s.p50.toFixed(2)} / p95 ${s.p95.toFixed(2)} ms`;
function time(runs: number, work: (i: number) => void): Stats {
  const times: number[] = [];
  for (let i = 0; i < runs; i++) {
    const start = performance.now();
    work(i);
    times.push(performance.now() - start);
  }
  return stats(times);
}

/**
 * Builds deterministic scenes and times them. Open the app with `?bench=100`, `?bench=1000` or `?bench=10000`
 * (roughly that many objects). Measured, each on its own line in the console and joined in the status line:
 * startup (time from navigation to the engine being ready), scene build, full redraw while panning and zooming,
 * point-drag latency (move + the per-event geometry refresh), curve scenes (20 functions + 5 equations) while
 * panning inside the sampled box, while zooming (resamples every frame) and hover hit-testing on them.
 */
export function runBenchmark(
  engine: PnmEngine,
  canvas: HTMLCanvasElement,
  count: number,
  readPositions: (flat: ArrayLike<number>) => PointPositions,
  readStraights: (flat: ArrayLike<number>) => StraightGeometries,
  dragStep: (id: number, x: number, y: number) => void,
): string {
  const lines: string[] = [];
  const report = (line: string) => { lines.push(line); console.info(`bench · ${line}`); };
  const startupMs = performance.now(); // since navigation: includes page load, WASM fetch/compile and init
  // Time spent inside the engine's samplers, so a frame can be split into sampling and everything else.
  let samplerMs = 0, functionMs = 0, implicitMs = 0;
  setFunctionSampler((id, a, b, n) => { const t = performance.now(); try { return engine.function_samples(id, a, b, n); } catch { return null; } finally { const d = performance.now() - t; samplerMs += d; functionMs += d; } });
  setImplicitSampler((id, x0, y0, x1, y1, cols, rows) => { const t = performance.now(); try { return engine.implicit_segments(id, x0, y0, x1, y1, cols, rows); } finally { const d = performance.now() - t; samplerMs += d; implicitMs += d; } });
  // A canvas only records commands until it is read back; reading one pixel forces the real rasterisation into the timing.
  const flush = () => { canvas.getContext('2d')?.getImageData(0, 0, 1, 1); };
  const environment = `canvas ${canvas.clientWidth}×${canvas.clientHeight}@${window.devicePixelRatio}x`;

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

  let snapshot = engine.snapshot();
  const positions = readPositions(engine.point_positions());
  const straights = readStraights(engine.straight_geometries());
  const flat = engine.circle_geometries();
  const circles = new Map<number, { center: { x: number; y: number }; radius: number }>();
  for (let i = 0; i + 3 < flat.length; i += 4) circles.set(flat[i], { center: { x: flat[i + 1], y: flat[i + 2] }, radius: flat[i + 3] });
  setCircleGeometries(circles);
  const display = { showGrid: true, showAxes: true };

  report(`${snapshot.objects.length} objects · ${environment} · startup ${startupMs.toFixed(0)} ms · build ${buildMs.toFixed(0)} ms`);
  const redraw = time(120, (frame) => {
    const view: CanvasView = { x: Math.sin(frame / 12) * 220, y: Math.cos(frame / 15) * 140, zoom: 1 + Math.sin(frame / 20) * .5 };
    drawConstruction(canvas, snapshot, positions, straights, null, display, view);
  });
  report(`redraw pan+zoom: ${fmt(redraw)}`);

  // Dragging a point: what one pointer-move costs (WASM move + geometry refresh), 200 moves.
  const target = ids[0];
  const drag = time(200, (i) => dragStep(target, Math.sin(i / 8) * 6, Math.cos(i / 11) * 4));
  report(`point drag, per event: ${fmt(drag)}`);

  // Curves: 20 functions and 5 equations in an otherwise empty document.
  engine.reset();
  for (let k = 1; k <= 20; k++) engine.add_function(`sin(${k} * x) / ${k} + ${k % 5}`);
  const equations = ['x^2 + y^2 = 9', 'x*y = 2', '(x - 2)^2 + y^2 = 4', 'y^2 = x^3 - 3*x + 2', 'sin(x) + cos(y) = 1'];
  for (const text of equations) engine.add_formula(text);
  snapshot = engine.snapshot();
  const noPositions: PointPositions = new Map();
  const noStraights: StraightGeometries = new Map();
  setCircleGeometries(new Map());
  invalidateImplicit();
  const first = time(1, () => drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: 0, y: 0, zoom: 1 }));
  report(`curves first draw (samples everything): ${fmt(first)}`);
  const pan = time(120, (frame) => drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: Math.sin(frame / 10) * 60, y: Math.cos(frame / 13) * 40, zoom: 1 }));
  report(`curves pan within the sampled box: ${fmt(pan)}`);
  const zoomFrame = (frame: number) => drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: 0, y: 0, zoom: 1 + frame * .01 });
  samplerMs = functionMs = implicitMs = 0;
  const zoom = time(60, zoomFrame);
  const zoomSampling = samplerMs / 60;
  report(`curves zoom (resamples each frame): ${fmt(zoom)} · engine sampling ${zoomSampling.toFixed(2)} ms/frame (functions ${(functionMs / 60).toFixed(2)}, equations ${(implicitMs / 60).toFixed(2)})`);
  const zoomRaster = time(60, (frame) => { zoomFrame(frame); flush(); });
  report(`curves zoom incl. rasterisation: ${fmt(zoomRaster)}`);
  const panRaster = time(120, (frame) => { drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: Math.sin(frame / 10) * 60, y: Math.cos(frame / 13) * 40, zoom: 1 }); flush(); });
  report(`curves pan incl. rasterisation: ${fmt(panRaster)}`);
  // The same pan with adaptive quality engaged (what a slow machine gets while moving): no halo, no edge fade.
  resetQuality();
  const t0 = performance.now() + 1e7;
  for (let i = 0; i < 4; i++) noteFrame(t0 + i * 90);
  const panReduced = time(120, (frame) => { drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: Math.sin(frame / 10) * 60, y: Math.cos(frame / 13) * 40, zoom: 1 }); flush(); });
  resetQuality();
  report(`curves pan incl. rasterisation, reduced quality: ${fmt(panReduced)}`);
  const hover = time(200, (i) => hitTestCurve(snapshot, noPositions, noStraights, 100 + (i * 7) % 400, 100 + (i * 5) % 300, canvas.clientWidth, canvas.clientHeight, 8, { x: 0, y: 0, zoom: 1 }));
  report(`curves hover hit-test: ${fmt(hover)}`);

  return lines.join(' | ');
}
