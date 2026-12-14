# Sourced by the tools: the build image (docker/Dockerfile's stage
# toolchain) and how its containers run: the caller's uid, the repository at
# /src, the crates and the build caches in two Docker volumes.
# tools/local.env, when present (never in git), sets this machine's own
# volumes or limits.
[ ! -f tools/local.env ] || . tools/local.env
TOOLCHAIN=gesto-toolchain:rust1.99.1-1
CARGO_VOLUME=${GESTO_CARGO_VOLUME:-gesto-cargo}
TARGET_VOLUME=${GESTO_TARGET_VOLUME:-gesto-target}
# The image, built when missing; the volumes, made the caller's.
toolchain() {
  docker image inspect "$TOOLCHAIN" >/dev/null 2>&1 ||
    docker build -q -f docker/Dockerfile --target toolchain -t "$TOOLCHAIN" .
  docker run --rm --network none --user 0 -v "$CARGO_VOLUME":/cargo -v "$TARGET_VOLUME":/target "$TOOLCHAIN" \
    chown "$(id -u):$(id -g)" /cargo /target
}
run() {
  docker run --rm --cpus="${GESTO_CPUS:-8}" --memory="${GESTO_MEMORY:-16g}" --user "$(id -u):$(id -g)" \
    -e HOME=/tmp -e CARGO_HOME=/cargo -e CARGO_INCREMENTAL=0 \
    -v "$CARGO_VOLUME":/cargo -v "$TARGET_VOLUME":/target -v "$PWD":/src -w /src "$@"
}
offline() {
  run --network none -e CARGO_NET_OFFLINE=true "$@"
}
