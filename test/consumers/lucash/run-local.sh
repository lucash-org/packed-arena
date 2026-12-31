#!/usr/bin/env bash
set -euo pipefail

repository="$(cd "$(dirname "$0")/../../.." && pwd)"
readonly repository
if ! git -C "$repository" diff --quiet HEAD; then
  echo "commit your changes first: this test installs HEAD" >&2
  exit 1
fi
version="$(python3 "$repository/release/versions.py" show)"
readonly version
mirror="$(mktemp -d)"
readonly mirror
trap 'rm -rf "$mirror"' EXIT
package="$mirror/github.com/lucash-org/packed-arena"
readonly package
mkdir -p "$package"
git -C "$repository" archive HEAD | tar -x -C "$package"
git -C "$package" init -q
git -C "$package" add -A
git -C "$package" -c user.name=test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm "Test package"
git -C "$package" tag "v$version"

export LUCASH_GIT_MIRROR="$mirror" LUCASH_PROXY=direct LUCASH_SUMDB=off
bash -- "$(dirname "$0")/run.sh" "$version" "$(git -C "$package" rev-parse HEAD)"
