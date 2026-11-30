import json
import subprocess
import sys
from pathlib import Path

from align_eval import evaluate, load_labels

REF = [("รู้", 0.00, 0.20), ("ไหม", 0.20, 0.45), ("ว่า", 0.45, 0.65), ("ปู่", 0.75, 1.00)]


def hyp(words):
    return [{"text": t, "start": s, "end": e} for t, s, e in words]


def test_identical_is_perfect():
    r = evaluate(REF, hyp(REF))
    assert r == {"words": 4, "within_150ms": 1.0, "cer": 0.0}


def test_shift_of_200ms_misses_every_word():
    r = evaluate(REF, hyp([(t, s + 0.2, e + 0.2) for t, s, e in REF]))
    assert r["within_150ms"] == 0.0 and r["cer"] == 0.0


def test_different_thai_segmentation_is_aligned_by_characters():
    # whisper merges "รู้ไหม" into one word; times are proportional to characters
    merged = [("รู้ไหม", 0.00, 0.45), ("ว่าปู่", 0.45, 1.00)]
    r = evaluate(REF, hyp(merged))
    assert r["cer"] == 0.0
    assert r["within_150ms"] == 1.0


def test_missing_word_lowers_both_scores():
    r = evaluate(REF, hyp(REF[:3]))
    assert r["within_150ms"] == 0.75
    assert 0 < r["cer"] < 0.5


def test_audacity_labels_and_cli(tmp_path):
    labels = tmp_path / "ref.labels.txt"
    labels.write_text("".join(f"{s:.6f}\t{e:.6f}\t{t}\n" for t, s, e in REF), encoding="utf-8")
    assert load_labels(labels) == REF
    h = tmp_path / "hyp.json"
    h.write_text(json.dumps({"words": hyp(REF)}, ensure_ascii=False), encoding="utf-8")
    out = subprocess.run([sys.executable, str(Path(__file__).with_name("align_eval.py")), str(labels), str(h)],
                         capture_output=True, text=True, check=True)
    assert json.loads(out.stdout)["within_150ms"] == 1.0
