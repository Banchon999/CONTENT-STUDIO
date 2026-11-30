"""Synthesize script_th.txt with every available TTS provider for side-by-side listening.

usage (from python/ai-worker):  uv run python ../../spikes/tts-bakeoff/run_bakeoff.py
Edge TTS needs no key. Paid providers are added here once their adapters exist (M1) and their key is configured.
Writes spikes/tts-bakeoff/out/<provider>/<voice>.mp3 and <voice>.json (word timings + elapsed time).
"""

import asyncio
import json
import time
from pathlib import Path

from ai_worker.services.tts.base import TtsRequest
from ai_worker.services.tts.edge import EdgeTtsProvider
from ai_worker.services.tts.normalize_th import normalize

HERE = Path(__file__).resolve().parent
LEXICON = {"TikTok": "ติ๊กต็อก", "YouTube": "ยูทูบ"}
VOICES = {"edge": ["th-TH-PremwadeeNeural", "th-TH-NiwatNeural"]}


async def main() -> None:
    text = normalize((HERE / "script_th.txt").read_text(encoding="utf-8"), LEXICON)
    providers = {"edge": EdgeTtsProvider()}
    for name, provider in providers.items():
        for voice in VOICES[name]:
            out = HERE / "out" / name / f"{voice}.mp3"
            t = time.monotonic()
            try:
                r = await provider.synthesize(TtsRequest(text=text, voice=voice, out_path=out))
            except Exception as e:  # report and continue with the next voice
                print(f"{name}/{voice}: FAILED {type(e).__name__}: {e}")
                continue
            elapsed = round(time.monotonic() - t, 1)
            words = [w.__dict__ for w in (r.word_timings or [])]
            out.with_suffix(".json").write_text(
                json.dumps({"elapsed_s": elapsed, "word_timings": words}, ensure_ascii=False, indent=1), encoding="utf-8"
            )
            print(f"{name}/{voice}: {elapsed}s, {out.stat().st_size} bytes, {len(words)} word timings -> {out}")


if __name__ == "__main__":
    asyncio.run(main())
