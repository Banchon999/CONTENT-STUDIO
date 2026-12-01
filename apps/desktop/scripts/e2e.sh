#!/usr/bin/env bash
# Scripted UI check in a real window (Xvfb + WebKitGTK): create a project with a Thai name, import a
# generated clip through the real commands, preview it, then screenshot the window.
# Usage: scripts/e2e.sh [out.png]     (needs a release build: pnpm tauri build --no-bundle)
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=../../target/release/acs-desktop
[ -x "$BIN" ] || { echo "build first: pnpm tauri build --no-bundle" >&2; exit 1; }
SHOT=${1:-e2e.png}
WORK=$(mktemp -d)
trap 'kill "$APP" 2>/dev/null || true; kill "$XV" 2>/dev/null || true; rm -rf "$WORK"' EXIT
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "testsrc2=s=1280x720:r=30:d=4" -f lavfi -i "sine=f=440:d=4" \
  -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$WORK/คลิปทดสอบ.mp4"
DISPLAY_NUM=:$((90 + RANDOM % 9))
Xvfb "$DISPLAY_NUM" -screen 0 1280x800x24 >/dev/null 2>&1 &
XV=$!
sleep 1
DISPLAY=$DISPLAY_NUM ACS_DATA_DIR="$WORK/app" ACS_E2E_SCRIPT=1 ACS_E2E_CLIP="$WORK/คลิปทดสอบ.mp4" \
  ACS_E2E_REPORT="$WORK/report.json" "$BIN" >"$WORK/app.log" 2>&1 &
APP=$!
for _ in $(seq 120); do [ -s "$WORK/report.json" ] && break; sleep 0.5; done
[ -s "$WORK/report.json" ] || { echo "no report; app log:" >&2; cat "$WORK/app.log" >&2; exit 1; }
sleep 0.5
DISPLAY=$DISPLAY_NUM import -window root "$SHOT"
cat "$WORK/report.json"
grep -q '"ok":true' "$WORK/report.json"
ls "$WORK/app/data/app.db" "$WORK/app/Projects/"*.acsproj/assets/ >/dev/null
echo "screenshot: $SHOT"
