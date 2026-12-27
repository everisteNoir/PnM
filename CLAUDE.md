# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project: PnM (Punctum et Motus)

Web-first, local-first geometry workspace (GeoGebra-like). Rust owns geometry/document truth, compiled to WebAssembly; Svelte 5 + TypeScript draws it on Canvas 2D (3D in `viewer3d.ts` / `Space3D.svelte`). No backend, accounts or network services. Tauri 2 (`src-tauri/`, excluded from the workspace) is an optional shell around the same frontend.

### Commands

Run from the repo root unless noted (PowerShell). Rust checks mirror `.github/workflows/ci.yml`:

```powershell
cargo fmt --all -- --check
cargo test -p pnm-core                      # default workspace member is only pnm-core
cargo test -p pnm-core <test_name>          # single test
cargo test -p pnm-import                    # .ggb importer/exporter (fixtures in crates/pnm-import/tests)
cargo clippy -p pnm-core --all-targets -- -D warnings
cargo check -p pnm-wasm --target wasm32-unknown-unknown
.\scripts\dev-web.ps1                       # wasm build + Vite dev server at http://127.0.0.1:1420
.\scripts\build-web.ps1                     # production bundle -> apps/web/dist
```

Frontend (in `apps/web`): `npm run check` (svelte-check, also enforces a11y warnings) and `npm run build`. There is no JS test runner. `npm run dev`/`build` first rebuild the WASM package into `apps/web/public/wasm` (gitignored) via `wasm-pack`, so a Rust change needs a dev-server restart/rebuild to show up in the browser. Node >= 22.13 is required.

### Architecture (read across files)

- `crates/pnm-core`: UI-independent engine. `lib.rs` holds the document model, construction objects, stable numeric IDs, dependency-aware deletion and project JSON (`.pnm.json`, versioned, 16 MiB / 100k-object limits). Other modules: `conic`, `constraints` (live solver), `expr`/`vecexpr` (formula language for functions, equations, sliders), `space`/`solid` (3D), `timeline` (presentation mode), `history`, `style`, `export` (SVG/PDF/TikZ/PNG), `pdf_font`.
- `crates/pnm-import`: GeoGebra `.ggb` reader (`geogebra*`) and writer (`ggb_export.rs`). Treat input as untrusted; unsupported features must be reported, not silently dropped (see `docs/COMPATIBILITY.md`).
- `crates/pnm-wasm`: thin `wasm-bindgen` bridge. Owns undo/redo snapshots (100 entries / 500k objects), converts Rust errors to JS exceptions, and contains no geometry of its own. Keep the API small: pass whole commands, return compact snapshots.
- `apps/web/src`: `App.svelte` (UI state, tools, pointer/keyboard handling and the draw loop, ~3600 lines) loads the WASM module from the address in `<link id="engine">` of `index.html`, which carries a hash of the engine. Its panels are components that share its state through props and `bind:`: `Inspector.svelte` (objects, constraints, properties), `GeometryPanel.svelte` (the K and Time sliders, the table of planes) and `Presentation.svelte` (the timeline); files, exports and the draft are in `lib/files.ts`. `lib/renderer.ts` draws 2D snapshots, with strokes and points on the WebGL 2 layer of `lib/glLayer.ts` (Canvas 2D as fallback, both through one `Pen`), `lib/viewer3d.ts` the 3D scene, `lib/types.ts` mirrors the snapshot shapes returned by Rust, `lib/objectGroups.ts` backs the Objects tab grouping, `lib/motion.ts`/`edgeFade.ts` handle animation and edge dissolve.
- Never duplicate geometry in TypeScript: new geometric behaviour goes in `pnm-core`, is exposed through `pnm-wasm`, and `types.ts` is updated to match.

### Conventions

- All geometry is `f64`. Use the named tolerances (`RELATIVE_TOLERANCE`, `PARAMETER_TOLERANCE`) and `MAX_ABS_COORDINATE` described in `docs/ARCHITECTURE.md` ("Numeric policy"); do not add ad-hoc epsilons. Out-of-range results are "undefined", never clamped.
- Workspace MSRV is 1.90 (`Cargo.toml`; toolchain is `stable`); commits go on `claude/*` branches, and pushes to `main` are denied by `.claude/settings.json`.
- Dependencies are license-audited (`scripts/license-policy.json`, `docs/LICENSING.md`); adding a Rust or npm dependency means updating `THIRD_PARTY_NOTICES.md` and regenerating reports via `scripts/generate-third-party-licenses.ps1`.
- Before merging a pull request, wait for its CI to finish and pass (`gh pr checks <n> --watch`); never merge on local test results alone. The interaction tests run slower on CI, so a UI test must not depend on catching a moment by a fixed sleep: sample every frame or wait for a condition.
- User-facing changes are logged in `CHANGELOG.md`; the README feature list and `docs/` should match what is actually implemented.
- **No reduced motion.** PnM does not honour the system's reduced-motion setting: motion is part of the app. Do not add `prefers-reduced-motion` handling or a "less motion" switch, and do not list it as missing work, even where an older plan asks for it. Animations and effects also stay the same across all geometries, with one exception the owner chose (2026-12-17): on the glued surfaces (torus, Möbius strip, Klein bottle) no light runs along a line that is hovered or selected. Every other effect is the same there too.

## General behavioral guidelines

Behavioral guidelines to reduce common LLM coding mistakes. Merge with project-specific instructions as needed.

**Tradeoff:** These guidelines bias toward caution over speed. For trivial tasks, use judgment.

## 1. Think Before Coding

**Don't assume. Don't hide confusion. Surface tradeoffs.**

Before implementing:
- State your assumptions explicitly. If uncertain, ask.
- If multiple interpretations exist, present them - don't pick silently.
- If a simpler approach exists, say so. Push back when warranted.
- If something is unclear, stop. Name what's confusing. Ask.

## 2. Simplicity First

**Minimum code that solves the problem. Nothing speculative.**

- No features beyond what was asked.
- No abstractions for single-use code.
- No "flexibility" or "configurability" that wasn't requested.
- No error handling for impossible scenarios.
- If you write 200 lines and it could be 50, rewrite it.

Ask yourself: "Would a senior engineer say this is overcomplicated?" If yes, simplify.

## 3. Surgical Changes

**Touch only what you must. Clean up only your own mess.**

When editing existing code:
- Don't "improve" adjacent code, comments, or formatting.
- Don't refactor things that aren't broken.
- Match existing style, even if you'd do it differently.
- If you notice unrelated dead code, mention it - don't delete it.

When your changes create orphans:
- Remove imports/variables/functions that YOUR changes made unused.
- Don't remove pre-existing dead code unless asked.

The test: Every changed line should trace directly to the user's request.

## 4. Goal-Driven Execution

**Define success criteria. Loop until verified.**

Transform tasks into verifiable goals:
- "Add validation" → "Write tests for invalid inputs, then make them pass"
- "Fix the bug" → "Write a test that reproduces it, then make it pass"
- "Refactor X" → "Ensure tests pass before and after"

For multi-step tasks, state a brief plan:
```
1. [Step] → verify: [check]
2. [Step] → verify: [check]
3. [Step] → verify: [check]
```

Strong success criteria let you loop independently. Weak criteria ("make it work") require constant clarification.

---

**These guidelines are working if:** fewer unnecessary changes in diffs, fewer rewrites due to overcomplication, and clarifying questions come before implementation rather than after mistakes.
