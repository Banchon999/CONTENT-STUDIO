#!/usr/bin/env bash
# Preview spike B on Linux (Xvfb + WebKitGTK). Windows: see spikes/results/preview.md.
set -euo pipefail
cd "$(dirname "$0")/.."
LOG=$(mktemp)
ACS_SPIKE=preview-b ACS_STARTUP_LOG="$LOG" timeout 120 xvfb-run -a ../../target/release/acs-desktop >/dev/null 2>&1 || true
cat "$LOG"
