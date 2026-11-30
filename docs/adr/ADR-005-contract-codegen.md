# ADR-005: Contracts — single source of truth and code generation

- **Status:** proposed — **Date:** 2026-11-30 — **Evidence:** `scripts/codegen.mjs`, CI job `contracts-drift`

## Decision
JSON Schema files in `packages/contracts/schemas/` are the only source. `scripts/codegen.mjs` bundles them (`$defs` by
title, plus an `x-schema-ids` map from `contracts://…` ids) and generates Rust (cargo-typify), Python (pydantic v2) and
TypeScript (json-schema-to-typescript). CI regenerates and fails on any diff; `lint-schemas` rejects objects without
`additionalProperties: false`. TypeScript validates at runtime with Ajv against the same bundle; Rust gateway validates
results with the `jsonschema` crate.

## Consequences
Proven: a schema-only change makes the drift check fail. Generated code is committed (reviewable diffs).
