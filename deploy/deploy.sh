#!/usr/bin/env bash
# Deploy tinyasr-server to a remote host as a user systemd service (no sudo).
# Usage: DEPLOY_HOST=homeserver DEPLOY_DIR=/mnt/data/tinyasr ./deploy.sh
# Build must be done locally first: cargo build --release
set -euo pipefail

DEPLOY_HOST="${DEPLOY_HOST:-homeserver}"
DEPLOY_DIR="${DEPLOY_DIR:-/mnt/data/tinyasr}"
DEPLOY_PORT="${DEPLOY_PORT:-8093}"

BIN="$(dirname "$0")/../target/release/tinyasr-server"
UNIT="$(dirname "$0")/tinyasr-server.service"

echo "== build check =="
test -x "$BIN" || { echo "binary not found: $BIN (run cargo build --release)"; exit 1; }

echo "== stop old service =="
ssh "$DEPLOY_HOST" 'systemctl --user stop tinyasr-server 2>/dev/null || true; pkill -x tinyasr-server 2>/dev/null || true'

echo "== upload binary =="
ssh "$DEPLOY_HOST" "mkdir -p '$DEPLOY_DIR' ~/.config/systemd/user"
scp "$BIN" "$DEPLOY_HOST:$DEPLOY_DIR/tinyasr-server"

echo "== upload unit =="
scp "$UNIT" "$DEPLOY_HOST:~/.config/systemd/user/tinyasr-server.service"
ssh "$DEPLOY_HOST" 'systemctl --user daemon-reload && systemctl --user enable --now tinyasr-server'

echo "== wait ready =="
for i in $(seq 1 30); do
  if ssh "$DEPLOY_HOST" "curl -sf http://127.0.0.1:$DEPLOY_PORT/ready" 2>/dev/null; then
    echo
    echo "deployed OK"
    exit 0
  fi
  sleep 1
done
echo "server did not become ready in 30s"
exit 1
