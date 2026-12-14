#!/bin/sh
# Lay out the served web package in dist/web, as the plugin serves it:
#   app/ (the viewer, its about page), loader.js, pkg/{full,webgpu}, assets/,
#   examples/, licenses/crates/
# Run `tools/web-build.sh` first for pkg/, `tools/licenses.sh` for licenses/.
set -eu
cd "$(dirname "$0")/.."
test -f web/pkg/full/gesto_web_bg.wasm || { echo "no web/pkg: run tools/web-build.sh" >&2; exit 1; }
test -f out/licenses/about.html || { echo "no out/licenses: run tools/licenses.sh" >&2; exit 1; }
test -f out/vendor/mediapipe/pose_landmarker.task || { echo "no out/vendor/mediapipe: run tools/vendor-fetch.sh" >&2; exit 1; }
# Empty dist/web rather than remove it: a container serving it (gesto-viewer)
# mounts the directory itself and would keep the removed one.
mkdir -p dist/web
find dist/web -mindepth 1 -delete
mkdir -p dist/web/app dist/web/assets/anny dist/web/assets/muscles dist/web/examples dist/web/licenses
cp web/viewer/index.html web/viewer/viewer.js web/viewer/editor.js web/viewer/body.js web/viewer/photo.js web/viewer/viewer.css web/viewer/about.css dist/web/app/
cp out/licenses/about.html dist/web/app/
cp -r out/licenses/crates dist/web/licenses/crates
cp -r out/licenses/vendor dist/web/licenses/vendor
cp web/loader.js dist/web/
cp -r web/pkg dist/web/pkg
cp assets/anny/anny-male.glb assets/anny/anny-female.glb assets/anny/anny-male-shapes.bin assets/anny/anny-female-shapes.bin assets/anny/LICENSE.md dist/web/assets/anny/
cp assets/muscles/muscles.png assets/muscles/muscles.json assets/muscles/ATTRIBUTION.md dist/web/assets/muscles/
cp examples/*.md dist/web/examples/
# The photo wizard's MediaPipe (tools/vendor-fetch.sh), its code compressed
# as the viewer's is; the model is already packed.
mkdir -p dist/web/vendor
cp -r out/vendor/mediapipe dist/web/vendor/mediapipe
rm -f dist/web/vendor/mediapipe/SOURCE
for f in dist/web/vendor/mediapipe/vision_bundle.mjs dist/web/vendor/mediapipe/wasm/vision_wasm_internal.js dist/web/vendor/mediapipe/wasm/vision_wasm_internal.wasm; do
  gzip -9 -k -f "$f"
done
du -sh dist/web
