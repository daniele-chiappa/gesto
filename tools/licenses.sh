#!/bin/sh
# The Rust crates in gesto's binaries and their license texts, and the about
# page, into out/licenses (tools/build/licenses.sh), in the toolchain's
# container, with no network.
set -eu
cd "$(dirname "$0")/.."
. tools/lib.sh
toolchain
offline "$TOOLCHAIN" sh tools/build/licenses.sh
