#!/usr/bin/env bash
set -euo pipefail

mkdir -p "${1:?usage: build-npm.sh OUTPUT_DIRECTORY}"
output="$(cd "$1" && pwd)"
readonly output
cd "$(dirname "$0")"
staging="$(mktemp -d)"
readonly staging
trap 'rm -rf "$staging"' EXIT

cargo build --locked --release --target wasm32-unknown-unknown
module=target/wasm32-unknown-unknown/release/packed_arena_wasm.wasm
readonly module
cp -R npm/. "$staging"
cp README.md ../../LICENSE "$staging"
wasm-bindgen --target nodejs --out-dir "$staging/node" "$module"
wasm-bindgen --target web --out-dir "$staging/web" "$module"
echo '{"type":"module"}' > "$staging/web/package.json"
npm pack "$staging" --pack-destination "$output"
