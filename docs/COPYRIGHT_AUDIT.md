# Copyright and license audit

Audit date: 2026-12-05. Scope: PnM 0.3.0 source tree at `D:\PnM`, lockfiles as committed or present in the working tree on that date.
This is an engineering audit, not legal advice. Nothing here has been reviewed by a lawyer.

Status words used below:

- **Verified** – checked against files or tool output in this audit.
- **Not verified** – not checked; stated so that nobody assumes otherwise.
- **Needs review** – a judgement call for the project owner.
- **Do not distribute before resolving** – blocks a release of that kind.

## 1. PnM's own license

| Item | Finding | Status |
|---|---|---|
| `LICENSE` | Standard MIT text. A later edit had removed the liability-disclaimer paragraph ("IN NO EVENT SHALL THE AUTHORS…") and changed the holder. Restored to the exact initial-commit text. | Verified (restored) |
| Copyright holder | **Decided by the owner on 2026-12-05:** `Copyright (c) 2026 PnM contributors`. The disclaimer paragraph is intact. `src-tauri/Cargo.toml` already uses `authors = ["PnM contributors"]`. | Resolved |
| SPDX | Root `Cargo.toml` `license = "MIT"` (inherited by `pnm-core`, `pnm-wasm`), `src-tauri/Cargo.toml` `license = "MIT"`, `apps/web/package.json` `"license": "MIT"`, `tauri.conf.json` `bundle.license = "MIT"`. All consistent and valid SPDX. | Verified |
| Separation of PnM code and third-party code | `README.md`, `THIRD_PARTY_NOTICES.md` and `docs/LICENSING.md` state that MIT covers PnM-authored code only and does not relicense dependencies. No file claims ownership of dependency code. | Verified |
| Per-file headers | No source file carries a copyright or SPDX header. Not required by MIT; a repository-level `LICENSE` is sufficient. | Verified |
| Code of unknown origin | No copied snippets found by search (no copyright strings, URLs or vendored code in `crates/`, `apps/web/src`, `src/`). Authorship of the code itself is taken from the repository history (two commits by one author). | Verified (search), authorship not independently verifiable |
| Legacy Dioxus scaffold | `src/`, `Dioxus.toml`, `assets/main.css` reference Dioxus, which is in no lockfile and is not built by any workflow. Not removed (out of scope); if revived it will add a new dependency graph that must be audited. | Needs review (cleanup) |

## 2. Dependency inventory

Counts exclude PnM's own crates and the root `package.json`.

| Graph | Total | Runtime (shipped) | Build / dev only | Source of truth |
|---|---:|---:|---:|---|
| Rust core + WASM (`Cargo.lock`) | 25 resolved | 24 | 1 | `cargo tree --locked`, targets wasm32 + Windows/Linux/macOS |
| Rust desktop (`src-tauri/Cargo.lock`) | 298 resolved on Windows/Linux/macOS (the lockfile lists 406) | 276 (`-e normal`) | 22 | `cargo tree --locked` per target |
| npm (`apps/web/package-lock.json`) | 83 lock entries | 19 production, 64 dev (40 of those are optional platform binaries for other operating systems) | 64 | lockfile `dev`/`optional` flags |

The 107 other crates in `src-tauri/Cargo.lock` (406 minus the 298 and `pnm-desktop`) are not resolved for any supported desktop target (Android, Redox, WASI, optional features such as `reqwest`/`hyper`, old `windows-*` 0.42). They are listed by neither the report nor this audit. If an Android/iOS/other target is added, regenerate and re-audit.

### Declared license by SPDX expression

**Rust core + WASM (25):** 19 `MIT OR Apache-2.0`, 3 `MIT`, 1 `Apache-2.0 OR MIT`, 1 `Unlicense OR MIT`, 1 `(MIT OR Apache-2.0) AND Unicode-3.0`.

**Rust desktop (298):** 131 `MIT OR Apache-2.0`, 78 `MIT`, 30 `Apache-2.0 OR MIT`, 18 `Unicode-3.0`, 6 `MIT/Apache-2.0`, 6 `Zlib OR Apache-2.0 OR MIT`, **5 `MPL-2.0`**, 4 `Unlicense OR MIT`, 2 `MIT OR Apache-2.0 OR Zlib`, 2 `MIT OR Zlib OR Apache-2.0`, 2 `BSD-3-Clause`, 2 `Unlicense/MIT`, 2 `Apache-2.0/MIT`, and one each of: `CC0-1.0 OR MIT-0 OR Apache-2.0`, `Apache-2.0 AND MIT` (`dpi`), `BSD-3-Clause AND MIT` (`brotli`), `BSD-3-Clause/MIT`, `0BSD OR MIT OR Apache-2.0`, `Zlib` (`foldhash`), `Apache-2.0 / MIT`, `Apache-2.0` (`tao`), `Apache-2.0 WITH LLVM-exception` (`target-lexicon`), `(MIT OR Apache-2.0) AND Unicode-3.0`.

