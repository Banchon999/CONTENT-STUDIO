# ADR-003: Timeline time model

- **Status:** proposed — **Date:** 2026-11-30 — **Evidence:** `crates/timeline` tests (1,000-case property tests)

## Decision
Integer ticks = **flicks** (705,600,000 per second). One frame at 24, 25, 30, 60, 24000/1001 and 30000/1001 fps and one
sample at 44.1/48 kHz are exact integers; one hour of 29.97 fps has zero drift. Edits are reversible `EditOp`s applied
as all-or-nothing groups against a `base_revision`; undo is itself a new revision.

## Consequences
Wire contract (`edit_operation.schema.json`) carries ticks as int64; `SplitClip` carries the new clip id so replay/undo is
deterministic. Floats are display-only.
