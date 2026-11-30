"""Score word timings against hand labels.

usage: python align_eval.py <ref.labels.txt> <hyp.json>
  ref: Audacity label export (start<TAB>end<TAB>word, seconds), one word per line
  hyp: {"words": [{"text", "start", "end"}]} (seconds) from run_faster_whisper.py / whispercpp_to_hyp.py
prints {"words": N, "within_150ms": fraction of reference words whose start is within ±150 ms, "cer": char error rate}

Thai word boundaries differ between labellers and recognisers, so hypothesis words are aligned to reference
words by characters (whitespace ignored); a start inside a merged hypothesis word is interpolated by character offset.
"""

from __future__ import annotations

import difflib
import json
import sys
from pathlib import Path

TOLERANCE_S = 0.150

Word = tuple[str, float, float]


def load_labels(path: Path) -> list[Word]:
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        start, end, text = line.split("\t", 2)
        out.append((text.strip(), float(start), float(end)))
    return out


def _chars(words: list[Word]) -> tuple[str, list[float]]:
    """Concatenated characters (no whitespace) and the interpolated start time of each character."""
    text, times = [], []
    for w, s, e in words:
        w = "".join(w.split())
        for i, ch in enumerate(w):
            text.append(ch)
            times.append(s + (e - s) * i / max(len(w), 1))
    return "".join(text), times


def _levenshtein(a: str, b: str) -> int:
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (ca != cb)))
        prev = cur
    return prev[-1]


def evaluate(ref: list[Word], hyp_words: list[dict]) -> dict:
    hyp: list[Word] = [(h["text"], float(h["start"]), float(h["end"])) for h in hyp_words]
    ref_text, _ = _chars(ref)
    hyp_text, hyp_times = _chars(hyp)
    # map each reference character index to a hypothesis character index
    to_hyp: dict[int, int] = {}
    for block in difflib.SequenceMatcher(a=ref_text, b=hyp_text, autojunk=False).get_matching_blocks():
        for k in range(block.size):
            to_hyp[block.a + k] = block.b + k
    hits, pos = 0, 0
    for w, start, _ in ref:
        n = len("".join(w.split()))
        j = to_hyp.get(pos)
        if j is not None and abs(hyp_times[j] - start) <= TOLERANCE_S:
            hits += 1
        pos += n
    cer = _levenshtein(ref_text, hyp_text) / max(len(ref_text), 1)
    return {"words": len(ref), "within_150ms": round(hits / max(len(ref), 1), 4), "cer": round(cer, 4)}


if __name__ == "__main__":
    ref = load_labels(Path(sys.argv[1]))
    hyp = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))["words"]
    print(json.dumps(evaluate(ref, hyp), ensure_ascii=False))
