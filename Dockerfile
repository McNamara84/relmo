# ====== Stage 1: npm packages for style sheet, font and wasm-opt ======
FROM node:24.22.2-trixie-slim@sha256:0820eaa85e07d0490446dd01d14707e17e6108a36988cf374899cd057eb3812d AS node
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --ignore-scripts --no-audit --no-fund

# ====== Stage 2: server and user interface ======
FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS build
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
