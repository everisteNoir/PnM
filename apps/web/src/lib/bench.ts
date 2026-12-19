import { drawConstruction, hitTestCurve, invalidateImplicit, setCircleGeometries, setFunctionSampler, setImplicitSampler, type CanvasView } from './renderer';
import { forceLag, resetQuality } from './quality';
import { Viewer3D, type SpaceData, type Vec3 } from './viewer3d';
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

  // The WASM boundary: what a refresh after an edit pays to bring the document and its geometry over.
  report(`boundary · snapshot as JS objects (serde-wasm-bindgen): ${fmt(time(40, () => { snapshot = engine.snapshot(); }))}`);
  report(`boundary · same document as JSON text + JSON.parse: ${fmt(time(40, () => JSON.parse(engine.to_json())))}`);
  report(`boundary · geometry arrays (points, straights, circles, arcs, conics): ${fmt(time(200, () => {
    engine.point_positions(); engine.straight_geometries(); engine.circle_geometries(); engine.arc_geometries(); engine.conic_geometries();
  }))}`);
  report(`boundary · geometry arrays read into maps: ${fmt(time(200, () => { readPositions(engine.point_positions()); readStraights(engine.straight_geometries()); }))}`);

  // What the scene costs once it is rasterised, whole and by kind of object, and with the glows gone (a lagging machine).
  const scenePan = (objects: typeof snapshot.objects) => time(60, (frame) => {
    drawConstruction(canvas, { ...snapshot, objects }, positions, straights, null, display, { x: Math.sin(frame / 12) * 120, y: Math.cos(frame / 15) * 80, zoom: 1 });
    flush();
  });
  const only = (type: string) => snapshot.objects.filter((o) => o.kind.type === type);
  report(`scene pan rasterised, everything: ${fmt(scenePan(snapshot.objects))}`);
  for (const type of ['point', 'segment', 'circle']) report(`scene pan rasterised, only ${type}s: ${fmt(scenePan(only(type)))}`);
  resetQuality();
  forceLag();
  report(`scene pan rasterised, everything, reduced quality: ${fmt(scenePan(snapshot.objects))}`);
  resetQuality();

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
  // What the grid and axes cost on their own: the same raster-timed pan with them switched off, and on an empty scene.
  const rasterPan = (scene: typeof snapshot, shown: { showGrid: boolean; showAxes: boolean }) => time(120, (frame) => {
    drawConstruction(canvas, scene, noPositions, noStraights, null, shown, { x: Math.sin(frame / 10) * 60, y: Math.cos(frame / 13) * 40, zoom: 1 }); flush();
  });
  for (const [name, shown] of [['grid+axes', { showGrid: true, showAxes: true }], ['axes only', { showGrid: false, showAxes: true }], ['neither', { showGrid: false, showAxes: false }]] as const) {
    report(`curves pan rasterised, ${name}: ${fmt(rasterPan(snapshot, shown))}`);
  }
  const emptyScene = { ...snapshot, objects: [] };
  for (const [name, shown] of [['grid+axes', { showGrid: true, showAxes: true }], ['neither', { showGrid: false, showAxes: false }]] as const) {
    report(`empty scene pan rasterised, ${name}: ${fmt(rasterPan(emptyScene, shown))}`);
  }
  // The same pan with adaptive quality engaged (what a slow machine gets while moving): no halo, no edge fade.
  resetQuality();
  forceLag();
  const panReduced = time(120, (frame) => { drawConstruction(canvas, snapshot, noPositions, noStraights, null, display, { x: Math.sin(frame / 10) * 60, y: Math.cos(frame / 13) * 40, zoom: 1 }); flush(); });
  resetQuality();
  report(`curves pan incl. rasterisation, reduced quality: ${fmt(panReduced)}`);
  const hover = time(200, (i) => hitTestCurve(snapshot, noPositions, noStraights, 100 + (i * 7) % 400, 100 + (i * 5) % 300, canvas.clientWidth, canvas.clientHeight, 8, { x: 0, y: 0, zoom: 1 }));
  report(`curves hover hit-test: ${fmt(hover)}`);

  bench3d(report);

  // One 3D drag step as the page does it: move a point, then read the geometry (and, before the fix, the definitions) back.
  engine.reset();
  const solidIds: number[] = [];
  for (let i = 0; i < 300; i++) solidIds.push(engine.add_solid_point((random() - .5) * 16, (random() - .5) * 16, (random() - .5) * 8));
  for (let i = 0; i + 1 < solidIds.length; i++) engine.add_solid(JSON.stringify({ type: 'segment', data: { a: solidIds[i], b: solidIds[i + 1] } }));
  const dragged = solidIds[0];
  const geometryOnly = time(100, (i) => { engine.move_solid_point(dragged, Math.sin(i / 7) * 3, Math.cos(i / 9) * 3, 0); JSON.parse(engine.space_json()); });
  report(`3D drag step, engine+JSON, geometry only (300 points, 299 segments): ${fmt(geometryOnly)}`);
  const withDefinitions = time(100, (i) => { engine.move_solid_point(dragged, Math.sin(i / 7) * 3, Math.cos(i / 9) * 3, 0); JSON.parse(engine.space_json()); JSON.parse(engine.solids_json()); });
  report(`3D drag step, plus definitions (what every move used to cost): ${fmt(withDefinitions)}`);
  return lines.join(' | ');
}

