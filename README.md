# PnM — Punctum et Motus

**Point and Motion.** An open-source geometry workspace built around a reusable Rust geometry engine.

> A point is where motion begins.

![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)
![Version](https://img.shields.io/badge/version-0.3.0-informational.svg)
![Core](https://img.shields.io/badge/core-Rust-orange.svg)
![Web](https://img.shields.io/badge/app-web--first-4c8.svg)

## 0.3.0 — Open and use

PnM is a **web-first, local-first geometry workspace**. Open the website and start constructing immediately:

- No account, login, registration, or user profile.
- No required backend, database, or cloud service.
- Geometry calculations run locally in the browser through the Rust/WebAssembly engine.
- Drafts autosave in the current browser profile using local storage.
- Users explicitly download `.pnm.json` projects and SVG exports.
- Opening a project by file picker or drag-and-drop is supported.

Local autosave is convenience storage, not a backup service. It belongs to the browser profile and origin, may be cleared by browser settings, is not encrypted by PnM, and is not automatically synchronized to another device. Do not store secrets in projects. Use **Save** to download a portable project file.

## Included in 0.3.0

- Independent Rust `pnm-core` geometry engine and `pnm-wasm` browser bridge.
- Svelte 5 + TypeScript + Vite web application.
- Canvas 2D rendering for points, infinite lines, and circles.
- Select/drag, point, line, and circle tools.
- Pointer-centered wheel zoom, pan with Space-drag or middle/right mouse drag, zoom buttons, reset, and fit-to-construction.
- Keyboard shortcuts: Ctrl+N/Open/Save, Ctrl+Z/Y, V/P/L/C, +/-, F, and 0.
- First-run welcome state with a one-click sample triangle.
- Local autosave and restoration without accounts or a server.
- Open projects through the file picker or drag-and-drop.
- New, download/save `.pnm.json`, and Rust-generated SVG export.
- Undo/redo snapshot history with entry and retained-object budgets.
- Light/dark appearance saved locally.
- Browser-only runtime with no required remote font, analytics, authentication, or API service.
- Initial Tauri 2 desktop shell using the same web/WASM frontend.
- GitHub Actions workflows for checks and GitHub Pages deployment.

## Deliberately not included yet

- Cloud accounts, synchronization, collaboration, sharing links, or server-side storage.
- GeoGebra, Angulus, or other external-format import.
- General dependency DAG and incremental recomputation engine.
- Intersections, conics, transformations, snapping, or a general constraint solver.
- TikZ, PDF, or PNG export.
- WebGL 2, WebGPU, or 3D rendering.
- Presentation timeline or video export.
- Published performance results or a universal 60 FPS guarantee.

See [PLAN.md](PLAN.md), [docs/ROADMAP.md](docs/ROADMAP.md), [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md), and [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## Technology

| Layer | Technology |
|---|---|
| Geometry and document truth | Rust (`pnm-core`) |
| Browser bridge | Rust + `wasm-bindgen` (`pnm-wasm`) |
| Web UI | Svelte 5 |
| UI language | TypeScript |
| Build tool | Vite |
| 2D renderer | Canvas 2D |
| Desktop shell | Tauri 2 (optional target) |
| Native project | Versioned JSON (`.pnm.json`) |
| Vector export | SVG, generated in Rust |
| Draft persistence | Browser local storage; no cloud sync |
| License | MIT |

## Requirements

- Rust stable toolchain (the workspace MSRV is recorded in `Cargo.toml`).
- `wasm32-unknown-unknown` target.
- `wasm-pack`.
- Node.js 22 or newer and npm.
- For desktop builds: the platform prerequisites documented by [Tauri 2](https://v2.tauri.app/start/prerequisites/).

### One-time setup (Windows PowerShell)

From the repository root:

```powershell
rustup update stable
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
Set-Location .\apps\web
npm install
Set-Location ..\..
```

### Run the web app locally

```powershell
.\scripts\dev-web.ps1
```

The app starts at `http://127.0.0.1:1420`. No login or backend setup is involved.

### Build the web app

```powershell
.\scripts\build-web.ps1
```

The static production bundle is written to `apps/web/dist`.

### Deploy automatically

Enable **Settings → Pages → Build and deployment → Source → GitHub Actions** once. After that, every push to `main` builds the Rust/WebAssembly engine and Svelte frontend, then publishes the web app. See [DEPLOYMENT.md](docs/DEPLOYMENT.md).

### Optional desktop app

The desktop build is a secondary distribution target. Use the `scripts/dev-desktop.*` and `scripts/build-desktop.*` helpers after installing the operating system prerequisites for Tauri 2.

## Checks

From the repository root:

```powershell
cargo fmt --all -- --check
cargo test -p pnm-core
cargo clippy -p pnm-core --all-targets -- -D warnings
cargo check -p pnm-wasm --target wasm32-unknown-unknown
```

Frontend checks:

```powershell
Set-Location .\apps\web
npm run check
npm run build
Set-Location ..\..
```

## Native project format

PnM uses a JSON-based project with the `.pnm.json` suffix. Schema version 1 stores typed objects and stable numeric IDs. A line references two distinct point IDs; a circle references a centre and a point on its circumference. The format is experimental and may evolve before a 1.0 release. Future versions must provide explicit migrations.

## Project structure

```text
PnM/
├── apps/web/               # Svelte + TypeScript + Vite frontend
├── crates/pnm-core/        # UI-independent Rust geometry engine
├── crates/pnm-wasm/        # WebAssembly bridge for pnm-core
├── src-tauri/              # Optional Tauri 2 desktop shell
├── docs/                   # architecture, compatibility, roadmap
├── examples/               # sample native projects
├── benchmarks/             # benchmark scenarios and templates
├── .github/workflows/      # CI, Pages deployment, license audit
├── scripts/                # build, dev, and license-report helpers
├── .gitattributes          # line endings, binary assets, generated files
├── .editorconfig           # consistent editor defaults
├── PLAN.md
├── Cargo.toml
├── LICENSE                 # MIT for PnM-authored code
├── THIRD_PARTY_NOTICES.md  # direct dependency attribution inventory
└── THIRD_PARTY_LICENSES.html # generated-report index
```

Generated files under `apps/web/public/wasm` and `apps/web/dist` are build artifacts and are intentionally not committed.

## Design principles

- Open and use: no login, account, or required backend.
- Local-first by default; the user controls project files.
- Rust owns mathematical truth; the frontend owns presentation.
- Use the right language for each layer; do not enforce purity for its own sake.
- Keep the core independent from UI, renderer, and platform APIs.
- Treat imported files as untrusted input.
- Measure performance before adopting a more complex renderer.
- Preserve interoperability and user ownership.
- State compatibility limitations clearly.

## Contributing

Bug reports, focused pull requests, mathematical test cases, and legally shareable sample geometry files are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before substantial changes.

## License and third-party components

PnM-authored source code is distributed under the MIT License. See [LICENSE](LICENSE).
Third-party dependencies retain their own licenses; the MIT license does not relicense them.

- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) lists direct dependencies, report tooling, and upstream sources.
- [THIRD_PARTY_LICENSES.html](THIRD_PARTY_LICENSES.html) is the index for generated Rust and npm dependency reports.
- [docs/LICENSING.md](docs/LICENSING.md) explains the dependency policy and report workflow.
- [docs/COPYRIGHT_AUDIT.md](docs/COPYRIGHT_AUDIT.md) records the latest dependency inventory, open decisions, and release-readiness status.

Generate the full, version-specific reports after installing dependencies and creating lockfiles:

```powershell
.\scripts\generate-third-party-licenses.ps1
```

```bash
./scripts/generate-third-party-licenses.sh
```

Review unknown or unusual license entries manually. Commit the generated lockfiles and reviewed reports before publishing a release. The web build copies the attribution documents into `apps/web/public/third-party/`, so they are included in the deployed site at `/third-party/THIRD_PARTY_LICENSES.html`.

---

*Punctum et Motus — from points to motion.*
