# Roadmap

This roadmap complements `PLAN.md`. The current 0.2.0 release is an experimental hybrid-architecture foundation, not a complete geometry editor.

## 0.2.0 — Hybrid Architecture Foundation

- [x] Separate Rust geometry core.
- [x] WebAssembly bridge.
- [x] Svelte + TypeScript UI.
- [x] Canvas 2D for points, lines, and circles.
- [x] Basic open/save project and SVG export paths.
- [x] Initial Tauri 2 desktop shell and capability policy.
- [x] Versioned project validation with input limits.
- [ ] Confirm all CI jobs pass on supported runners.
- [ ] Run browser and desktop smoke tests on real machines.

## 0.3.x — Core interaction and geometry quality

- [ ] Pan and zoom with pointer-centered zoom.
- [ ] More accurate object hit-testing and selection handles.
- [x] Segment, ray, midpoint, and intersection tools (line/segment/ray/circle pairs).
- [x] Perpendicular and parallel tools.
- [ ] Explicit construction dependency graph.
- [ ] Improved operation-based undo/redo.
- [ ] Better labels, styles, and inspector editing.
- [ ] Automated UI interaction tests.

## 0.4.x — Performance and renderer foundation

- [ ] Benchmark scenes at 100, 1,000, and 10,000 objects.
- [ ] Coalesce pointer input and redraws.
- [ ] Add viewport culling and spatial indexing when justified.
- [ ] Profile WebAssembly boundary serialization.
- [ ] Compare Canvas 2D with WebGL 2 on identical workloads.
- [ ] Publish measured CPU, frame-time, memory, and startup results.

## 0.5.x — Native document model and first importer

- [ ] Add schema migrations and project metadata.
- [ ] Audit GeoGebra `.ggb` format and licensing.
- [ ] Implement recognition and validation for the selected first format.
- [ ] Add visual import and compatibility diagnostics.
- [ ] Implement semantic import for a documented supported subset.

## 0.6.x — Constraints and more geometry

- [ ] Add transformations and additional construction primitives.
- [ ] Define the constraint model and solver interface.
- [ ] Add a small tested subset of geometric constraints.
- [ ] Explain inconsistent, under-constrained, and over-constrained states.

## 0.7.x — Publishing and format expansion

- [ ] Improve SVG export and implement PDF, PNG, and TikZ.
- [ ] Add Angulus format investigation and adapter if feasible.
- [ ] Expand the public compatibility matrix and adapter catalog.
- [ ] Add round-trip export only for formats with proven semantic fidelity.

## Later — Presentation and 3D

- [ ] Deterministic presentation timeline and mathematical reveal/highlight actions.
- [ ] Still-frame export and later animation/video evaluation.
- [ ] 3D feasibility audit and renderer abstraction extension.
- [ ] Limited 3D prototype after stable 2D foundations.
