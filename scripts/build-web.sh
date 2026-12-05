#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/../apps/web"
npm run build
