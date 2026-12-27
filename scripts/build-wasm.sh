#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$HOME/.cargo/env" 2>/dev/null || true

wasm-pack build "$ROOT/crates/weather-wasm" \
  --target web \
  --release \
  --out-dir "$ROOT/apps/web/src/wasm" \
  --out-name weather_wasm

rm -f "$ROOT/apps/web/src/wasm/.gitignore" "$ROOT/apps/web/src/wasm/package.json" "$ROOT/apps/web/src/wasm/README.md"
ls -lh "$ROOT/apps/web/src/wasm/"
