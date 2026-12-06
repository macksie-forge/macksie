FROM rust:1-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /build
COPY core/Cargo.toml core/Cargo.lock ./
COPY core/src ./src
COPY core/web ./web
RUN cargo build --release

FROM alpine:3.20

RUN apk add --no-cache ca-certificates

ENV HOME=/data
COPY --from=builder /build/target/release/macksie-core /usr/local/bin/macksie-core
COPY nodes/entrypoint.sh /usr/local/bin/macksie-node-entrypoint

EXPOSE 7331

HEALTHCHECK --interval=15s --timeout=4s --retries=5 \
  CMD wget -qO- http://127.0.0.1:7331/api/v1/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/macksie-node-entrypoint"]
