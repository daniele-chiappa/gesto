#!/bin/sh
# The Rust crates in gesto's binaries and their license texts, for the web
# package's about page (tools/web-stage.sh) and the image's /licenses:
#   out/licenses/crates.json            name, version, license, where
#   out/licenses/crates/<name>-<ver>/   the texts the crate's package holds
#   out/licenses/about.html             the about page
# Offline: the crates are already in CARGO_HOME. Runs where the toolchain
# is (cargo and python3): in tools/licenses.sh's container, or in the
# source build of docker/Dockerfile.
set -eu
cd "$(dirname "$0")/../.."
OUT=out/licenses
mkdir -p "$OUT"
find "$OUT" -mindepth 1 -delete
for t in wasm32-unknown-unknown x86_64-unknown-linux-musl; do
  cargo metadata --offline --locked --format-version 1 --filter-platform "$t" >"$OUT/meta-$t.json"
done
python3 -I tools/licenses.py list "$OUT"
# Each crate's license, copying and notice files, as they are.
while IFS='	' read -r key dir; do
  mkdir -p "$OUT/crates/$key"
  find "$dir" -maxdepth 1 -type f \( -iname "licen[cs]e*" -o -iname "copying*" -o -iname "notice*" -o -iname "unlicense*" -o -iname "copyright*" \) \
    -exec cp {} "$OUT/crates/$key/" \;
done <"$OUT/dirs.txt"
python3 -I tools/licenses.py page "$OUT" "$OUT/about.html"
rm -f "$OUT"/meta-*.json "$OUT/dirs.txt"