**npm (83 lock entries):** 53 `MIT`, 12 `Apache-2.0 OR MIT`, 4 `Apache-2.0`, **12 `MPL-2.0`**, 1 `ISC`, 1 `BSD-3-Clause`. All 12 MPL-2.0 entries are `lightningcss` and its platform binaries.

### Classification

| Class | Present? | Detail |
|---|---|---|
| Permissive (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, Unlicense, CC0/0BSD alternatives) | Yes | ~99% of entries |
| Weak copyleft | **Yes: MPL-2.0** | Rust: `cssparser` 0.38.0, `cssparser-macros` 0.7.1, `selectors` 0.41.0, `dtoa-short` 0.3.5, `option-ext` 0.2.0 (all desktop; `cssparser-macros` is a proc-macro, the other four are linked into the binary). npm: `lightningcss` 1.33.0 and 11 platform packages (dev/build tool, optional, not shipped). |
| Strong copyleft (GPL, AGPL), LGPL | None found in the resolved graphs | Verified from declared SPDX expressions. Note: on Linux the desktop app links the system WebKitGTK (LGPL) dynamically; PnM does not distribute it. |
| Proprietary / commercial | None found in crates or npm | See "Platform runtimes" below for Windows. |
| Unknown / missing | None | Every Rust crate has an SPDX expression; every npm entry has a `license` field and a license text file (checked by `scripts/check-license-reports.mjs`). |

Per-package name, version, license and attribution text: `THIRD_PARTY_LICENSES_RUST_CORE.html`, `THIRD_PARTY_LICENSES_RUST_DESKTOP.html`, `THIRD_PARTY_LICENSES_NPM.html` / `.json`, `THIRD_PARTY_NPM_LICENSE_FILES/`. Source of information for each entry: crate manifests and license-text matching by `cargo-about` 0.9.3; `package.json` metadata read by `license-checker-rseidelsohn` 5.0.1 and cross-checked against `package-lock.json`.

For dual-licensed crates (`MIT OR Apache-2.0`, etc.) PnM uses them under the license `cargo-about` selected (normally MIT). Apache-2.0-only crates (`tao`, `dpi`, `target-lexicon`) were checked for `NOTICE` files in the crates.io sources: none exist, so there is no Apache NOTICE text to carry over.

## 3. Obligations

**Attribution / license text (all permissive and MPL components):** preserve the copyright notice and license text in binary and source distributions. Met by: the generated reports (full text per license group, grouped by distinct copyright text), `THIRD_PARTY_NPM_LICENSE_FILES/`, and the distribution paths in section 5.

**Source disclosure:** only for MPL-2.0 files, and only if PnM modifies them. PnM uses them unmodified, as compiled dependencies. MPL-2.0 §3.2 still requires that recipients of the executable be told where to get the source of the MPL-covered files; `THIRD_PARTY_NOTICES.md` gives exact crates.io URLs and versions fixed by `src-tauri/Cargo.lock`. The MPL-2.0 text is in the Rust and npm reports. MIT PnM code in the same binary is a "Larger Work" (§3.3) and keeps its own license.

**Apache-2.0 (`tao`, `dpi`, `target-lexicon`, `aria-query`, `axobject-query`, `detect-libc`, `typescript`):** license text included in the reports; no NOTICE files found for the Rust crates; npm Apache packages were not checked for `NOTICE` files (npm license-checker copies only license files). **Not verified.**

**Web build:** Svelte's runtime and its dependencies (`clsx`, `esm-env`, `devalue`, `@jridgewell/*`, etc. – the 19 production npm entries) and the Rust/WASM crates are compiled into the deployed JS and `.wasm`; attribution is carried by `/third-party/…` (section 5).

## 4. Report generation: what was actually checked

