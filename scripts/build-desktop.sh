#!/usr/bin/env sh
set -eu
ROOT="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
cd "$ROOT/src-tauri"
exec "$ROOT/apps/web/node_modules/.bin/tauri" build
