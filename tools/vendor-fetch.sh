#!/bin/sh
# Download the photo wizard's pieces from outside into out/vendor/mediapipe
# (network; nothing downloaded runs here):
#   - MediaPipe Tasks Vision (npm @mediapipe/tasks-vision, Apache-2.0): the
#     ES module and its wasm, which find a person in a photo;
#   - the pose landmarker model (BlazePose GHUM, Apache-2.0, its model card).
# Versions and hashes are pinned: a download that does not match stops here.
# The two-week rule: a version at least 14 days old (1.2.3 is of 11/11/2026).
set -eu
cd "$(dirname "$0")/.."
TASKS_VERSION=1.2.3
TASKS_SHA512=sxJyfhbN+EamexhaaCmUlw7v8vWWMum7VDsORe6d4c8Dk/xlI4qiIgoSw9cE9hpvYhVRRVLIA8y605FbqWkNeQ==
MODEL=pose_landmarker_heavy
MODEL_SHA256=64437af838a65d18e5ba7a0d39b465540069bc8aae8308de3e318aad31fcbc7b
MODEL_URL=https://storage.googleapis.com/mediapipe-models/pose_landmarker/$MODEL/float16/1/$MODEL.task

out=out/vendor/mediapipe
dl=$(mktemp -d)
trap 'rm -rf "$dl"' EXIT
curl -fsS -o "$dl/tasks-vision.tgz" "https://registry.npmjs.org/@mediapipe/tasks-vision/-/tasks-vision-$TASKS_VERSION.tgz"
got=$(openssl dgst -sha512 -binary "$dl/tasks-vision.tgz" | base64 -w0)
[ "$got" = "$TASKS_SHA512" ] || { echo "tasks-vision $TASKS_VERSION: sha512 $got, not the pinned one" >&2; exit 1; }
curl -fsS -o "$dl/$MODEL.task" "$MODEL_URL"
echo "$MODEL_SHA256  $dl/$MODEL.task" | sha256sum -c - >/dev/null || { echo "$MODEL: not the pinned model" >&2; exit 1; }

mkdir -p "$dl/x"
tar -xzf "$dl/tasks-vision.tgz" -C "$dl/x" --no-same-owner --no-same-permissions \
  package/vision_bundle.mjs package/wasm/vision_wasm_internal.js package/wasm/vision_wasm_internal.wasm package/package.json
rm -rf "$out"
mkdir -p "$out/wasm"
cp "$dl/x/package/vision_bundle.mjs" "$dl/x/package/package.json" "$out/"
cp "$dl/x/package/wasm/vision_wasm_internal.js" "$dl/x/package/wasm/vision_wasm_internal.wasm" "$out/wasm/"
cp "$dl/$MODEL.task" "$out/pose_landmarker.task"
chmod -R a-x+rX "$out"
printf 'tasks-vision %s (npm, sha512-%s)\n%s (%s, sha256 %s)\n' \
  "$TASKS_VERSION" "$TASKS_SHA512" "$MODEL" "$MODEL_URL" "$MODEL_SHA256" > "$out/SOURCE"
du -sh "$out"