| Check | Result |
|---|---|
| `THIRD_PARTY_LICENSES_RUST_CORE.html` vs `Cargo.lock` | All 27 lock packages (incl. 2 PnM crates) appear; versions match; Verified |
| `THIRD_PARTY_LICENSES_RUST_DESKTOP.html` vs `cargo tree` for Windows, Linux, macOS | All 298 resolved crates present; the report also contains 13 extra entries (from its wasm32 target setting and `pnm-desktop`); no stale entries vs the lockfile; Verified |
| Rust core report byte-for-byte reproducible | `cargo about generate --locked` output identical to the committed file; Verified |
| npm report vs lockfile | 47 scanned packages = 83 lock entries minus 36 optional platform binaries not installed on Windows x64. Every non-optional lock package is in the report with the same version and license; all 47 have a real license text file; no guessed (`*`) or UNKNOWN licenses. Verified |
| npm optional platform packages (`@rolldown/binding-*`, `@tauri-apps/cli-*`, `lightningcss-*`, `fsevents`) | License checked from the lockfile metadata only; their license *texts* were not scanned. **Not verified** (they share the license of the parent package). |
| Reproducibility on another OS | The npm JSON is platform-dependent (installed tree) and stores local absolute paths (`D:\PnM\…`); CI therefore compares it against the lockfile instead of byte-diffing it. **Needs review**: strip paths in a later change. |
| Allow-list behavior | `about.toml` still lists `OpenSSL`, `BSL-1.0`, `CC0-1.0`, `BSD-2-Clause`, `ISC` etc. that no current dependency needs; nothing was added to pass CI. **Needs review** – decision 4. |
| Negative test | Removing `MIT` from `scripts/license-policy.json` makes the check fail and name each package. Verified |

Fixes made during this audit that the first script run did not cover:

1. `LICENSE` text restored (disclaimer paragraph missing).
2. Desktop bundle only shipped two of the report files, so links in `THIRD_PARTY_LICENSES.html` were dead inside the installed app. All reports, the npm license texts, `LICENSE` and the licensing guide are now bundled under `licenses/` (`cargo check` on `src-tauri` accepted the new resource map; a full installer build was **not** run).
3. `THIRD_PARTY_NOTICES.md` still described reports as unverified and listed MPL crates as "partial"; replaced by the MPL table above.
4. CI/Pages used `npm install` although a lockfile exists → `npm ci`.
5. The audit workflow only generated and uploaded reports. It now fails on missing/out-of-sync lockfiles, licenses outside `about.toml`, stale Rust reports, npm licenses outside `scripts/license-policy.json`, missing license texts, and reports that disagree with the lockfiles; it runs on all pull requests and `v*` tags.
6. The web UI had no path to the license page; a "Licenses" link was added to the status bar.

## 5. Distribution compliance

| Channel | Finding | Status |
|---|---|---|
| GitHub repository | `LICENSE` (fixed), `THIRD_PARTY_NOTICES.md`, reports, npm license texts and lockfiles are present in the working tree **but most are still untracked** (`git status`: `??`). They only count once committed. | **Needs action by owner** (commit when ready) |
| Web (GitHub Pages) | `npm run build` runs `licenses:copy`, which places the index, all reports, `LICENSE`, notices, licensing guide and npm texts in `dist/third-party/`. Static files, no backend. Copy step verified locally; the deployed site and its URL were **not** checked. The status bar link uses a relative `./third-party/…` URL so it works under `/PnM/`. The page itself states that the site's MIT license is separate from dependency licenses. | Verified locally, deployment not verified |
| Desktop (Tauri) | `bundle.licenseFile = ../LICENSE` (shown by installers that support it) plus `licenses/` resource directory with all reports. Frontend assets inside the app also include `/third-party/`. The desktop webview CSP blocks external navigation, and there is no in-app licenses entry that works from inside Tauri (`target="_blank"` links are not opened by the default webview); users find the files in the install directory. A full `tauri build` was **not** run, so the installed layout is unconfirmed. | Partly verified |
| Platform runtimes | Windows installers by default fetch or embed Microsoft's WebView2 runtime, and the `static_vcruntime` crate statically links the MSVC runtime. Those are Microsoft components under Microsoft's own redistribution terms, not covered by the reports. Linux builds depend on system WebKitGTK (LGPL, not redistributed by PnM). | **Needs review** before publishing installers – decision 5 |

## 6. Assets

