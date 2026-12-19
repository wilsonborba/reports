#!/usr/bin/env bash
set -euo pipefail

UI_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
API_BASE_URL="${API_BASE_URL:-https://api.asodya.com/apps/reports/v1}"
BUILD_NUMBER="${BUILD_NUMBER:-$(date +%Y%m%d%H%M%S)}"
BUILD_NAME="${BUILD_NAME:-1.0.0}"
DEPLOYED_AT="${BUILD_TIMESTAMP:-$(TZ=Asia/Bangkok date --iso-8601=seconds)}"

FLUTTER_BIN="${FLUTTER_BIN:-$(command -v flutter || true)}"
if [[ -z "$FLUTTER_BIN" && -x /opt/flutter/bin/flutter ]]; then
  FLUTTER_BIN=/opt/flutter/bin/flutter
fi
if [[ -z "$FLUTTER_BIN" ]]; then
  echo "Flutter was not found. Set FLUTTER_BIN or install Flutter at /opt/flutter." >&2
  exit 1
fi

cd "$UI_DIR"
"$FLUTTER_BIN" build web --release --base-href / --no-web-resources-cdn \
  --build-name="$BUILD_NAME" --build-number="$BUILD_NUMBER" \
  --dart-define=API_BASE_URL="$API_BASE_URL" \
  --dart-define=APP_VERSION="$BUILD_NAME" \
  --dart-define=BUILD_TIMESTAMP="$DEPLOYED_AT"

python3 - "$UI_DIR/build/web/version.json" "$DEPLOYED_AT" <<'PY'
import json
import pathlib
import sys

path = pathlib.Path(sys.argv[1])
deployed_at = sys.argv[2]
data = json.loads(path.read_text(encoding="utf-8"))
for key in ("app_name", "version", "build_number", "package_name"):
    if key in data:
        data[key] = str(data[key])
data["deployed_at"] = deployed_at
path.write_text(json.dumps(data, separators=(",", ":")) + "\n", encoding="utf-8")
PY

echo "Cloudflare Pages artifact: $UI_DIR/build/web"
