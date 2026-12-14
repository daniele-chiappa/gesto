#!/bin/sh
# The browser viewer's two wasm packages into web/pkg/{full,webgpu}
# (tools/build/wasm.sh), and the checks, in the toolchain's container:
#   tools/web-build.sh          build with --network none (run `fetch` first after a Cargo.lock change)
#   tools/web-build.sh fetch    download the crates of Cargo.lock (network, nothing runs)
#   tools/web-build.sh check    rustfmt, clippy and the tests (tools/build/check.sh), no network
set -eu
cd "$(dirname "$0")/.."
. tools/lib.sh
toolchain
case "${1:-build}" in
  fetch) run "$TOOLCHAIN" cargo fetch --locked ;;
  check) offline -e CARGO_TARGET_DIR=/target/gesto "$TOOLCHAIN" sh tools/build/check.sh ;;
  build) offline "$TOOLCHAIN" sh tools/build/wasm.sh /target ;;
  *) echo "usage: $0 [build|fetch|check]" >&2; exit 2 ;;
esac
