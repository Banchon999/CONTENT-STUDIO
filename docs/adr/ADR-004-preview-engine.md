# ADR-004: Preview engine

- **Status:** proposed (needs Windows numbers) — **Date:** 2026-11-30 — **Evidence:** `spikes/results/preview.md`

## Decision (lead candidate)
**Option A — WebCodecs decode + WebGL2 compositing in the WebView, paced by the WebAudio clock**, using short-GOP H.264
proxies (no B-frames). Decode runs on its own pump against the audio clock; late frames still advance the picture.

## Evidence so far
Decode-only, 3 tracks, 60 s: 0 % dropped, 0 ms drift, scrub P95 ≤ 143 ms (cloud, no GPU). With software WebGL the run is
render-bound (no GPU in the sandbox). Option B (frames over Tauri IPC) reached only 6.7 fps at 540×960 on WebKitGTK.

## Open
Accept after G and C (Edge/WebView2, hardware WebGL + H.264) meet: < 1 % dropped, scrub P95 < 150 ms, drift ≤ 40 ms.
Effects then need two implementations (WebGL preview, FFmpeg render) kept visually equal — plan golden-image tests in M2.
