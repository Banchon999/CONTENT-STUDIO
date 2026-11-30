"""Built-in job handlers. Real services (TTS, LLM, ...) register more."""

from __future__ import annotations

import time
from typing import Any


def echo(payload: dict[str, Any]) -> dict[str, Any]:
    return {"text": payload.get("text", "")}


def sleep(payload: dict[str, Any]) -> dict[str, Any]:
    time.sleep(float(payload.get("seconds", 1)))
    return {"slept": payload.get("seconds", 1)}


BUILTIN_HANDLERS = {"echo": echo, "sleep": sleep}
