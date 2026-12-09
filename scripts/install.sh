#!/usr/bin/env bash
# Build and (re)start the Reports engine as a system systemd service.
#
# It installs the service only. It never creates databases and never runs
# migrations: run scripts/migrate.sh --yes before the first start and after
# every new migration file. The engine refuses to start on an outdated schema.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SERVICE_USER="${REPORTS_SERVICE_USER:-${SUDO_USER:-$(stat -c '%U' "$ROOT_DIR")}}"
SERVICE_GROUP="$(id -gn "$SERVICE_USER")"
UNIT_NAME="reports-engine.service"
UNIT_PATH="/etc/systemd/system/$UNIT_NAME"

if [[ "$(id -u)" -ne 0 ]]; then
  echo "Run this installer with sudo (it installs $UNIT_PATH)." >&2
  exit 1
fi
if [[ ! -f "$ROOT_DIR/.env" ]]; then
  echo "Create $ROOT_DIR/.env first (see .env.example). The installer copies no credentials." >&2
  exit 1
fi
command -v cargo >/dev/null || { echo "cargo is required." >&2; exit 1; }
command -v systemctl >/dev/null || { echo "systemctl is required." >&2; exit 1; }

echo "Building the Reports engine..."
sudo -u "$SERVICE_USER" cargo build --manifest-path "$ROOT_DIR/engine/Cargo.toml" --release

sed \
  -e "s#@ROOT_DIR@#$ROOT_DIR#g" \
  -e "s#@SERVICE_USER@#$SERVICE_USER#g" \
  -e "s#@SERVICE_GROUP@#$SERVICE_GROUP#g" \
  "$ROOT_DIR/scripts/reports-engine.service" > "$UNIT_PATH"
chmod 0644 "$UNIT_PATH"
systemctl daemon-reload
systemctl enable "$UNIT_NAME"
systemctl restart "$UNIT_NAME"
sleep 2
systemctl --no-pager --full status "$UNIT_NAME" || {
  echo "The engine did not start. Check: journalctl -u $UNIT_NAME -n 50" >&2
  echo "An outdated schema needs: scripts/migrate.sh --yes" >&2
  exit 1
}
echo "Reports engine runs on 127.0.0.1:8109. No migration was run."
