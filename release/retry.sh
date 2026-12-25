#!/usr/bin/env bash
set -uo pipefail

attempts="${RETRY_ATTEMPTS:-24}"
pause="${RETRY_PAUSE:-30}"

for ((attempt = 1; attempt <= attempts; attempt++)); do
  "$@" && exit 0
  status=$?
  if ((attempt < attempts)); then
    echo "attempt $attempt of $attempts failed; the registry index can be out of date" >&2
    sleep "$pause"
  fi
done
exit "$status"
