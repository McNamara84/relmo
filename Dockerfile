# ====== Stage 1: npm packages for style sheet, font and wasm-opt ======
FROM node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS node
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --ignore-scripts --no-audit --no-fund

# ====== Stage 2: server and user interface ======
FROM rust:1.101.0-slim-trixie@sha256:80ef3a39857119e38e07dec5b547e64e0834a0454a94786fd3b4addf82d18f97 AS build
COPY --from=node /usr/local/bin/node /usr/local/bin/node
WORKDIR /src
COPY rust-toolchain.toml Cargo.lock ./
# The tool has to have the same version as the library.
RUN cargo install --locked wasm-bindgen-cli --version \
    "$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p}' Cargo.lock)"
COPY --from=node /src/node_modules node_modules
COPY . .
RUN node scripts/build-web.mjs
RUN cargo build --release --locked --package relmo-server
# Volumes take over the owner of these directories.
RUN mkdir -p /storage/cache

# ====== Stage 3: only what runs ======
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
LABEL org.opencontainers.image.source="https://github.com/McNamara84/relmo"
WORKDIR /relmo
COPY --from=build /src/target/release/relmo-server ./
COPY --from=build /src/dist dist
COPY LICENSE NOTICE.md ./
COPY lang lang
COPY data data
COPY --from=build --chown=nonroot:nonroot /storage storage
VOLUME /relmo/storage
ENV RELMO_LISTEN=0.0.0.0:8080
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=5s --start-period=30s CMD ["/relmo/relmo-server", "healthcheck"]
ENTRYPOINT ["/relmo/relmo-server"]
