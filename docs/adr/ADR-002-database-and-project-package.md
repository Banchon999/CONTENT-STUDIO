# ADR-002: Database layout and project package

- **Status:** proposed — **Date:** 2026-11-30
- **Evidence:** `spikes/results/pack.md`, `crates/storage`, `crates/project`

## Decision
`app.db` per machine + `<name>.acsproj/` package per project (`project.json`, `project.db`, `assets/`, `knowledge/`,
`snapshots/`, `project.lock`). SQLite WAL while open; on close a TRUNCATE checkpoint + `journal_mode=DELETE` leaves one
file. An OS file lock on `project.lock` prevents double-open and is released automatically on crash.
Moving between machines = **Pack/Unpack** (single `.acspack` zip, SHA-256 per file, written as `.partial` then renamed).
Lineage uses a **sync id per pack** (list in `sync_points`), not revision numbers (they collide across machines).
Unpack outcomes: Imported / Replaced (with backup) / Diverged (nothing changed) / UpToDate (older or same pack).

## Consequences
2 GB pack 4.8 s / unpack 2.8 s on Linux (target ≤ 60 s). "Keep both copies" for Diverged is an M1 UI action.
