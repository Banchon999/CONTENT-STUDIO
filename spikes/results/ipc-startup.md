# Spike result — Process model, IPC and startup (Task 4)

Targets (Spec §15): UI interactive ≤ 3 s (P95), Python worker ready ≤ 5 s (P95).

| Machine | UI ready P95 | Worker ready P95 | Token on cmdline | Pipe ACL (other user denied) | Pass |
|---|---|---|---|---|---|
| Cloud Linux + Xvfb (release, 5 runs) | 837 ms | 180 ms | no (checked /proc cmdline + environ) | n/a (socket file 0600) | ✅ |
| GitHub windows-latest (no GPU, first launch of a fresh exe) | 7,184 ms | 7,259 ms | — | — | ⚠️ cold start; warm runs being measured |
| G | PENDING-USER | PENDING-USER | PENDING-USER | PENDING-USER | |
| C | PENDING-USER | PENDING-USER | PENDING-USER | PENDING-USER | |

How to run on Windows: `pwsh spikes/ipc-startup/measure.ps1 -Machine G` (see script header for build steps).
Pipe ACL check (manual): sign in as a second Windows user and run
`python -c "open(r'\\.\pipe\<name from ACS_IPC_ADDRESS>', 'r+b')"` → must fail with PermissionError.

Automated tests: `cargo test -p ipc -p queue -p core-app` (handshake, lease/heartbeat/expiry, supervisor restart with a real Python worker killed mid-job) and `uv run pytest` in `python/ai-worker`.

Note from final review: the pipe DACL grants the **owner**. If Studio is started elevated ("Run as administrator") the
owner becomes BUILTIN\Administrators and unelevated AI clients are refused (the bridge would say "not running").
Check on Windows: start Studio normally (not elevated). If this bites, switch the SDDL to the explicit user SID (ADR-006).
