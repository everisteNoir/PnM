#!/usr/bin/env sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
command -v wasm-pack >/dev/null 2>&1 || {
  echo "wasm-pack is required: cargo install wasm-pack --locked" >&2
  exit 1
}
rustup target add wasm32-unknown-unknown
cd "$ROOT/apps/web"
wasm-pack build ../../crates/pnm-wasm --target web --out-dir ../../apps/web/public/wasm --out-name pnm_core --release
