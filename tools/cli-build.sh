#!/bin/sh
# The `gesto` command for Alpine into out/alpine/gesto (tools/build/cli.sh),
# in the toolchain's container, with no network (crates from
# `tools/web-build.sh fetch`).
set -eu
cd "$(dirname "$0")/.."
. tools/lib.sh
toolchain
offline -e CARGO_TARGET_DIR=/target/gesto-musl "$TOOLCHAIN" sh tools/build/cli.sh
