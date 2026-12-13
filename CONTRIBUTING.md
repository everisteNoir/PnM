# Contributing to PnM

Thank you for considering a contribution to Punctum et Motus.

## Project principles

- Rust is the source of truth for geometry, construction semantics, document validation, and export behavior.
- Svelte/TypeScript is the presentation and browser interaction layer; do not reimplement geometry rules in the frontend.
- Keep `pnm-core` independent from UI and platform code.
- Treat project files and imported formats as untrusted input.
- Make performance claims only from reproducible benchmarks.
- Avoid adding dependencies without a clear functional or measured benefit.

## Development setup

Requirements: Rust stable (MSRV 1.90), `wasm32-unknown-unknown`, `wasm-pack`, Node.js 22.13+, npm, and Tauri platform prerequisites for desktop work.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
cd apps/web
npm install
```

## Checks before opening a pull request

From the repository root:

```bash
cargo fmt --all -- --check
cargo test -p pnm-core
cargo clippy -p pnm-core --all-targets -- -D warnings
cargo check -p pnm-wasm --target wasm32-unknown-unknown
```

From `apps/web`:

```bash
npm run check
npm run build
```

For desktop changes, also run `cargo check` from `src-tauri` on a machine with the platform's Tauri prerequisites installed.

## Geometry changes

- Add unit tests for valid and invalid constructions.
- Include degenerate and non-finite input cases where relevant.
- Preserve stable object IDs.
- Validate all references before accepting project data.
- Document numerical tolerances and approximation behavior.
- Keep serialization changes versioned and provide migration tests when needed.

## Format adapters

Do not commit proprietary or copyrighted sample files unless redistribution is permitted. Record format versions, source, licensing, parser limitations, and semantic fidelity in `docs/COMPATIBILITY.md`.

## Performance changes

Add or update a benchmark scenario before claiming an optimization. Record hardware, operating system, browser/WebView version, build mode, scene size, and measured results.

## Security

- Avoid `unsafe` in the core unless the need is documented and reviewed.
- Never execute code from imported projects.
- Bound parser input and resource usage.
- Do not add broad Tauri permissions for convenience.
- Do not insert untrusted imported text as raw HTML.

## Dependency licenses and attribution

Before adding or upgrading a dependency:

- Check its declared SPDX license, upstream repository, maintenance status, and any bundled assets.
- Prefer well-maintained permissive dependencies where they meet the technical requirements.
- Do not add unknown, non-commercial, source-available, or copyleft-licensed dependencies without documenting and reviewing the implications first.
- Preserve upstream copyright and license notices; do not assume the repository's license covers third-party code.
- Keep `Cargo.lock`, `src-tauri/Cargo.lock`, and `apps/web/package-lock.json` committed and update them with dependency changes.
- Run `scripts/generate-third-party-licenses.ps1` on Windows or `scripts/generate-third-party-licenses.sh` on Linux/macOS, inspect all generated reports, and commit the updated reports and copied license texts.

See [docs/LICENSING.md](docs/LICENSING.md) for the full policy and tooling details.

## License of contributions

PnM is distributed under the [PolyForm Noncommercial 1.0.0](LICENSE) license. By opening a pull request you agree that your contribution is licensed under it, and you confirm you have the right to contribute it.

## Pull requests

Keep changes focused. Describe behavior changes, tests run, known limitations, and any file-format compatibility implications. Include screenshots or short recordings for significant UI changes.