| Asset | Finding | Status |
|---|---|---|
| `src-tauri/icons/*` (`icon.png`, `32x32`, `128x128`, `128x128@2x`, `256x256`, `icon.ico`, `icon.icns`) | A cream serif capital "P" and a copper dot on a dark square. Not the Tauri logo or Tauri default icon (visually inspected `icon.png`; the others were not individually compared). Author, creation method and the font the "P" was taken from are not recorded anywhere. A glyph drawn from a font can carry that font's license terms. `THIRD_PARTY_NOTICES.md` previously claimed these are "project assets"; that claim is now marked unconfirmed. | **Needs review** – decision 3. **Do not distribute binaries before resolving.** |
| `apps/web/public/icon.svg` | "P&M" in plain strokes, drawn for PnM on 2026-12-23 with no font and no outside artwork. The only icon the web app ships. | Verified |
| Fonts | No font files are vendored. CSS stacks name `Inter`, `Georgia`, system fonts; they are used only if installed on the viewer's device and are not distributed by PnM. | Verified |
| Images / SVG | No image or SVG files in the web app or `public/` (empty). SVG exports are generated by PnM code. | Verified |
| `examples/tangent.pnm.json`, `examples/inequalities.pnm.json`, `examples/conic.pnm.json`, `examples/dandelin.pnm.json` | Small figures made for the guides in `docs/`, no third-party data. | Verified (content) |
| `examples/triangle.pnm.json` | A 12-line sample in PnM's own format, no third-party data seen. | Verified (content), authorship assumed |
| Snippets / templates | None found; `about.hbs` and scripts are PnM-written (cargo-about's template syntax only). | Verified (search) |
| Tauri logo | Not used. Tauri's logo has separate non-commercial terms and must not be added without review. | Verified |

No new assets were downloaded.

## 7. Decisions needed from the project owner

1. ~~Copyright holder~~ **Resolved:** `PnM contributors`. Consider adding a contribution policy (for example in `CONTRIBUTING.md`) stating that contributions are made under the MIT License.
2. **Accept MPL-2.0 for the desktop build?** Five MPL-2.0 crates are linked into the desktop binary through Tauri/wry's HTML/CSS stack (`cssparser`, `selectors`, `dtoa-short`, `option-ext`; `cssparser-macros` at build time). They are unmodified. MPL-2.0 is compatible with distributing a MIT application that links them, provided source for those files remains obtainable (done via the notice) and PnM does not modify them without publishing the changes. `about.toml` already lists MPL-2.0 as accepted with that comment, but the acceptance was made during an earlier run that failed on these crates; I did not reconfirm it for you. The same license appears for `lightningcss` in npm (build tool only, not shipped); it is listed in `scripts/license-policy.json` under `reviewRequired` and CI prints it every run until you decide. Alternatives, if you do not want MPL in the desktop binary, require changing Tauri/wry dependencies; none were changed.
3. **Icon provenance.** Tell me who made the "P" icon and which font (if any) the letter came from, or replace it with an asset you can license clearly. Record the answer in `THIRD_PARTY_NOTICES.md`. **2026-12-23:** the web app now has an icon of its own (`apps/web/public/icon.svg`), so this concerns only the desktop shell, which is not released.
4. **Allow-list hygiene.** `about.toml` accepts `OpenSSL` (advertising clause), `BSL-1.0`, `CC0-1.0`, `BSD-2-Clause`, `ISC`, `Zlib`, which not all current dependencies need. Recommended: remove entries you do not need so a future dependency with that license is flagged. Not changed.
5. **Windows installer runtimes.** Decide how installers handle WebView2 (Tauri default downloads Microsoft's bootstrapper) and review Microsoft's redistribution terms before publishing installers.
6. **Legacy `src/` + `Dioxus.toml` + `assets/main.css`.** Keep, document as legacy, or remove.

## 8. Readiness conclusion

| Distribution | Verdict |
|---|---|
| Public source repository | **Ready after** committing the untracked license files, lockfiles and scripts. No dependency in the audited graphs is strong-copyleft, proprietary or unknown-license. |
| Web app on GitHub Pages | **Ready after** the repo items above and one real deployment check that `/third-party/THIRD_PARTY_LICENSES.html` loads. |
| Desktop installers | **Do not distribute before** decisions 2, 3 and 5, and a real `tauri build` that confirms `licenses/` is installed. |

This does **not** claim full compliance. Not verified: the legal sufficiency of any notice, the contents of built installers, npm `NOTICE` files, optional-platform npm license texts, Android/iOS/other targets, upstream accuracy of declared license metadata, and tools used only on developer or CI machines (`cargo-about`, `license-checker-rseidelsohn`, `wasm-pack`, Tauri CLI), which are not shipped.
