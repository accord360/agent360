FROM node:24-slim AS node
FROM rust:1.98.1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY packages/ ./packages/
COPY apps/ ./apps/
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/build/target \
    cargo build --release --locked -p agent360-sdk --bin agent360 && cp target/release/agent360 /agent360

# Match the local writer's Git and Node toolchain. No network or writable checkout.
FROM rust:1.98.1-bookworm
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=build /agent360 /usr/local/bin/agent360
RUN git --version && node --version && install -d -m 0700 -o 65532 -g 65532 /repo /source-ipc /state
COPY apps/studio-web/local-connector.mjs /local-connector.mjs
USER 65532:65532
CMD ["node", "/local-connector.mjs"]
