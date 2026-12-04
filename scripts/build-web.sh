#!/usr/bin/env bash
# The distribution controller supplies the stage and Cargo target.
set -euo pipefail
if (( $# != 2 )) || [[ "$1" != /* ]] || [[ "${2:-}" != --locked && "${2:-}" != --frozen ]]; then
  printf '%s\n' 'Use: node scripts/web-dist.mjs build --development' >&2
  exit 2
fi
output="$1"
[[ -d "$output/wasm" && "${CARGO_TARGET_DIR:-}" == "$PWD/.local/build-work/cargo" \
   && "$output" == "$PWD/.local/build-work/stage/web" ]] || exit 2
cargo build "$2" --release --target wasm32-unknown-unknown -p sov-time-web
wasm-bindgen --target web --out-name sov_time_web --no-typescript --out-dir "$output/wasm" \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/sov-time-web.wasm"
