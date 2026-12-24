# ------------------------------------------------------------------------------
# Stage 1: Cargo Chef Base
# ------------------------------------------------------------------------------
FROM lukemathwalker/cargo-chef:latest-rust-1-alpine AS chef
WORKDIR /app

# Install build-time dependencies (protoc for tonic-build, pkgconfig, openssl, C build tools)
RUN apk add --no-cache \
    musl-dev \
    pkgconfig \
    openssl-dev \
    protoc \
    protobuf-dev \
    build-base

# ------------------------------------------------------------------------------
# Stage 2: Planner (Generate recipe.json for dependency caching)
# ------------------------------------------------------------------------------
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ------------------------------------------------------------------------------
# Stage 3: Builder (Cook dependencies and compile release binary)
# ------------------------------------------------------------------------------
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json

# Build dependency cache layer
RUN cargo chef cook --release --recipe-path recipe.json --bin soroscope-core

# Copy source tree and compile core server binary
COPY . .
RUN cargo build --release --bin soroscope-core && \
    strip /app/target/release/soroscope-core

# ------------------------------------------------------------------------------
# Stage 4: Minimal Runtime Image (< 50 MB)
# ------------------------------------------------------------------------------
FROM alpine:3.20 AS runtime

# Install minimal runtime dependencies (certificates for HTTPS/TLS, timezone data, libgcc)
RUN apk add --no-cache \
    ca-certificates \
    tzdata \
    libgcc

# Create unprivileged application user & group
RUN addgroup -S soroscope && adduser -S -G soroscope soroscope

WORKDIR /app

# Copy stripped binary from builder stage
COPY --from=builder --chown=soroscope:soroscope /app/target/release/soroscope-core /usr/local/bin/soroscope-core

# Set non-root execution
USER soroscope

# Expose default HTTP/gRPC service port
EXPOSE 8080

# Configure environment defaults
ENV RUST_LOG=info \
    PORT=8080

ENTRYPOINT ["soroscope-core"]

# syntax=docker/dockerfile:1.7

FROM rust:1.83-bookworm AS builder
WORKDIR /app

# Install build dependencies required by OpenSSL/native crates if present.
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Pre-build dependency layer for faster, more repeatable builds.
COPY Cargo.toml Cargo.lock ./
COPY core/Cargo.toml ./core/Cargo.toml
RUN mkdir -p core/src \
    && printf 'fn main() {}\n' > core/src/main.rs \
    && cargo build --release --locked -p soroscope-core \
    && rm -rf core/src

# Build actual application binary.
COPY core/src ./core/src
ENV SOURCE_DATE_EPOCH=0
RUN touch core/src/main.rs \
    && cargo build --release --locked -p soroscope-core \
    && strip --strip-unneeded /app/target/release/soroscope-core

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 soroscope \
    && useradd --uid 10001 --gid 10001 --shell /usr/sbin/nologin --create-home soroscope

WORKDIR /app

COPY --from=builder --chown=soroscope:soroscope /app/target/release/soroscope-core /usr/local/bin/soroscope-core
RUN chmod 0755 /usr/local/bin/soroscope-core

ENV RUST_LOG=info \
    SOROSCOPE_BIND_ADDR=0.0.0.0:8080 \
    STRICT_API_VERSIONING=true

EXPOSE 8080

USER 10001:10001

HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["/usr/local/bin/soroscope-core"]