# Spike result — Thai word timing (STT / alignment) (Task 10)

Targets: G — ≥ 90 % of words within ±150 ms and 60 s of audio in ≤ 15 s; C — ≥ 85 % and ≤ 90 s, otherwise C uses Cloud STT.
Also answers: can we use Edge TTS's own WordBoundary timings directly (no STT needed for TTS voice-overs)?

## Steps (Windows, both machines) — PENDING-USER

1. Reference audio in `spikes/stt-bench/refs/`: `edge_60s.wav` (from Task 9 bake-off output, convert the mp3) and
   `own_voice_60s.wav` (your own recording of the same script).
2. Label each word start/end in Audacity (Label track → Export Labels) → `edge_60s.labels.txt`, `own_voice_60s.labels.txt`.
3. Run candidates and score each with `python spikes/stt-bench/align_eval.py <labels> <hyp.json>`:
   - faster-whisper (from `python/ai-worker`):
     `uv run --with faster-whisper python ../../spikes/stt-bench/run_faster_whisper.py ../../spikes/stt-bench/refs/edge_60s.wav hyp-fw.json --device cuda --compute float16` (G)
     or `--device cpu --compute int8 --model small` (C). Add `--prompt "<script text>"` to test prompted alignment.
   - whisper.cpp: `pwsh spikes/stt-bench/run_whispercpp.ps1 -Cli … -Model … -Audio … -Out hyp-wcpp.json`
   - Edge WordBoundary: convert `spikes/tts-bakeoff/out/edge/<voice>.json` word_timings (ms) to hyp format.

| Machine | Engine / model | within ±150 ms | CER | 60 s audio time | Pass |
|---|---|---|---|---|---|
| G | faster-whisper large-v3-turbo (CUDA) | | | | PENDING-USER |
| G | whisper.cpp large-v3-turbo (CUDA) | | | | PENDING-USER |
| C | faster-whisper small/medium (CPU int8) | | | | PENDING-USER |
| C | whisper.cpp small (CPU / iGPU backend) | | | | PENDING-USER |
| — | Edge TTS WordBoundary (no STT) | | | n/a | PENDING-USER |

## Verified here (cloud Linux)

- `align_eval.py` — 5 tests: perfect match, 200 ms shift, **different Thai segmentation aligned by characters**, missing word,
  Audacity label parsing + CLI. `whispercpp_to_hyp.py` — 1 test (failure shown before the fix).
- `run_faster_whisper.py` pipeline smoke test (tiny model, CPU, espeak-ng Thai audio): runs end to end and writes word
  timings. Observation: for Thai, Whisper's "words" are character fragments (no spaces in Thai) — the character-level
  alignment in `align_eval.py` is required, word-by-word comparison would fail.
- Audio is decoded with the FFmpeg CLI (PyAV ≥ 15 breaks faster-whisper's decoder; avoids the dependency clash).

Deferred: CTC forced alignment (wav2vec2 Thai, needs PyTorch ~2 GB) — only if both Whisper engines miss the targets.