/** A synthetic 3D scene (polygons, lines, points) drawn and picked on a detached 800×600 canvas. */
function bench3d(report: (line: string) => void): void {
  let seed = 11;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const at = (): Vec3 => ({ x: (random() - .5) * 16, y: (random() - .5) * 16, z: (random() - .5) * 8 });
  const items: SpaceData['items'] = [];
  let id = 1;
  for (let i = 0; i < 300; i++) { const c = at(); items.push({ id: id++, opacity: 1, kind: { type: 'polygon', data: { ring: [0, 1, 2, 3].map((k) => ({ x: c.x + Math.cos(k * 1.57), y: c.y + Math.sin(k * 1.57), z: c.z + random() })) } } }); }
  for (let i = 0; i < 400; i++) items.push({ id: id++, opacity: 1, kind: { type: 'polyline', data: { runs: [[at(), at()]] } } });
  for (let i = 0; i < 300; i++) items.push({ id: id++, label: `P${i}`, opacity: 1, kind: { type: 'point', data: { position: at() } } });
  const canvas3d = document.createElement('canvas');
  canvas3d.width = 800; canvas3d.height = 600;
  const viewer = new Viewer3D(canvas3d);
  viewer.setData({ items }, false);
  viewer.setSpin(true); // the camera orbits a little every frame, as when someone drags it
  const flush3d = () => { canvas3d.getContext('2d')?.getImageData(0, 0, 1, 1); };
  let clock = 1000;
  const orbit = () => { clock += 16; viewer.renderNow(clock); };
  report(`3D scene ${items.length} items (300 polygons, 400 lines, 300 points)`);
  report(`3D orbit frame, recorded: ${fmt(time(60, orbit))}`);
  report(`3D orbit frame, rasterised: ${fmt(time(60, () => { orbit(); flush3d(); }))}`);
  // Which kind of item costs what: the same orbit with only one kind in the scene, and with none (ground, axes, edge fade).
  for (const [name, keep] of [['polygons', 'polygon'], ['lines', 'polyline'], ['points', 'point'], ['nothing', '']] as const) {
    viewer.setData({ items: items.filter((item) => item.kind.type === keep) }, false);
    report(`3D orbit frame, rasterised, only ${name}: ${fmt(time(40, () => { orbit(); flush3d(); }))}`);
  }
  viewer.setData({ items }, false);
  report(`3D hover pick: ${fmt(time(100, (i) => { viewer.pick(100 + (i * 13) % 600, 100 + (i * 7) % 400); }))}`);
  resetQuality();
  forceLag();
  report(`3D orbit frame, rasterised, reduced quality: ${fmt(time(60, () => { orbit(); flush3d(); }))}`);
  resetQuality();
  // Closed solids, the case hidden-line drawing is for: cubes (6 translucent faces and 12 edges each), alone, 30 spread out, and
  // 30 stacked into each other. Each is timed with the default view, with hidden edges dashed, and with occlusion skipped.
  const cube = (c: Vec3, h: number, firstId: number): SpaceData['items'] => {
    const v = (i: number): Vec3 => ({ x: c.x + (i & 1 ? h : -h), y: c.y + (i & 2 ? h : -h), z: c.z + (i & 4 ? h : -h) });
    const faces = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
    const edges = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    return [
      ...faces.map((f) => ({ id: firstId, opacity: .4, kind: { type: 'polygon' as const, data: { ring: f.map(v) } } })),
      ...edges.map((e) => ({ id: firstId, opacity: 1, kind: { type: 'polyline' as const, data: { runs: [[v(e[0]), v(e[1])]] } } })),
    ];
  };
  const cubes = (count: number, spread: number): SpaceData['items'] => Array.from({ length: count }, (_, i) => cube({ x: (random() - .5) * spread, y: (random() - .5) * spread, z: (random() - .5) * spread }, 1.2, 10_000 + i)).flat();
  for (const [name, scene] of [['1 cube', cubes(1, 0)], ['30 cubes, spread out', cubes(30, 16)], ['30 cubes, overlapping', cubes(30, 4)]] as const) {
    viewer.setData({ items: scene }, false);
    for (const [mode, technical] of [['default', false], ['dashed hidden edges', true]] as const) {
      viewer.setTechnical(technical);
      report(`3D ${name} (${scene.length} items), ${mode}: recorded ${fmt(time(60, orbit))}`);
    }
    viewer.setTechnical(false);
    resetQuality();
    forceLag();
    report(`3D ${name}, occlusion skipped (reduced quality): recorded ${fmt(time(60, orbit))}`);
    resetQuality();
  }
  viewer.dispose();
}
