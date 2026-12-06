# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS builder

WORKDIR /app

# Build dependencies first so source changes do not invalidate the whole layer.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --locked

COPY src ./src
RUN touch src/main.rs && cargo build --release --locked

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /app/target/release/rust-entra-api /usr/local/bin/rust-entra-api

ENV PORT=8080
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/rust-entra-api"]
