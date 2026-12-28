FROM oven/bun:1.3.14 AS builder
WORKDIR /build/apps/studio-web
COPY apps/studio-web/package.json apps/studio-web/bun.lock apps/studio-web/.npmrc ./
RUN --mount=type=secret,id=studio-npmrc,target=/root/.npmrc,required=true bun install --frozen-lockfile
COPY brand/agent360/ /build/brand/agent360/
COPY apps/studio-web/ ./
RUN bun run build

FROM rust:1.98.1-bookworm AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY packages/ ./packages/
COPY apps/ ./apps/
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target \
    cargo build --release --locked -p agent360-cli --bin agent360 && cp target/release/agent360 /agent360

FROM debian:bookworm-slim
WORKDIR /studio
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git curl && \
    rm -rf /var/lib/apt/lists/* && \
    install -d -m 0700 -o 65532 -g 65532 /studio-ipc /source-ipc /studio/source-approvals /repo /state /ipc
COPY --from=rust /agent360 /usr/local/bin/agent360
COPY --from=builder /build/apps/studio-web/dist/client ./public
ENV STUDIO_ASSETS=/studio/public AGENT360_SOURCE_APPROVAL_DIR=/studio/source-approvals
USER 65532:65532
ENTRYPOINT ["agent360"]
CMD ["studio", "serve"]
