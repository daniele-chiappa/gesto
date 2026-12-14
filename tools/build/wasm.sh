#!/bin/sh
# Both wasm packages into web/pkg/{full,webgpu}: cargo, wasm-bindgen,
# wasm-opt. webgpu/ is for browsers with WebGPU (small), full/ has WebGL2
# too; web/loader.js picks one. $1: where the two cargo targets go.
# Runs where the toolchain is: in tools/web-build.sh's container, or in the
# source build of docker/Dockerfile.
set -eu
cd "$(dirname "$0")/../.."
base=${1:-target}
pack() {
  name=$1; target=$2; shift 2
  CARGO_TARGET_DIR=$target cargo build --locked --release --target wasm32-unknown-unknown -p gesto-web "$@"
  rm -rf "web/pkg/$name"
  wasm-bindgen --target web --no-typescript --out-dir "web/pkg/$name" \
    "$target/wasm32-unknown-unknown/release/gesto_web.wasm"
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue \
    "web/pkg/$name/gesto_web_bg.wasm" -o "web/pkg/$name/gesto_web_bg.wasm"
  (cd "web/pkg/$name" && gzip -9 -k -f gesto_web_bg.wasm && brotli -f -q 11 gesto_web_bg.wasm && ls -l gesto_web_bg.wasm*)
}
pack full "$base/gesto"
pack webgpu "$base/gesto-webgpu" --no-default-features --features webgpu
