"""Error kinds every TTS adapter maps to, so callers decide uniformly whether to retry."""

from __future__ import annotations

QUOTA_WORDS = ("quota", "credit", "insufficient", "billing", "limit exceeded", "exceeded")


class TtsError(Exception):
    retryable = False


class TtsTransientError(TtsError):
    """Network hiccup or 5xx: safe to retry with backoff."""

    retryable = True


class TtsQuotaExhausted(TtsError):
    """Credit or quota used up: never retry; ask the user (Spec §4.15.1 Credit Exhaustion)."""


class TtsUnavailable(TtsError):
    """Service refuses us (blocked, unauthorised, protocol changed): switch provider or ask the user."""


class TtsInvalidInput(TtsError):
    """The request itself is wrong (empty text, bad voice, bad SSML)."""


def classify_http(status: int, body: str) -> TtsError:
    text = (body or "").lower()
    msg = f"HTTP {status}: {body}".strip()
    if status == 402 or (status == 429 and any(w in text for w in QUOTA_WORDS)):
        return TtsQuotaExhausted(msg)
    if status == 429 or status >= 500 or status == 408:
        return TtsTransientError(msg)
    if status in (401, 403):
        return TtsUnavailable(msg)
    return TtsInvalidInput(msg)
