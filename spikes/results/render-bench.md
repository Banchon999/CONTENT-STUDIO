# Spike result — FFmpeg capability, encoder selection, render benchmark (Task 6)

Benchmark: 60 s, 1080×1920, 30 fps — 3 picture layers (overlay), 2 audio tracks (amix + loudnorm −14 LUFS),
Thai ASS subtitles via libass, H.264 8 Mb/s. Paths contain Thai and spaces.

Run on each machine:
`cargo run --release -p render --bin render-bench -- --machine G` (or `C`)
Prereq on Windows: FFmpeg **full** build (GPL, with libass/libx264, e.g. gyan.dev "full") on PATH or `ACS_FFMPEG`.

| Machine | Encoder selected (verified by real encode) | Render time | Target | Pass |
|---|---|---|---|---|
| Cloud Linux, 4 vCPU, no GPU | libx264 (h264_nvenc/qsv listed but **not** usable → correctly rejected) | 24.6 s | — (no HW target) | info |
| G (NVIDIA) | expected h264_nvenc | PENDING-USER | ≤ 45 s | |
| C (Intel) | expected h264_qsv | PENDING-USER | ≤ 90 s | |

Also please save the real lists for the tests' fixtures:
`ffmpeg -hide_banner -encoders > crates/render/tests/fixtures/encoders_g.txt` (and `_c` on machine C).

Automated (Linux): `cargo test -p render` 9/9 — encoder/filter parsing, missing-feature report, hardware verified by real encode,
NVENC>QSV>AMF>software selection, Thai Windows path stays one argument, filter path escaping proven against real FFmpeg
(dir name with `:`, `'` and Thai).
