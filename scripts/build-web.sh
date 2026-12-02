#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
output="${1:-.local/web-dist}"
cargo build --locked --release --target wasm32-unknown-unknown -p sov-time-web
target_dir="$(cargo metadata --locked --no-deps --format-version 1 |
  python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
mkdir -p "$output/wasm"
wasm-bindgen --target web --out-name sov_time_web --no-typescript --out-dir "$output/wasm" \
  "$target_dir/wasm32-unknown-unknown/release/sov-time-web.wasm"
cp apps/web/static/index.html apps/web/static/bootstrap.js apps/web/static/workbench.css "$output/"
