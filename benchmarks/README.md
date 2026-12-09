# PnM Benchmark Suite

The benchmark suite is intentionally a plan and fixture location in 0.2.0; no published performance claim is made yet.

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
