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
