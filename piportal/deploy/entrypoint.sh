#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="/app/data"
UPLOAD_DIR="${PIPORTAL_UPLOAD_DIR:-/app/data/uploads}"
WEB_PORT="${PORT:-3000}"

mkdir -p "${DATA_DIR}" "${UPLOAD_DIR}"

# When launched as root (typical for 1Panel host bind mounts), fix /app/data ownership
# and drop privileges to the unprivileged `piportal` user for both processes.
run_as_app() {
  if [ "$(id -u)" = "0" ]; then
    exec gosu piportal "$@"
  else
    exec "$@"
  fi
}

if [ "$(id -u)" = "0" ]; then
  chown -R piportal:piportal "${DATA_DIR}"
fi

SERVER_PID=""
WEB_PID=""

shutdown() {
  echo "[piportal] received shutdown signal, stopping web and server gracefully..."
  if [ -n "${WEB_PID}" ] && kill -0 "${WEB_PID}" 2>/dev/null; then
    kill -TERM "${WEB_PID}" 2>/dev/null || true
  fi
  if [ -n "${SERVER_PID}" ] && kill -0 "${SERVER_PID}" 2>/dev/null; then
    kill -TERM "${SERVER_PID}" 2>/dev/null || true
  fi
  wait "${WEB_PID}" 2>/dev/null || true
  wait "${SERVER_PID}" 2>/dev/null || true
  exit 0
}

trap shutdown TERM INT

echo "[piportal] starting Rust backend (piportal-server)..."
(run_as_app /usr/local/bin/piportal-server) &
SERVER_PID=$!

# Wait for Rust backend health check before starting Next.js SSR
ready=0
for _ in $(seq 1 60); do
  if ! kill -0 "${SERVER_PID}" 2>/dev/null; then
    echo "[piportal] ERROR: piportal-server exited unexpectedly during startup." >&2
    wait "${SERVER_PID}" || true
    exit 1
  fi
  if curl -fsS http://127.0.0.1:4100/health >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 0.5
done

if [ "${ready}" -ne 1 ]; then
  echo "[piportal] ERROR: piportal-server did not become healthy within 30s." >&2
  kill -TERM "${SERVER_PID}" 2>/dev/null || true
  exit 1
fi

echo "[piportal] Rust backend healthy; starting Next.js standalone on 0.0.0.0:${WEB_PORT}..."
(
  cd /app/web
  export HOSTNAME="0.0.0.0"
  export PORT="${WEB_PORT}"
  export NODE_ENV="production"
  run_as_app node /app/web/server.js
) &
WEB_PID=$!

# Exit immediately if either process dies so Docker/1Panel restarts the container cleanly
set +e
wait -n "${SERVER_PID}" "${WEB_PID}"
EXIT_CODE=$?
set -e

echo "[piportal] a managed process exited (code=${EXIT_CODE}), shutting down peer process..." >&2
kill -TERM "${WEB_PID}" "${SERVER_PID}" 2>/dev/null || true
wait "${WEB_PID}" 2>/dev/null || true
wait "${SERVER_PID}" 2>/dev/null || true
exit "${EXIT_CODE}"
