#!/bin/sh
# rustfmt, clippy (the native crates, then the wasm one for its target) and
# the tests, in release as the photo fit needs. Offline: the crates are
# already in CARGO_HOME. Runs where the toolchain is: in tools/web-build.sh's
# container (`check`), or in docker/Dockerfile's stage check.
set -eu
cd "$(dirname "$0")/../.."
cargo fmt --all --check
cargo clippy -q --locked --workspace --exclude gesto-web --all-targets -- -D warnings
cargo clippy -q --locked -p gesto-web --target wasm32-unknown-unknown -- -D warnings
cargo test -q --locked --release --workspace --exclude gesto-web
