#!/usr/bin/env bash
# Launch the desktop shell headless; it must reach "UI ready" and "worker ready" and exit by itself.
# Usage: scripts/smoke.sh [runs]   (prints one JSON line per run)
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=../../target/release/acs-desktop
[ -x "$BIN" ] || { echo "build first: pnpm tauri build --no-bundle" >&2; exit 1; }
RUNS=${1:-3}
LOG=$(mktemp)
for _ in $(seq "$RUNS"); do
  ACS_EXIT_AFTER_READY=1 ACS_STARTUP_LOG="$LOG" timeout 60 xvfb-run -a "$BIN" >/dev/null 2>&1
done
cat "$LOG"
lines=$(wc -l < "$LOG")
[ "$lines" -eq "$RUNS" ] || { echo "expected $RUNS results, got $lines" >&2; exit 1; }
grep -q '"worker_status":"ready"' "$LOG"
