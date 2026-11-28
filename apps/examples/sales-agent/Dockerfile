# Match the Rust toolchain verified by this edition-2024 workspace.
FROM rust:1.98.1-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY packages/ ./packages/
COPY apps/ ./apps/
RUN cargo build --release --locked -p agent360-sales-agent --bin sales-agent

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /build/target/release/sales-agent /usr/local/bin/sales-agent
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/sales-agent"]
