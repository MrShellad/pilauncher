FROM node:24-slim AS builder
RUN corepack enable
WORKDIR /workspace
COPY pnpm-workspace.yaml ./
COPY ore-ui-web ./ore-ui-web
COPY web ./web
RUN pnpm install
WORKDIR /workspace/web
RUN pnpm build

FROM node:24-slim
RUN corepack enable
WORKDIR /workspace
COPY --from=builder /workspace/pnpm-workspace.yaml ./
COPY --from=builder /workspace/node_modules ./node_modules
COPY --from=builder /workspace/ore-ui-web ./ore-ui-web
COPY --from=builder /workspace/web ./web
WORKDIR /workspace/web
EXPOSE 3000
CMD ["pnpm", "start"]
