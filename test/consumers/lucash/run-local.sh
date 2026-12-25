#!/usr/bin/env bash
set -euo pipefail

repository="$(cd "$(dirname "$0")/../../.." && pwd)"
if ! git -C "$repository" diff --quiet HEAD; then
  echo "commit your changes first: this test installs HEAD" >&2
  exit 1
fi
version="$(python3 "$repository/release/versions.py" show)"
mirror="$(mktemp -d)"
trap 'rm -rf "$mirror"' EXIT
package="$mirror/github.com/lucash-org/packed-arena"
mkdir -p "$package"
git -C "$repository" archive HEAD | tar -x -C "$package"
git -C "$package" init -q
git -C "$package" add -A
git -C "$package" -c user.name=test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm "Test package"
git -C "$package" tag "v$version"

export LUCASH_GIT_MIRROR="$mirror" LUCASH_PROXY=direct LUCASH_SUMDB=off
"$(dirname "$0")/run.sh" "$version" "$(git -C "$package" rev-parse HEAD)"
