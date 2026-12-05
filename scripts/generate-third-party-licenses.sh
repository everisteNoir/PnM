#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

command -v cargo >/dev/null || { echo "Rust/Cargo is required." >&2; exit 1; }
command -v npm >/dev/null || { echo "Node.js/npm is required." >&2; exit 1; }
command -v node >/dev/null || { echo "Node.js is required." >&2; exit 1; }

if [[ ! -f Cargo.lock ]]; then cargo generate-lockfile; fi
if [[ ! -f src-tauri/Cargo.lock ]]; then (cd src-tauri && cargo generate-lockfile); fi
if [[ ! -f apps/web/package-lock.json ]]; then
  (cd apps/web && npm install --package-lock-only --ignore-scripts --no-audit --no-fund)
fi

(cd apps/web && npm ci --ignore-scripts --no-audit --no-fund)
rm -rf THIRD_PARTY_NPM_LICENSE_FILES
(
  cd apps/web
  npx --yes license-checker-rseidelsohn@5.0.1 \
    --json \
    --out ../../THIRD_PARTY_LICENSES_NPM.json \
    --files ../../THIRD_PARTY_NPM_LICENSE_FILES \
    --unknown \
    --excludePrivatePackages
)

if ! command -v cargo-about >/dev/null; then
  cargo install --locked --version 0.9.3 --features cli cargo-about
fi

cargo about generate --manifest-path Cargo.toml --workspace --fail --locked \
  --config about.toml --output-file THIRD_PARTY_LICENSES_RUST_CORE.html about.hbs
cargo about generate --manifest-path src-tauri/Cargo.toml --fail --locked \
  --config about.toml --output-file THIRD_PARTY_LICENSES_RUST_DESKTOP.html about.hbs

node scripts/render-npm-license-report.mjs
node scripts/render-license-index.mjs
node scripts/check-license-reports.mjs

echo "License reports generated. Review all reports and commit lockfiles before release."
