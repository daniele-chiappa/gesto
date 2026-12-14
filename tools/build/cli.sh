#!/bin/sh
# The `gesto` command for Alpine into out/alpine/gesto: musl, linked
# dynamically, because it loads the Vulkan or GL driver at run time.
# Runs where the toolchain is: in tools/cli-build.sh's container, or in the
# source build of docker/Dockerfile.
set -eu
cd "$(dirname "$0")/../.."
RUSTFLAGS='-C target-feature=-crt-static' cargo build --locked --release -p gesto-cli
mkdir -p out/alpine
cp "${CARGO_TARGET_DIR:-target}/release/gesto" out/alpine/gesto
ls -l out/alpine/gesto
