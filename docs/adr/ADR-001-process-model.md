# ADR-001: Process model and Rust/Python boundary

- **Status:** proposed — **Date:** 2026-11-30
- **Evidence:** `spikes/results/ipc-startup.md`, `crates/core-app`, `python/ai-worker`

## Context
Spec §2.4 requires a single writer for persistent data. v2.0 let Python own queue/memory/handoff state, which conflicted.

## Decision
Rust Core (Tauri process) is the only writer of `app.db` / `project.db`. The Python AI worker is a supervised sidecar that
leases jobs over IPC, never opens the databases (enforced by a test that `sqlite3` is never imported), and is restarted
with 1-2-4-8-16-30 s backoff. Worker ids change per spawn so a dead worker's lease can't be completed by its successor.

## Alternatives
Python owning parts of the DB (rejected: two writers, no transaction boundary); all AI code in Rust (rejected for now:
slower iteration with AI SDKs; revisit if Python stays thin).

## Consequences
Every Python side effect is an RPC to Rust. Measured (Linux): worker ready 150–180 ms, UI ready ~0.8 s; a killed worker's
job finished exactly once after restart. Windows numbers pending.

## Implementation Notes
M1: start the worker lazily on the first AI job (M0 starts eagerly to measure). Move the M0 scratch jobs db into `app.db`.
