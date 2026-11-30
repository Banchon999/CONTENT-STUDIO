# ADR-006: IPC transport

- **Status:** proposed — **Date:** 2026-11-30 — **Evidence:** `crates/ipc` tests, `spikes/results/ipc-startup.md`

## Decision
Local socket via `interprocess`: Windows named pipe with a protected DACL `D:P(A;;GA;;;OW)(A;;GA;;;SY)` (owner + SYSTEM);
Unix socket file `0600`. Framing: u32 LE length + JSON-RPC 2.0, max 16 MiB. First frame must be `hello` with token and
exact contract version within 5 s. Worker token is a fresh 32-byte random value passed on stdin (never argv/env;
verified on Linux via /proc). MCP clients authenticate with per-client tokens whose SHA-256 is stored in `app.db`.

## Open
Windows checks: pipe refuses a second local user; token absent from `Win32_Process.CommandLine`.
