# gesto: the `gesto` command and the viewer's web package, on Alpine with
# Mesa's software Vulkan (lavapipe), so that rendering needs no GPU. The
# gosidian plugin builds on it.
#
#   docker build -f docker/Dockerfile --build-arg BUILD=source .
#       everything built here from the repository's sources (the CI does this)
#   tools/image-build.sh
#       BUILD=prebuilt, the default: out/alpine/gesto and dist/web made by the
#       tools in their containers, with their caches
#   docker build -f docker/Dockerfile --target toolchain -t gesto-toolchain:<n> .
#       the build image the tools run in (tools/lib.sh)
#   docker build -f docker/Dockerfile --target check .
#       rustfmt, clippy and the tests (tools/build/check.sh)
ARG BUILD=prebuilt

# The toolchain: Rust for Alpine (the command links musl), the wasm target,
# wasm-bindgen and wasm-opt at the versions the crates need, python3 for the
# licenses page. Every version at least two weeks old when it was pinned.
FROM rust:1.100.0-alpine3.24@sha256:8d0e82abfdf9a38071e07cabc5afba4ddbe077631a80e4e742a760c38beadc33 AS toolchain
ARG WASM_BINDGEN=0.2.129
ARG BINARYEN=version_133
ARG BINARYEN_SHA256=2dc9c7813f5375db93d96ead4b78222fcc3e2677bbb832297af4797782a37489
RUN apk add --no-cache brotli curl openssl python3 \
 && rustup target add wasm32-unknown-unknown \
 && rustup component add rustfmt clippy
RUN cargo install --locked wasm-bindgen-cli@${WASM_BINDGEN} \
 && rm -rf /usr/local/cargo/registry /usr/local/cargo/git
RUN cd /tmp \
 && curl -fsSLO "https://github.com/WebAssembly/binaryen/releases/download/${BINARYEN}/binaryen-${BINARYEN}-x86_64-linux.tar.gz" \
 && echo "${BINARYEN_SHA256}  binaryen-${BINARYEN}-x86_64-linux.tar.gz" | sha256sum -c - \
 && tar -xzf "binaryen-${BINARYEN}-x86_64-linux.tar.gz" -C /opt \
 && ln -s "/opt/binaryen-${BINARYEN}/bin/wasm-opt" /usr/local/bin/wasm-opt \
 && rm -f /tmp/binaryen-* \
 && wasm-bindgen --version && wasm-opt --version

# The sources and the crates of Cargo.lock. Only this step downloads crates;
# the builds after it have no network.
FROM toolchain AS sources
WORKDIR /src
COPY Cargo.toml Cargo.lock rustfmt.toml LICENSE ./
COPY crates crates
COPY assets assets
COPY examples examples
COPY library library
COPY web web
COPY tools tools
RUN cargo fetch --locked
ENV CARGO_NET_OFFLINE=true
# How many jobs cargo runs: every CPU by default.
ARG CARGO_BUILD_JOBS=default

FROM sources AS check
RUN --network=none sh tools/build/check.sh

FROM sources AS build
RUN --network=none sh tools/build/cli.sh
RUN --network=none sh tools/build/wasm.sh /build
# MediaPipe and its pose model, pinned by version and hash (network).
RUN sh tools/vendor-fetch.sh
RUN --network=none sh tools/build/licenses.sh && sh tools/web-stage.sh

FROM scratch AS source
COPY --from=build /src/out/alpine/gesto /gesto
COPY --from=build /src/dist/web /web

FROM scratch AS prebuilt
COPY out/alpine/gesto /gesto
COPY dist/web /web

FROM ${BUILD} AS parts

FROM alpine:3.24@sha256:f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf
# The base's packages at their latest fixes: an image lags the repository.
RUN apk upgrade --no-cache \
 && apk add --no-cache libgcc vulkan-loader mesa-vulkan-swrast brotli \
 && mkdir -p /licenses \
 && apk list --installed 2>/dev/null | sort > /licenses/PROGRAMS
COPY --from=parts /gesto /usr/local/bin/gesto
COPY --from=parts /web /usr/share/gesto/web
# Precompressed copies of what the browser fetches big: the plugin serves
# the one the browser accepts.
RUN find /usr/share/gesto/web \( -name '*.glb' -o -name '*.bin' \) -exec sh -c 'gzip -9 -k "$1" && brotli -q 11 -k "$1"' _ {} \; \
 && find /usr/share/gesto/web/vendor \( -name '*.wasm' -o -name '*.js' -o -name '*.mjs' \) -exec brotli -q 11 -k {} \; \
 && apk del --no-cache brotli
COPY LICENSE NOTICE.md /licenses/gesto/
COPY assets/anny/LICENSE.md /licenses/gesto/anny-LICENSE.md
COPY assets/muscles/ATTRIBUTION.md /licenses/gesto/muscles-ATTRIBUTION.md
# The Rust crates the command and the wasm are built from, with their texts,
# and MediaPipe's license: the web package serves them to its about page
# (app/about).
RUN ln -s /usr/share/gesto/web/licenses/crates /licenses/gesto/crates \
 && ln -s /usr/share/gesto/web/licenses/vendor /licenses/gesto/vendor
# lavapipe compiles its shaders with LLVM: a cache under /tmp keeps them
# between calls of the same container.
ENV WGPU_BACKEND=vulkan HOME=/tmp XDG_CACHE_HOME=/tmp/cache
ARG VERSION=dev
ARG REVISION=
LABEL org.opencontainers.image.title="gesto" \
      org.opencontainers.image.description="Gesto's exercises without a GPU: catalogue, validation, rendering, and the viewer's web package" \
      org.opencontainers.image.source="https://github.com/daniele-chiappa/gesto" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}"
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/gesto"]
