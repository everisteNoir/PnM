#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
command -v dx >/dev/null 2>&1 || {
  echo "Dioxus CLI not found. Install with: cargo install dioxus-cli --version 0.7.11 --locked" >&2
  exit 1
}
dx serve --web
