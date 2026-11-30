# Spike result — Preview engine (Task 11)

Targets (proxies, both machines): dropped frames < 1 % for 1080p30 16:9 and 1080×1920 9:16 with 3 video + 2 audio tracks +
text overlay; scrub-to-frame P95 < 150 ms; A/V drift ≤ 40 ms.

## Option A — WebCodecs decode + WebGL2 compositing (paced by the WebAudio clock)

Cloud Linux, headless Chromium 158, **no GPU** (WebGL = SwiftShader software), VP9 proxies (open-source Chromium has no H.264):

| Run | Dropped | A/V drift max | Scrub P95 | rAF | Note |
|---|---|---|---|---|---|
| 9:16, decode only (render=0), 60 s, 100 seeks | **0 %** | **0 ms** | 142.9 ms | 60 fps | 3 tracks decode in real time |
| 16:9, decode only (render=0), 60 s, 100 seeks | **0 %** | **0 ms** | 136.5 ms | 60 fps | |
| 9:16, with WebGL2 (software), 20 s | 59.7 % | 11.6 s | 142.9 ms | 12 fps | SwiftShader compose 17.8 ms/frame starves decode of CPU |

Reading: WebCodecs decoding is not the bottleneck; the failing runs are bound by **software** WebGL. Real numbers need the
GPU on G and C. Scrub P95 is already under 150 ms even here.

Fixes made during the spike (they shape the real player): decode is pumped against the audio clock independently of
rendering; late frames still advance the picture (no freeze on the first frame).

### Windowed (non-headless) run — Chromium window on Xvfb, still no GPU

Requested by the user to avoid headless-only conclusions. Screenshots: `preview-headed/linux-headed-9x16.png`,
`preview-headed/desktop-shell-linux.png` (Tauri shell window showing "AI worker: พร้อมทำงาน").

| Run (30 s, 30 seeks, VP9) | Orientation | Dropped | A/V drift max | Scrub P95 | Compose | rAF |
|---|---|---|---|---|---|---|
| 9:16 windowed | ✅ | 63.3 % | **0 ms** | 144.3 ms | **0.73 ms** | ~18 fps |
| 16:9 windowed | ✅ | 59.7 % | **0 ms** | 116.6 ms | **0.68 ms** | ~19 fps |

- **Bug found only in windowed mode:** every layer was drawn **upside down** (double Y flip in the shader). Fixed; the page
  now runs a red-top/blue-bottom orientation self-check (`orientation_ok`) and throws on shader compile/link errors.
  (An intermediate fix broke shader compilation and produced a black canvas that *looked* like 0.2 % dropped — the
  screenshot caught it; the compile check now makes that impossible to miss.)
- Decoding never falls behind (drift 0) and compositing costs < 1 ms; the drops come from the window refreshing at
  ~18 fps on a GPU-less virtual display. Expect 60 fps on G and C.
- Thai text drawn by the browser (canvas) shows all stacked tone marks correctly — unlike libass (Task 8).

## Option B — native decode, frames sent to the WebView over Tauri IPC

Measured the deciding question: raw RGBA frames returned by a Tauri command (no JSON/base64) + WebGL upload.
Cloud Linux, WebKitGTK under Xvfb: **6.7 fps at 540×960 (14 MB/s), 1.5 fps at 1080×1920** — far below the 90 frames/s
three 30 fps tracks need. Unless WebView2 is an order of magnitude faster, B needs a native surface outside the WebView
(much more work) → **A is the lead candidate**.

## Run on Windows (G and C) — PENDING-USER

Option A in Microsoft Edge (same Chromium engine as WebView2, with H.264):
```
cd spikes/preview-a-webcodecs
npm install
pwsh ../preview-common/make_test_project.ps1 -Out public/media
npm run build
npm run preview
```
Open in Edge and copy the JSON shown under the video (one run each):
- `http://localhost:4173/?aspect=9x16&codec=h264&hw=prefer-hardware&seconds=60&seeks=100`
- `http://localhost:4173/?aspect=16x9&codec=h264&hw=prefer-hardware&seconds=60&seeks=100`

Option B (after `pnpm -C apps/desktop tauri build --no-bundle`), PowerShell:
```
$env:ACS_SPIKE="preview-b"; $env:ACS_STARTUP_LOG="$PWD\preview-b.jsonl"; .\target\release\acs-desktop.exe; Get-Content preview-b.jsonl
```

| Machine | A 9:16 dropped / drift / scrub | A 16:9 dropped / drift / scrub | HW decode | B fps 540×960 / 1080×1920 |
|---|---|---|---|---|
| G | PENDING-USER | PENDING-USER | | PENDING-USER |
| C | PENDING-USER | PENDING-USER | | PENDING-USER |

Option C (MLT / GStreamer): desk research only if A fails on the real machines.
