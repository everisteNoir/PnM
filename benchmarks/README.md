# PnM Benchmark Suite

The benchmark suite is intentionally a plan and fixture location up to 0.3.1; no published performance claim is made yet.

Create deterministic project scenes with approximately:

- 100 objects — ordinary interactive scene;
- 1,000 objects — medium stress scene;
- 10,000 objects — large scene;
- 100,000 objects — validation/memory stress fixture, not an assumed interactive target.

For each run, record:

| Field | Value |
|---|---|
| Commit | |
| OS and version | |
| CPU / RAM / GPU | |
| Browser or WebView | |
| Build mode | release / debug |
| Scene object count | |
| Startup/WASM init | |
| Point drag p50 / p95 | |
| Frame time p50 / p95 | |
| Hit-test latency | |
| Memory before/after sustained editing | |
| Import/export time | |

Do not compare results from different devices or browser versions without documenting the differences.

## Canvas 2D redraw benchmark (Phase 2)

Open the web app with `?bench=100`, `?bench=1000` or `?bench=10000`. It builds a deterministic scene (half points, half segments and circles), times 120 full redraws while panning and zooming, and shows the result in the status line and console. The scene is never autosaved.

Environment: Windows, the desktop app's built-in browser pane, Canvas 2D, Vite dev server (not a release build), canvas 644×576 at 1.25× pixel ratio, WASM built with `wasm-pack --release`. One run per row, machine otherwise idle apart from the browser.

| Objects | Stage | Scene build | Draw mean | Draw p95 |
|---|---|---|---|---|
| ~1,000 | before batching | 52 ms | 1.75 ms | 2.70 ms |
| ~1,000 | after batching | 2 ms | 1.07 ms | 1.70 ms |
| ~10,000 | before | 3.5–6 s | 105–172 ms (noisy) | 600–1,488 ms |
| ~10,000 | after | 100 ms | 8.69 ms | 15.70 ms |

What changed:

- **Scene build** — `Construction::point_position` recomputed every position in the document for each free point it was asked about, so each creation was O(n). It now returns a free point's position directly (`crates/pnm-core`).
- **Redraw** — ordinary curves share one path and three strokes instead of three strokes each; only highlighted or still-animating curves are stroked individually. Points and curves outside the viewport are skipped, and glows are pre-rendered sprites instead of `shadowBlur`.

Caveats: single runs, no repeated trials, dev-server build, one machine. Pointer hit-testing and snapping are still linear scans; they have not been benchmarked and are the next candidates if interaction at 10,000 objects feels slow. Browser and Tauri WebView memory, startup time, WebGL 2 comparison and an automated benchmark runner remain open Phase 2 items.


## Curves, drag and startup benchmark

`?bench=N` now also reports, one line each in the console and joined in the status line: startup (time since navigation until the engine is ready, so it includes page load and the WASM fetch), scene build, redraw while panning and zooming, point-drag latency per pointer event (`move_point` plus the per-event geometry refresh), and a curve scene of 20 functions and 5 equations: first draw, panning inside the sampled box, zooming (every frame resamples) and hover hit-testing. The code is `apps/web/src/lib/bench.ts`.

