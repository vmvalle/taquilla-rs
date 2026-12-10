# syntax=docker/dockerfile:1
#
# One parameterized image for the six services (module 16).
#
#   docker build --build-arg SERVICE=booking -t taquilla-booking .
#
# Four stages. Only the last one ships; the toolchain, the sources and the
# build cache stay behind in the others.
#
#   planner  -> recipe.json: the dependency graph, without our code
#   builder  -> 1. compiles the dependencies from the recipe (cached layer)
#               2. compiles our six binaries (the only step most changes redo)
#   runtime  -> distroless image with one binary, no shell, not root

ARG RUST_IMAGE=lukemathwalker/cargo-chef:latest-rust-1.100.1-trixie

FROM ${RUST_IMAGE} AS chef
WORKDIR /app

# The recipe only changes when a Cargo.toml or Cargo.lock does, so the
# expensive dependency layer below survives every change to our code.
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# tonic-build needs protoc to generate the gRPC code (module 13).
RUN apt-get update \
    && apt-get install -y --no-install-recommends protobuf-compiler \
    && rm -rf /var/lib/apt/lists/*
ENV SERVICES="-p taquilla-catalog -p taquilla-booking -p taquilla-gateway \
              -p taquilla-payments -p taquilla-tickets -p taquilla-notifications"
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json ${SERVICES}
COPY . .
# `query!` reads the committed `.sqlx/` metadata instead of a live database.
ENV SQLX_OFFLINE=true
# All six at once: the SERVICE argument is declared only in the last stage,
# so this layer is the same for every service and Docker builds it once.
RUN cargo build --release --locked ${SERVICES}

# `cc` brings glibc and libgcc (what a Rust binary links dynamically) and
# CA certificates; `nonroot` runs as uid 65532.
FROM gcr.io/distroless/cc-debian13:nonroot AS runtime
ARG SERVICE
WORKDIR /app
# The catalog seeds an empty database from this file.
COPY --from=builder /app/data/seed.json data/seed.json
COPY --from=builder /app/target/release/taquilla-${SERVICE} /usr/local/bin/service
ENV LOG_FORMAT=json
ENTRYPOINT ["/usr/local/bin/service"]
