#!/usr/bin/env bash
set -uo pipefail

# lsc-expect-error: the public retry wrapper accepts an optional environment override in plain Bash.
attempts="${RETRY_ATTEMPTS:-24}"
# lsc-expect-error: the public retry wrapper accepts an optional environment override in plain Bash.
pause="${RETRY_PAUSE:-30}"

# Never interpret an environment override as a shell arithmetic expression.
readonly attempts pause
if [[ ! "$attempts" =~ ^[1-9][0-9]{0,8}$ ]]; then
  echo "RETRY_ATTEMPTS must be a decimal integer from 1 to 999999999" >&2
  exit 2
fi
if [[ ! "$pause" =~ ^([0-9]+([.][0-9]+)?|[.][0-9]+)$ ]]; then
  echo "RETRY_PAUSE must be nonnegative decimal seconds" >&2
  exit 2
fi
if (( $# == 0 )); then
  echo "a command is required" >&2
  exit 2
fi
status=1
declare -i status
for ((attempt = 1; attempt <= attempts; attempt++)); do
  # lsc-expect-error: this retry wrapper intentionally dispatches the caller-provided command.
  "$@" && exit 0
  status=$?
  if ((attempt < attempts)); then
    echo "attempt $attempt of $attempts failed; the registry index can be out of date" >&2
    sleep "$pause"
  fi
done
exit "$status"
