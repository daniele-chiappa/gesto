#!/bin/sh
# Build the image gesto:<version> (docker/Dockerfile, BUILD=prebuilt): the
# CLI for Alpine, both wasm packages, the crates' licenses, the staged web
# package, then docker build. Run tools/vendor-fetch.sh once first.
#   tools/image-build.sh            all steps
#   SKIP_CARGO=1 tools/image-build.sh   only stage and docker build
set -eu
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [ -z "${SKIP_CARGO:-}" ]; then
  tools/cli-build.sh
  tools/web-build.sh
fi
tools/licenses.sh
tools/web-stage.sh
REVISION=$(git rev-parse HEAD 2>/dev/null || true)
docker build -q -f docker/Dockerfile --build-arg VERSION="$VERSION" --build-arg REVISION="$REVISION" -t "gesto:$VERSION" -t gesto:dev .
docker run --rm --network none "gesto:$VERSION" catalog | head -c 120; echo
docker images "gesto:$VERSION" --format '{{.Repository}}:{{.Tag}} {{.Size}}'
