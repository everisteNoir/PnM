# Third-party notices

PnM's original source code is distributed under the MIT License in [`LICENSE`](LICENSE).
That project license does **not** replace or relicense the licenses of third-party
components. Each dependency retains its own license and copyright notices.

This file records the direct dependencies declared by the PnM 0.4.0 manifests.
It is not a complete transitive inventory: the complete, version-specific inventories
are the generated reports listed under "Generated reports" below, built from the
committed lockfiles. See [`docs/LICENSING.md`](docs/LICENSING.md) and
[<https://github.com/everisteNoir/PnM/blob/main/docs/COPYRIGHT_AUDIT.md>](https://github.com/everisteNoir/PnM/blob/main/docs/COPYRIGHT_AUDIT.md).

## Direct Rust dependencies

| Component | Manifest declaration | Declared license | Upstream |
|---|---:|---|---|
| `serde` | `1` | MIT OR Apache-2.0 | <https://github.com/serde-rs/serde> |
| `serde_json` | `1` | MIT OR Apache-2.0 | <https://github.com/serde-rs/json> |
| `wasm-bindgen` | `0.2` | MIT OR Apache-2.0 | <https://github.com/wasm-bindgen/wasm-bindgen> |
| `serde-wasm-bindgen` | `0.6` | MIT | <https://github.com/RReverser/serde-wasm-bindgen> |
| `tauri` | `2.13.0` | Apache-2.0 OR MIT | <https://github.com/tauri-apps/tauri> |
| `tauri-build` | `2` | Apache-2.0 OR MIT | <https://github.com/tauri-apps/tauri> |

The exact versions selected by Cargo are defined by `Cargo.lock` and
`src-tauri/Cargo.lock`. The license report generator scans both dependency graphs,
including transitive and build dependencies.

## Direct npm dependencies

Versions and license identifiers below are taken from the current
[`apps/web/package.json`](apps/web/package.json) declarations and upstream package
metadata. The npm report generator scans the installed dependency tree, including
transitive packages.

| Package | Declared version | Declared license | Upstream |
|---|---:|---|---|
| `svelte` | `5.60.2` | MIT | <https://github.com/sveltejs/svelte> |
| `katex` | `0.19.1` | MIT | <https://github.com/KaTeX/KaTeX> |
| `@sveltejs/vite-plugin-svelte` | `7.3.3` | MIT | <https://github.com/sveltejs/vite-plugin-svelte> |
| `@tauri-apps/cli` | `2.13.0` | Apache-2.0 OR MIT | <https://github.com/tauri-apps/tauri> |
| `svelte-check` | `4.7.9` | MIT | <https://github.com/sveltejs/language-tools> |
| `typescript` | `5.9.3` | Apache-2.0 | <https://github.com/microsoft/TypeScript> |
| `vite` | `8.4.1` | MIT | <https://github.com/vitejs/vite> |

KaTeX typesets the mathematical notation of the interface. It is bundled as a chunk of its own, loaded on
demand, with its woff2 fonts (part of the KaTeX package, under its MIT license). Its dependency `commander`
(MIT) serves only KaTeX's command-line tool and is not bundled.

## Development and reporting tools (not bundled as PnM runtime dependencies)

| Tool | Version used by report scripts | License | Purpose |
|---|---:|---|---|
| `cargo-about` | `0.9.3` | Apache-2.0 OR MIT | Generates Rust dependency attribution reports |
| `license-checker-rseidelsohn` | `5.0.1` | BSD-3-Clause | Scans the installed npm dependency graph |

These are invoked only by the report-generation scripts/CI; they are not application
runtime dependencies and are not shipped with the web or desktop application.

## Weak-copyleft components (MPL-2.0)

The following third-party components are licensed under the Mozilla Public License 2.0
(file-level weak copyleft). Versions are those pinned by the lockfiles at the time of
the 2026-12-05 audit (see [docs/COPYRIGHT_AUDIT.md](https://github.com/everisteNoir/PnM/blob/main/docs/COPYRIGHT_AUDIT.md)).

| Component | Version | Where it is used | Shipped to end users? | Source |
|---|---:|---|---|---|
| `cssparser` | `0.38.0` | Rust, Tauri desktop (transitive) | Yes, compiled into the desktop binary | <https://crates.io/crates/cssparser/0.38.0> |
| `cssparser-macros` | `0.7.1` | Rust, Tauri desktop (proc-macro) | Build-time only | <https://crates.io/crates/cssparser-macros/0.7.1> |
| `selectors` | `0.41.0` | Rust, Tauri desktop (transitive) | Yes, compiled into the desktop binary | <https://crates.io/crates/selectors/0.41.0> |
| `dtoa-short` | `0.3.5` | Rust, Tauri desktop (transitive) | Yes, compiled into the desktop binary | <https://crates.io/crates/dtoa-short/0.3.5> |
| `option-ext` | `0.2.0` | Rust, Tauri desktop (transitive) | Yes, compiled into the desktop binary | <https://crates.io/crates/option-ext/0.2.0> |
| `lightningcss` and `lightningcss-*` platform packages | `1.33.0` | npm, Vite build tool | No (build tool; its output is not a copy of its code) | <https://github.com/parcel-bundler/lightningcss> |

PnM has **not modified** these components. Their MPL-2.0 license applies to their own
files only; it does not change PnM's MIT license. The complete MPL-2.0 text is included
in the generated Rust and npm reports. Anyone who receives a PnM desktop binary may obtain
the exact source of the Rust crates above from the crates.io links in this table (the
versions are fixed by `src-tauri/Cargo.lock`). If PnM ever modifies an MPL-covered file and
distributes it, the modified files must be published under MPL-2.0.

Other notable licenses in the desktop graph: `target-lexicon` (Apache-2.0 WITH
LLVM-exception), `tao`/`dpi` (Apache-2.0, `dpi` also MIT), `brotli` (BSD-3-Clause AND MIT),
`foldhash` (Zlib), and `unicode-ident` and the `icu_*` family (Unicode-3.0). Crates offered
under a choice of licenses (for example `MIT OR Apache-2.0`) are reported under the license
selected by `cargo-about`; PnM may use them under any of the offered licenses.

## Other assets and tools

- The icon of the web app, `apps/web/public/icon.svg` ("P&M"), was drawn for PnM as plain strokes. It
  contains no letter from a font and no artwork from elsewhere, and is under PnM's MIT license.
- PnM application icon files under `src-tauri/icons/` are not the Tauri project logo.
  Their authorship and the origin of the letter-form used in them are **not yet
  confirmed by the project owner**; see <https://github.com/everisteNoir/PnM/blob/main/docs/COPYRIGHT_AUDIT.md>.
- The web UI uses system font stacks; no third-party font files are currently
  vendored in the source tree.
- Tauri's source code is licensed under MIT or Apache-2.0 where applicable. The
  Tauri logo artwork has separate CC-BY-NC-ND terms; PnM does not use Tauri's logo
  as its application icon. See <https://github.com/tauri-apps/tauri>.

## Methods written anew

No code of these projects is in PnM; their published methods are used, and they are named in the source files that do so.

| Project | License | Used for | Upstream |
|---|---|---|---|
| Origamio (Hannes Gao) | MIT | Folded paper as layers that each have a region and a motion, in `crates/pnm-core/src/stack.rs` | <https://github.com/hannesgao/Origamio> |
| FOLD (Erik Demaine, Jason Ku, Robert Lang) | MIT | The file format that `crates/pnm-import/src/fold.rs` reads and writes | <https://github.com/edemaine/fold> |
| Origami Simulator (Amanda Ghassaei, Erik Demaine, Neil Gershenfeld) | MIT | The bar-and-hinge model in `crates/pnm-core/src/simulate.rs` | <https://github.com/amandaghassaei/OrigamiSimulator> |

## Generated reports

After running the license generation script, the repository contains:

- `THIRD_PARTY_LICENSES.html` — index of the complete Rust and npm reports.
- `THIRD_PARTY_LICENSES_RUST_CORE.html` — Rust core/WASM workspace and transitive crates.
- `THIRD_PARTY_LICENSES_RUST_DESKTOP.html` — Tauri desktop shell and transitive crates.
- `THIRD_PARTY_LICENSES_NPM.html` and `THIRD_PARTY_LICENSES_NPM.json` — npm dependency tree.
- `THIRD_PARTY_NPM_LICENSE_FILES/` — copies of npm package license files where detected.

Regenerate these files whenever dependency manifests or lockfiles change. Review
unknown or guessed license results manually; automated detection is not legal advice.

## Documentation site

The page at `/docs/` loads [docsify](https://github.com/docsifyjs/docsify) 5.1.0 (MIT) from `cdn.jsdelivr.net`. PnM does not redistribute it, and the app itself does not use it.
