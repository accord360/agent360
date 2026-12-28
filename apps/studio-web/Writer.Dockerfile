# Development-only image. Use the same Bookworm Git toolchain as the SDK builder.
FROM node:24-slim AS node
FROM rust:1.98.1-bookworm
COPY --from=node /usr/local/bin/node /usr/local/bin/node
RUN git --version && node --version && install -d -m 0700 -o 65532 -g 65532 /ipc /state
WORKDIR /writer
COPY packages/storage/migrations/source_reviews.sql ./
COPY apps/studio-web/src/api/project-bindings.server.ts /src/api/
COPY apps/studio-web/src/api/creation.ts /src/api/
COPY apps/studio-web/writer/*.ts ./
USER 65532:65532
CMD ["node", "server.ts"]
