# syntax=docker/dockerfile:1.7
# ============================================================================
# PiPortal All-in-One Single-Container Image (Optimized for 1Panel + OpenResty)
#
# Bundles:
#   - Rust Axum + SQLx SQLite WAL backend (`piportal-server`, port 4100)
#   - Next.js 15 Standalone frontend (`node server.js`, port 3000)
#   - Graceful SIGTERM dual-process entrypoint with privilege drop (`gosu`)
# ============================================================================

# ----------------------------------------------------------------------------
# Stage 1: Build Rust Backend (`piportal-server`) with Dependency Layer Caching
# ----------------------------------------------------------------------------
FROM rust:1-slim-bookworm AS rust-builder

WORKDIR /build

# Cache Cargo dependencies first using a minimal stub
COPY server/Cargo.toml server/Cargo.lock* ./
RUN mkdir -p src && \
    echo "fn main() {}" > src/main.rs && \
    echo "" > src/lib.rs && \
    cargo build --release && \
    rm -rf src

# Build real source code
COPY server/src ./src
RUN touch src/main.rs src/lib.rs && \
    cargo build --release && \
    strip /build/target/release/piportal-server

# ----------------------------------------------------------------------------
# Stage 2: Build Next.js 15 Standalone Frontend (`@piportal/ore-ui-web` + `web`)
# ----------------------------------------------------------------------------
FROM node:24-slim AS web-builder

RUN corepack enable && corepack prepare pnpm@10 --activate
WORKDIR /workspace

COPY pnpm-workspace.yaml pnpm-lock.yaml ./
COPY ore-ui-web/package.json ./ore-ui-web/package.json
COPY web/package.json ./web/package.json
RUN pnpm install --frozen-lockfile

COPY ore-ui-web ./ore-ui-web
COPY web ./web

ENV NEXT_TELEMETRY_DISABLED=1
ENV PIPORTAL_INTERNAL_API_URL=http://127.0.0.1:4100
WORKDIR /workspace/web
RUN pnpm build

# ----------------------------------------------------------------------------
# Stage 3: Minimal All-in-One Runtime Image (~200 MB)
# ----------------------------------------------------------------------------
FROM node:24-slim AS runtime

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl gosu && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system --gid 1001 piportal && \
    useradd --system --uid 1001 --gid piportal --home-dir /app --shell /usr/sbin/nologin piportal && \
    mkdir -p /app/data/uploads && \
    chown -R piportal:piportal /app

WORKDIR /app

# Rust backend binary
COPY --from=rust-builder /build/target/release/piportal-server /usr/local/bin/piportal-server

# Next.js standalone server + static assets + public assets (fonts/hero-logo/previews for /api/og)
COPY --from=web-builder --chown=piportal:piportal /workspace/web/.next/standalone ./
COPY --from=web-builder --chown=piportal:piportal /workspace/web/.next/static ./web/.next/static
COPY --from=web-builder --chown=piportal:piportal /workspace/web/public ./web/public

# Dual-process graceful entrypoint (normalize CRLF -> LF for Windows build hosts)
COPY deploy/entrypoint.sh /usr/local/bin/piportal-entrypoint.sh
RUN sed -i 's/\r$//' /usr/local/bin/piportal-entrypoint.sh && \
    chmod +x /usr/local/bin/piportal-entrypoint.sh

ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    HOSTNAME=0.0.0.0 \
    PORT=3000 \
    PIPORTAL_BIND=0.0.0.0:4100 \
    PIPORTAL_DATABASE_URL="sqlite:///app/data/piportal.db?mode=rwc" \
    PIPORTAL_UPLOAD_DIR="/app/data/uploads" \
    PIPORTAL_INTERNAL_API_URL="http://127.0.0.1:4100" \
    PIPORTAL_SESSION_TTL_HOURS=72 \
    PIPORTAL_MAX_UPLOAD_MB=512 \
    PIPORTAL_COOKIE_SECURE=false

VOLUME ["/app/data"]
EXPOSE 3000 4100

HEALTHCHECK --interval=30s --timeout=5s --start-period=25s --retries=3 \
  CMD curl -fsS http://127.0.0.1:4100/health >/dev/null && curl -fsS http://127.0.0.1:3000/ >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/piportal-entrypoint.sh"]
