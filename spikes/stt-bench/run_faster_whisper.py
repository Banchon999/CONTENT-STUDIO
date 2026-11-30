"""Transcribe with faster-whisper and write word timings for align_eval.py.

usage (from python/ai-worker):
  uv run --with faster-whisper python ../../spikes/stt-bench/run_faster_whisper.py AUDIO OUT.json \
      [--model large-v3-turbo] [--device cuda|cpu] [--compute float16|int8]
Machine G: --device cuda --compute float16   Machine C: --device cpu --compute int8 --model small|medium|large-v3-turbo
"""

import argparse
import json
import subprocess
import time
from pathlib import Path

import numpy as np
from faster_whisper import WhisperModel


def load_audio(path: str) -> np.ndarray:
    """Decode with the ffmpeg CLI to 16 kHz mono float32 (avoids PyAV version issues)."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", "16000", "-f", "f32le", "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, dtype=np.float32)

ap = argparse.ArgumentParser()
ap.add_argument("audio")
ap.add_argument("out")
ap.add_argument("--model", default="large-v3-turbo")
ap.add_argument("--device", default="auto")
ap.add_argument("--compute", default="default")
ap.add_argument("--prompt", default=None, help="known script text, improves alignment")
a = ap.parse_args()

t0 = time.monotonic()
model = WhisperModel(a.model, device=a.device, compute_type=a.compute)
load_s = time.monotonic() - t0
t1 = time.monotonic()
segments, info = model.transcribe(load_audio(a.audio), language="th", word_timestamps=True, initial_prompt=a.prompt)
words = [{"text": w.word.strip(), "start": w.start, "end": w.end} for s in segments for w in (s.words or [])]
run_s = time.monotonic() - t1
Path(a.out).write_text(json.dumps({
    "engine": "faster-whisper", "model": a.model, "device": a.device, "compute": a.compute,
    "audio_seconds": round(info.duration, 2), "load_seconds": round(load_s, 2), "transcribe_seconds": round(run_s, 2),
    "words": words,
}, ensure_ascii=False, indent=1), encoding="utf-8")
print(json.dumps({"model": a.model, "device": a.device, "audio_s": round(info.duration, 1), "transcribe_s": round(run_s, 1), "words": len(words)}))
