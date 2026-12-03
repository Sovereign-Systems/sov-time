#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

fail() {
  printf '%s\n' "$1" >&2
  exit 1
}

if (( $# > 1 )) || [[ ! "${1:-3000}" =~ ^[0-9]{1,5}$ ]] || (( 10#${1:-3000} > 65535 )); then
  fail "Usage: bash scripts/start-web.sh [port from 0 to 65535]"
fi
port="${1:-3000}"

for tool in node python3 rustup cargo rustc wasm-bindgen; do
  command -v "$tool" >/dev/null || fail "Missing $tool. See docs/DEPLOYMENT.md for setup."
done

[[ "$(node --version)" == v24.* ]] || fail "SOV-TIME requires Node.js 24."
rust_version="$(sed -nE 's/^channel = "([0-9.]+)"$/\1/p' rust-toolchain.toml)"
rustup toolchain list | awk -v version="$rust_version" 'index($1, version "-") == 1 {found=1} END {exit !found}' ||
  fail "Install the pinned Rust toolchain $rust_version. See docs/DEPLOYMENT.md."
[[ "$(rustc --version)" == "rustc $rust_version "* && "$(cargo --version)" == "cargo $rust_version "* ]] ||
  fail "The active Rust and Cargo versions must match $rust_version."
rustup target list --installed --toolchain "$rust_version" | grep -Fxq wasm32-unknown-unknown ||
  fail "Install the wasm32-unknown-unknown Rust target. See docs/DEPLOYMENT.md."
bindgen_version="$(awk -F'"' '/^name = "wasm-bindgen"$/ {getline; print $2}' Cargo.lock)"
[[ "$(wasm-bindgen --version)" == "wasm-bindgen $bindgen_version" ]] ||
  fail "Install wasm-bindgen-cli $bindgen_version. See docs/DEPLOYMENT.md."

export CARGO_TARGET_DIR="$PWD/.local/target"
if ! node scripts/web-dist.mjs check; then
  printf '%s\n' "Building the release WASM distribution in .local/web-dist"
  source_fingerprint="$(node scripts/web-dist.mjs source)"
  bash scripts/build-web.sh
  node scripts/web-dist.mjs seal "$source_fingerprint"
fi
exec node scripts/serve-web.mjs .local/web-dist "$port"
