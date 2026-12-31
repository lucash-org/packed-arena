#!/usr/bin/env bash
set -uo pipefail

# lsc-expect-error: the public retry wrapper accepts an optional environment override in plain Bash.
attempts="${RETRY_ATTEMPTS:-24}"
# lsc-expect-error: the public retry wrapper accepts an optional environment override in plain Bash.
pause="${RETRY_PAUSE:-30}"

for ((attempt = 1; attempt <= attempts; attempt++)); do
  # lsc-expect-error: this retry wrapper intentionally dispatches the caller-provided command.
  "$@" && exit 0
  # lsc-expect-error: keep the changing exit status as a plain Bash scalar.
  status=$?
  if ((attempt < attempts)); then
    echo "attempt $attempt of $attempts failed; the registry index can be out of date" >&2
    sleep "$pause"
  fi
done
exit "$status"
