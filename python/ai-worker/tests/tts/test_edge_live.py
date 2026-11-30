"""Hits the real Edge TTS service. Run: uv run pytest -m live tests/tts/test_edge_live.py -s"""

import time
from pathlib import Path

import pytest

from ai_worker.services.tts.base import TtsRequest
from ai_worker.services.tts.edge import EdgeTtsProvider
from ai_worker.services.tts.normalize_th import normalize

SCRIPT = next(p / "spikes" / "tts-bakeoff" / "script_th.txt" for p in Path(__file__).resolve().parents
              if (p / "spikes" / "tts-bakeoff" / "script_th.txt").exists())  # repo or test-kit layout


@pytest.mark.live
async def test_sixty_second_thai_script_under_20s(tmp_path):
    text = normalize(SCRIPT.read_text(encoding="utf-8"), {"TikTok": "ติ๊กต็อก", "YouTube": "ยูทูบ"})
    t = time.monotonic()
    r = await EdgeTtsProvider().synthesize(TtsRequest(text=text, voice="th-TH-PremwadeeNeural", out_path=tmp_path / "s.mp3"))
    elapsed = time.monotonic() - t
    print(f"\nRESULT edge elapsed={elapsed:.1f}s bytes={r.audio_path.stat().st_size} word_timings={len(r.word_timings or [])}")
    assert r.audio_path.stat().st_size > 50_000
    assert elapsed <= 20
