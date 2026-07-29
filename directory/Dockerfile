FROM rust:1-alpine AS builder

RUN apk add --no-cache musl-dev

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release

FROM alpine:3.20

ENV HOME=/data
ENV DIRECTORY_LISTEN_ADDRESS=0.0.0.0
ENV DIRECTORY_LISTEN_PORT=7400

COPY --from=builder /build/target/release/macksie-directory /usr/local/bin/macksie-directory

EXPOSE 7400

HEALTHCHECK --interval=15s --timeout=4s --retries=5 \
  CMD wget -qO- http://127.0.0.1:7400/api/v1/health >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/macksie-directory"]
