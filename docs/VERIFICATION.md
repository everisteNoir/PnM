# PnM — Source Verification Notes

## 0.4.0 (2026-12-23)

Released for the web only. Checked on a Windows 10 machine:

- `cargo fmt`, `cargo clippy -D warnings` for the three crates, `cargo test`: 512 tests in `pnm-core` and 22 in `pnm-import`; `cargo check` of the bridge for `wasm32-unknown-unknown`.
- `npm run check` (0 errors, 0 warnings) and `npm run build`.
- All 48 interaction tests (`npm run test:ui`) on the release bundle, in Microsoft Edge 159, headless. CI runs them again in Chrome on Linux.
- Drawings with the main constructions, saved by the 0.3.1 engine in its four geometries, open in 0.4.0 with every point at exactly the same place.

Not checked:

- Firefox and Safari.
- The Tauri desktop shell beyond the compile check in CI. No desktop build belongs to this release.

## Earlier versions

> Written for 0.3.0. For 0.3.1 the version was set to `0.3.1` in the Rust workspace, the Tauri app (`Cargo.toml`, `tauri.conf.json`), the web package and the lockfiles, and the checks listed in `CLAUDE.md` (`cargo fmt`, `cargo test`, `cargo clippy`, `cargo check` for wasm, `npm run check`, `npm run build`) were run. The Tauri desktop build was not run.

These notes distinguish checks actually performed during source preparation from build and runtime checks that still need a developer or CI runner.

## Checks performed

- Parsed every repository JSON file successfully.
- Parsed every repository TOML file successfully.
- Parsed both GitHub Actions workflow YAML files successfully.
- Confirmed the version is consistently set to `0.3.0` in the Rust workspace, web package, and Tauri app metadata.
- Type-checked `src/lib/types.ts` and `src/lib/renderer.ts` with the globally available TypeScript compiler in strict mode.
- Extracted the TypeScript script block from `App.svelte` and type-checked its logic with a minimal declaration for the Svelte `onMount` lifecycle API and Vite `import.meta.env`. This is a targeted TypeScript check, not a substitute for the Svelte compiler or `svelte-check`.
- Compiled the renderer helper to a temporary Node.js target and verified that `worldToScreen` and `screenToWorld` round-trip a sample point under a non-default zoom and pan offset.
- Inspected the source for the no-login/local-first behavior: no authentication, analytics, telemetry, remote API, or server persistence was added.

## Checks not performed

- `cargo fmt`, `cargo test`, `cargo clippy`, and `cargo check` could not run because Cargo/Rust are not installed in the source-preparation environment.
- `wasm-pack build` could not run because Rust and wasm-pack are unavailable.
- `npm install` timed out in this environment. Therefore `svelte-check`, the Vite production build, and Tauri packaging were not run.
- No live browser session or deployed GitHub Pages workflow was available for an end-to-end interaction test.

## Required checks before tagging or release

Run the commands in the repository README and confirm that both GitHub Actions workflows pass. Then smoke-test the deployed app in at least Chromium and Firefox: create points, build a line and circle, drag a point, undo/redo, reload the page to verify local draft restoration, open a `.pnm.json` file using both the file picker and drag-and-drop, download a project, and export SVG.


## Third-party license report status

- Added the `cargo-about` configuration and template for the Rust core/WASM workspace and the separate Tauri desktop dependency graph.
- Added an npm dependency scanner and HTML renderer, plus report-index generation.
- Added a direct-dependency inventory and repository attribution policy.
- The current source-preparation environment did not have Cargo and npm dependency installation did not complete, so the three lockfiles and the full transitive license reports have **not** been generated here. `THIRD_PARTY_LICENSES.html` is therefore an index that marks full reports as pending, while `THIRD_PARTY_NOTICES.md` is a direct-dependency inventory only.
- Run `scripts/generate-third-party-licenses.ps1` (Windows) or `scripts/generate-third-party-licenses.sh` (Linux/macOS) on a machine with network access. Review the generated reports, commit the lockfiles, reports, and discovered license texts, and resolve any unknown licenses before distribution.


## License-audit follow-up (2026-12-05)

- A Windows run generated the Rust and npm lockfiles and installed the frontend dependencies.
- The first `cargo-about` desktop scan stopped because `about.toml` did not yet accept `MPL-2.0` and `Apache-2.0 WITH LLVM-exception`; both exact SPDX expressions have now been added after review.
- The npm scanner reported the private workspace package `pnm-web` as missing a license file. The scanner now uses `--excludePrivatePackages` so the project's own private app package is not incorrectly included in the third-party inventory. PnM's MIT license remains published separately.
- Rerun the generator to produce the completed reports. Further unaccepted SPDX expressions, if any, should be reviewed individually rather than bypassed.
