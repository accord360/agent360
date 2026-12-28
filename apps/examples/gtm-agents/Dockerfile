# Match the Rust toolchain verified by this edition-2024 workspace.
FROM rust:1.98.1-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY packages/ ./packages/
COPY apps/ ./apps/
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target AGENT360_BUILD_DIGEST="$(find apps/examples/gtm-agents/src apps/examples/gtm-agents/studio.bindings.json apps/examples/gtm-agents/build.rs packages -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1)" cargo build --release --locked -p agent360-gtm-agents --bin gtm-agents && cp target/release/gtm-agents /gtm-agents

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /gtm-agents /usr/local/bin/gtm-agents
RUN install -d -m 0700 -o 65532 -g 65532 /studio-ipc /studio-state /studio-keys
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/gtm-agents"]
