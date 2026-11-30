# ADR-019: Python runtime and optional local ML

- **Status:** proposed (needs Windows STT numbers) — **Date:** 2026-11-30 — **Evidence:** `spikes/results/stt-bench.md`

## Decision
Python worker managed with `uv` + lockfile (personal use, no freezing). Core has no ML libraries. Local STT is an optional
pack: faster-whisper (GPU on G) and/or whisper.cpp; machine C uses CPU/iGPU or Cloud STT depending on measurements.
Audio is decoded with the FFmpeg CLI (PyAV ≥ 15 breaks faster-whisper's decoder).
Word-timing accuracy is scored with character-level alignment because Whisper emits Thai sub-word fragments.
