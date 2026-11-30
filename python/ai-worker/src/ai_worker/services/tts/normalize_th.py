"""Prepare Thai text for TTS: read numbers the Thai way and apply a pronunciation lexicon."""

from __future__ import annotations

import re

DIGITS = ["ศูนย์", "หนึ่ง", "สอง", "สาม", "สี่", "ห้า", "หก", "เจ็ด", "แปด", "เก้า"]
PLACES = ["", "สิบ", "ร้อย", "พัน", "หมื่น", "แสน"]


def _below_million(n: int) -> str:
    out = []
    s = str(n)
    length = len(s)
    for i, ch in enumerate(s):
        d = int(ch)
        place = length - i - 1
        if d == 0:
            continue
        if place == 1 and d == 1:
            out.append("สิบ")
        elif place == 1 and d == 2:
            out.append("ยี่สิบ")
        elif place == 0 and d == 1 and length > 1:
            out.append("เอ็ด")
        else:
            out.append(DIGITS[d] + PLACES[place])
    return "".join(out)


def number_to_thai(n: int) -> str:
    if n == 0:
        return DIGITS[0]
    if n < 0:
        return "ลบ" + number_to_thai(-n)
    millions, rest = divmod(n, 1_000_000)
    head = number_to_thai(millions) + "ล้าน" if millions else ""
    if not rest:
        return head
    tail = _below_million(rest)
    if millions and rest == 1:
        tail = "เอ็ด"
    return head + tail


NUMBER = re.compile(r"(?<![\w.])(\d{1,3}(?:,\d{3})+|\d+)(?:\.(\d+))?(%?)")


def _read_number(m: re.Match[str]) -> str:
    whole = number_to_thai(int(m.group(1).replace(",", "")))
    if m.group(2):
        whole += "จุด" + "".join(DIGITS[int(d)] for d in m.group(2))
    if m.group(3):
        whole += "เปอร์เซ็นต์"
    return whole


def normalize(text: str, lexicon: dict[str, str]) -> str:
    for word, spoken in sorted(lexicon.items(), key=lambda kv: -len(kv[0])):
        text = re.sub(rf"(?<![A-Za-z0-9]){re.escape(word)}(?![A-Za-z0-9])", spoken, text)
    return NUMBER.sub(_read_number, text)
