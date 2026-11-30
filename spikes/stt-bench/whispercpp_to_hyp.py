"""Convert whisper.cpp `-ojf` (full JSON) output into align_eval's hyp format.

usage: python whispercpp_to_hyp.py whisper_full.json OUT.json
Uses token-level offsets (ms); special tokens like [_BEG_] / [_TT_n] are dropped.
Format verified against the documented whisper.cpp JSON layout; re-check with the actual build on Windows.
"""

import json
import sys
from pathlib import Path


def convert(doc: dict) -> list[dict]:
    words = []
    for seg in doc.get("transcription", []):
        for tok in seg.get("tokens", []):
            text = tok.get("text", "").strip()
            if not text or text.startswith("[_"):
                continue
            o = tok["offsets"]
            words.append({"text": text, "start": o["from"] / 1000, "end": o["to"] / 1000})
    return words


if __name__ == "__main__":
    doc = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    Path(sys.argv[2]).write_text(json.dumps({"engine": "whisper.cpp", "words": convert(doc)}, ensure_ascii=False, indent=1), encoding="utf-8")
