FROM oven/bun:1.3.14 AS builder
WORKDIR /build/apps/studio-web
COPY apps/studio-web/package.json apps/studio-web/bun.lock apps/studio-web/.npmrc ./
RUN --mount=type=secret,id=studio-npmrc,target=/root/.npmrc,required=true bun install --frozen-lockfile
COPY brand/agent360/ /build/brand/agent360/
COPY apps/studio-web/ ./
RUN bun run build

FROM node:24-slim
WORKDIR /studio
COPY --from=builder /build/apps/studio-web/.output/server ./server
COPY --from=builder /build/apps/studio-web/.output/public ./public
COPY apps/studio-web/compose.mjs apps/studio-web/approve-source.mjs ./
COPY --chmod=0555 apps/studio-web/source-proxy.mjs /usr/local/bin/source-proxy
RUN install -d -m 0700 -o 65532 -g 65532 /studio-ipc /studio/source-approvals
USER 65532:65532
CMD ["node", "compose.mjs"]