Same environment as above (desktop app's browser pane, Vite dev server, canvas 1046×532 at 1.25×, `?bench=1000`), one run each, so differences under about 30% are noise (the first redraw and startup lines vary most):

| Curve scene (20 functions + 5 equations) | Before | After |
|---|---|---|
| First draw (samples everything) | 24 ms | 34 ms |
| Pan, mean (p95) | 32.2 ms (43.6) | 2.1 ms (3.2) |
| Zoom, mean (p95) — resamples each frame | 30.7 ms (43.5) | 27.9 ms (38.5) |
| Hover hit-test, mean | 2.8 ms | 0.6 ms |
| Point drag per event, mean | 0.96 ms | 1.1 ms |

What changed: curve samples are kept in world coordinates over a box 25% larger than the screen on each side (only after a pan leaves the first box; zoom and edits sample tightly), so panning and hover no longer call WebAssembly. Zoom still resamples on every frame, so it is now the slowest curve interaction; the expression evaluator is a tree-walk that is the next thing to measure. Point drag was already about 1 ms at 1,000 objects; run `?bench=10000` to see how it scales.

### Compiled expressions

`Expr::compile` (`crates/pnm-core/src/expr.rs`) turns an expression into a flat stack program: parameters become constants, other functions are inlined, built-ins are resolved once, and evaluation allocates nothing. Function graphs and equation curves sample through it (falling back to the tree walk for very large programs). A test checks it gives the tree walk's values, NaN for NaN, over a set of formulas.

Same setup (canvas 1046×532, `?bench=1000`, one run each):

| Curve scene | Tree walk | Compiled |
|---|---|---|
| First draw | 34 ms | 29 ms |
| Zoom, mean (p95) | 27.9 ms (38.5) | 20.5 ms (29.3) |
| Pan, mean | 2.1 ms | 2.5 ms (noise) |

Zoom improved by about a quarter, not more: what remains is probably drawing (three-pass strokes, a `Vec2` per sample) rather than evaluation. Profile that before optimising further.

### Where a curve frame goes (profile)

`?bench=1000` now splits the curve-scene frame (20 functions + 5 equations, canvas 1046×532 at 1.25×, this pane, which is probably software-rasterised, so absolute numbers will be lower on a GPU browser) into engine sampling, JavaScript, and rasterisation. A canvas only records commands until it is read back, so the old "draw" numbers measured recording alone; the rasterised lines read one pixel back to include the real cost.

| Zoom frame (one run) | Time |
|---|---|
| Engine sampling, 20 functions | 1.3 ms |
| Engine sampling, 5 equations | 15–18 ms (about 27,000 evaluations each; sin/cos equations dominate) |
| JS recording (everything else) | 3–8 ms |
| Rasterisation | 55–65 ms |
| Whole frame, rasterised | 72–88 ms (about 12 fps) |

A pan frame with samples cached costs 2 ms to record but 72–99 ms rasterised, so the cost of a frame is mostly the canvas rasterising the strokes. Skipping the halo pass alone saved about a third of it, the edge fade about 8 ms; the rest is the core strokes of 25 curves.

Integer powers (`x^2`, `y^-1`) now compile to `powi`, which took the equation sampling from 18 to 15 ms. Cutting the 27,000 evaluations per equation needs adaptive (quadtree) sampling, which can miss a loop smaller than a coarse cell, so it is not done yet.

### Adaptive quality

`apps/web/src/lib/quality.ts` watches the gap between animation frames (rasterisation cost shows up there, not in our drawing code). When the smoothed gap exceeds 36 ms (below roughly 28 fps) it skips the curve halo and the edge fade for the rest of that interaction, and draws one full-quality frame 180 ms after the motion stops. A new interaction starts at full quality, so a fast machine never drops.

Same curve scene, pan, rasterised, one run each: 75 ms full quality, 37 ms reduced (halo and edge fade skipped). The state logic was checked by feeding it frame gaps; the real frame loop could not be timed because this pane throttles `requestAnimationFrame` to about 2 fps, so the end-to-end frame rate with the feature on is not yet measured.

### Cost of the grid and axes

Rasterised pan frames (canvas 1046×532 at 1.25×, one run each, `?bench=1000` or 100):

| Scene | Grid + axes | Axes only | Neither |
|---|---|---|---|
| 20 functions + 5 equations | 72.4 ms | 72.9 ms | 73.4 ms |
| Empty | 7.2 ms | – | 5.4 ms |

The grid and axes cost about 2 ms on an empty scene and nothing measurable next to the curves, so caching them in an offscreen layer is not worth the risk of blurring the lines. The frame is dominated by the curve strokes themselves.

### 3D on the CPU

`?bench=N` also draws a synthetic scene (300 polygons, 400 lines, 300 points) on a detached 800×600 canvas, orbiting the camera, and times a 3D drag step. Same machine and pane as above, one run each (two runs of the full-quality frame gave 53 and 71 ms, so read the ratios, not the digits):

| 3D, 1,000 items | Time |
|---|---|
| Orbit frame, recorded only | 5 ms |
| Orbit frame, rasterised, full quality | 53–71 ms |
| Only polygons / lines / points / nothing | 28–36 / 35–37 / 38–41 / 18–26 ms |
| Orbit frame, rasterised, reduced quality | 20 ms |
| Hover pick | 0.6–1.2 ms |
| Drag step (engine + JSON), definitions re-read every move | 3.9 ms |
| Drag step, geometry only | 2.1 ms |

Even an empty 3D scene costs 18–26 ms rasterised: the ground grid draws about 60 lines, each with its own gradient, and the edge fade follows. The point glows, the label text and the line halos are the rest.

What changed: the 3D viewer uses the same adaptive quality as 2D (`quality.ts`). When frames are slow it skips point glows, line halos and the edge fade, and draws the ground grid as one flat batch of lines, for the rest of that interaction, then draws one full frame 180 ms after it stops. While a point is dragged, `Space3D.svelte` no longer reads and parses the object definitions on every move (they cannot change during a drag), which halves that step. The label font is set once per frame instead of once per label. Painter's-order sorting and per-face z-ordering were not changed: they were not what the numbers pointed at.

### Faces dimming what is behind them (3D)

Points and lines are now compared with the translucent faces over them (`dimBehindFaces` in `viewer3d.ts`), with faces bucketed on a 48 px screen grid. In the 1,000-item scene (300 faces, 1,100 line/point vertices) the recorded orbit frame went from about 5 ms to about 12 ms; the rasterised frame moved within the machine's noise (the empty-scene line itself drifted from 18 to 29 ms between runs). A first version without the grid cost 25 ms recorded and was replaced. It is skipped while quality is reduced, and for scenes where faces times vertices exceeds 1.5 million.

### 3D ground grid in bands

The ground grid draws each line as five pieces in eight opacity levels (a few strokes per frame) instead of a gradient per line. In the 1,000-item scene the frame with nothing but the grid and axes went from 18-29 ms (varied between runs) to 11 ms rasterised; the full frame stayed around 86 ms and the reduced-quality frame at 22 ms.
