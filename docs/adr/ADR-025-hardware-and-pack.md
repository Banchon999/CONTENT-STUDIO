# ADR-025: Hardware profiles and moving projects between machines

- **Status:** proposed — **Date:** 2026-11-30 — **Evidence:** `spikes/results/render-bench.md`, `spikes/results/pack.md`

## Decision
Hardware encoders are trusted only after a real 1-second test encode (Linux FFmpeg lists `h264_nvenc`/`h264_qsv` without
hardware). Selection NVENC > QSV > AMF > libx264, per machine; presets describe targets, not encoders. Filter paths are
escaped for both FFmpeg parsing levels (proven with `:`, `'` and Thai in a real render). Projects move as Pack files
(ADR-002); caches, secrets and `app.db` stay per machine. Linux baseline: 60 s 9:16 render 24.6 s with libx264.
