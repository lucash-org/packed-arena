#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
output="$(mkdir -p "${1:?usage: build-npm.sh OUTPUT_DIRECTORY}" && cd "$1" && pwd)"
staging="$(mktemp -d)"
trap 'rm -rf "$staging"' EXIT

cargo build --locked --release --target wasm32-unknown-unknown
module=target/wasm32-unknown-unknown/release/packed_arena_wasm.wasm
cp -R npm/. "$staging"
cp README.md ../../LICENSE "$staging"
wasm-bindgen --target nodejs --out-dir "$staging/node" "$module"
wasm-bindgen --target web --out-dir "$staging/web" "$module"
echo '{"type":"module"}' > "$staging/web/package.json"
npm pack "$staging" --pack-destination "$output"
