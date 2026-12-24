#!/bin/sh
exec cargo-zigbuild zig cc -- -target "$(uname -m)-linux-gnu.2.17" "$@"
