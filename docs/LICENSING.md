# Licensing and third-party attribution

## Project license

Original PnM source code is licensed under PolyForm Noncommercial 1.0.0 (SPDX `PolyForm-Noncommercial-1.0.0`); everything published before 0.4.0 was under MIT. See the root `LICENSE` file.
Cargo packages declare `license = "PolyForm-Noncommercial-1.0.0"`; the web package also declares
`"license": "PolyForm-Noncommercial-1.0.0"` in `apps/web/package.json`.

PnM's license applies to PnM-authored code only. It does not convert dependency
code, trademarks, logos, fonts, datasets, sample documents, or other third-party
assets into material under that license.

## Dependency policy

Before adding or upgrading any dependency:

1. Identify direct and transitive packages and their declared SPDX licenses.
2. Prefer permissive, well-maintained dependencies where technically suitable.
3. Do not add a dependency with an unknown, source-available, non-commercial, or
   copyleft license without explicitly reviewing its implications first.
4. Preserve all copyright and license notices required by each dependency.
5. Update and commit `Cargo.lock`, `src-tauri/Cargo.lock`, and
   `apps/web/package-lock.json` when those dependency graphs are changed.
6. Run `scripts/generate-third-party-licenses.ps1` or
   `scripts/generate-third-party-licenses.sh` and review the generated reports.
7. Include the generated `THIRD_PARTY_LICENSES*.html`, JSON inventory, and copied
   license texts with source/binary releases where applicable.

The allow-list in `about.toml` is an explicit review boundary, not blanket legal
approval for every package carrying one of those identifiers. A license report
must still be inspected, particularly for compound SPDX expressions and unusual
copyright notices.

## Distribution in web and desktop builds

The frontend build runs `scripts/copy-third-party-notices.mjs` and copies the project
PnM license, direct dependency notices, the generated report index, any generated
Rust/npm HTML reports, the npm JSON inventory, and detected npm license texts into
`apps/web/public/third-party/`. This makes attribution material part of the static
web deployment. The copied directory is a generated build input and is ignored by
Git; its tracked sources and report outputs remain at the repository root.

The Tauri bundle declares the project `LICENSE` as its license file and installs `LICENSE`,
`THIRD_PARTY_NOTICES.md`, every `THIRD_PARTY_LICENSES*` report, the npm license texts, and
this guide under the app's `licenses/` resource directory. Generate full reports before a
desktop release. The web UI status bar links to the deployed index.

## Rust dependency reports

PnM uses `cargo-about` to inspect the Rust workspace and the separately managed
Tauri desktop crate. `about.toml` defines the accepted SPDX identifiers and asks
the scanner to include build, development, and transitive dependencies.
`about.hbs` controls the HTML report layout.

## npm dependency reports

PnM currently pins `license-checker-rseidelsohn` 5.0.1 (BSD-3-Clause) as an
external audit tool, not as a runtime application dependency, to inspect
`apps/web/node_modules`. It emits a JSON inventory and copies discovered license
files. A small Node script renders the inventory as HTML. This package's maintainer
has announced a transition to `@lizenz/checker`; re-evaluate the replacement and its
Node.js requirements before changing the pinned tool. The tool itself is recorded in
`THIRD_PARTY_NOTICES.md` as development/reporting tooling.

## Lockfiles and reproducibility

`Cargo.lock`, `src-tauri/Cargo.lock`, and `apps/web/package-lock.json` are committed and
are the source of truth for the dependency inventory. CI and release builds use `npm ci`
and `cargo ... --locked`, and the license-audit workflow fails if a lockfile is missing
or out of sync with its manifest; it never generates one.

`scripts/check-license-reports.mjs` (run by the generator scripts and by CI) verifies:

- every npm lockfile entry has a license inside `scripts/license-policy.json`
  (packages listed under `reviewRequired` are reported for owner review, not silently accepted);
- every non-optional npm lockfile package appears in `THIRD_PARTY_LICENSES_NPM.json` with the
  same version and license, and its license text file exists;
- every crate that `cargo tree` resolves for the Windows, Linux, macOS (and, for the core,
  wasm32) targets appears in the matching Rust report, and no report lists a crate that is
  no longer in its lockfile;
- first-party manifests declare `PolyForm-Noncommercial-1.0.0` and `LICENSE` keeps its `Required Notice:` line and liability section.

The npm scan reads the *installed* tree, so optional platform binaries (for example
`lightningcss-*`, `@rolldown/binding-*`, `@tauri-apps/cli-*`) appear in the report only for
the platform that ran it. Their licenses are checked from the lockfile; the platform-specific
packages share the license of their parent package. Rust reports are reproducible byte for
byte from the lockfiles (`cargo about ... --locked`), and CI compares them.

## Git attributes

`.gitattributes` normalizes text files to LF for consistent diffs across Windows,
macOS, and Linux, keeps binary assets (including `.wasm`, image, icon, and archive
files) out of text conversion, and marks generated build output as generated for
GitHub language statistics. `.editorconfig` provides matching editor defaults.

## Audit record

The current inventory, open owner decisions, and distribution-readiness verdict are in
[`COPYRIGHT_AUDIT.md`](COPYRIGHT_AUDIT.md).

## Legal note

Automated license tools can miss or misidentify license information. The generated
reports are an engineering aid, not legal advice. If PnM is later distributed
commercially or bundles components under less familiar terms, conduct a manual
review of the exact versions and assets being shipped.
