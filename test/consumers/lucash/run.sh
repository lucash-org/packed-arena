#!/usr/bin/env bash
set -euo pipefail

version="$1"
commit="$2"
source="$(cd "$(dirname "$0")" && pwd)"
project="$(mktemp -d)"
readonly version commit source project
trap 'rm -rf "$project"' EXIT
export LUCASH_CACHE="$project/cache"

cd "$project"
# The checked-in fixture imports current source for static analysis. Materialize
# the identical fixture against the exact published version for registry testing.
sed "s|^import \* as arena from \"../../../bindings/lucash/mod.lsh\"$|import * as arena from \"gh:lucash-org/packed-arena@=$version\"|" "$source/consumer.lsh" > consumer.lsh
grep -Fx "import * as arena from \"gh:lucash-org/packed-arena@=$version\"" consumer.lsh
printf '[dependencies]\npacked-arena = "gh:lucash-org/packed-arena@=%s"\n' "$version" > lucash.toml
lv sync
grep -Fx "version = \"$version\"" lucash.lock
grep -Fx "commit = \"$commit\"" lucash.lock
lsc --level strong consumer.lsh

output="$(lucash consumer.lsh)"
readonly output
if [[ "$output" != $'lambda 0\n3 99\n0 0' ]]; then
  printf 'unexpected output:\n%s\n' "$output" >&2
  exit 1
fi

sed 's/arena.lift(free, 2, 100)/arena.lift(free, -1, 100)/' consumer.lsh > broken.lsh
code=0
declare -i code
error="$(lucash broken.lsh 2>&1 >/dev/null)" || code=$?
readonly error
if [[ "$code" != 2 || "$error" != *'breaks `requires amount >= 0'* ]]; then
  printf 'the contract did not stop a wrong call (status %s):\n%s\n' "$code" "$error" >&2
  exit 1
fi
echo "packed-arena $version passed on $(lucash --version), $(uname -sm)"
