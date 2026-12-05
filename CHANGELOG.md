# Changelog

All notable changes to PnM are documented here.

## [0.2.0] — 2026-12-05

### Changed

- Replaced the experimental Dioxus-only application UI direction with a Rust-first hybrid architecture.
- Adopted Svelte + TypeScript for the UI and Canvas 2D for the initial live renderer.
- Kept mathematical and document logic in a standalone Rust core.
- Added a WebAssembly boundary so the same Rust geometry engine runs in the browser and Tauri WebView.
- Added an initial Tauri 2 desktop shell.
- Updated the project plan, architecture documentation, compatibility matrix, and roadmap.

### Added

- `pnm-wasm` WebAssembly bridge with a small typed engine API.
- Browser UI for selection, point, line, and circle construction.
- Canvas 2D renderer for supported objects.
- Project new/open/save flow for `.pnm.json` files.
- Rust-generated SVG export.
- Rust-side project input-size and object-count limits.
- Tauri capability configuration with no native plugin permissions enabled by default.
- Web, WASM, and desktop CI jobs.

### Notes

- 0.2.0 is an experimental foundation, not a feature-complete geometry editor.
- External format import, constraints, advanced geometry, GPU renderers, and publication exports beyond SVG remain future work.
- CI configuration is included, but this source handoff has not been verified by running Rust, WASM, npm, or Tauri builds in the current environment.

## [0.1.0] — 2026-12-05

### Added

- First experimental Rust geometry core.
- Initial Dioxus/WebAssembly UI prototype.
- Point, line, and circle construction.
- Basic project JSON support, undo/redo, and SVG export.

### Superseded

- The Rust-only Dioxus UI prototype has been superseded by the 0.2.0 hybrid architecture. The independent Rust geometry model remains the foundation.
