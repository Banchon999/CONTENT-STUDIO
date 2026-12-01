"""Microsoft Edge read-aloud voices via the community `edge-tts` library.

Not an official developer API: it may change or be blocked at any time and has no SLA (Spec §4.15.1),
so every failure is mapped to a TtsError kind and callers can fall back to another provider.
"""

from __future__ import annotations

import asyncio
from collections.abc import Awaitable, Callable
from pathlib import Path

import aiohttp
import edge_tts
from edge_tts import exceptions as edge_exc

from .base import TtsCapabilities, TtsRequest, TtsResult, WordTiming
from .cache_key import params_hash
from .errors import TtsError, TtsInvalidInput, TtsTransientError, TtsUnavailable, classify_http

TICKS_PER_MS = 10_000  # edge-tts offsets are in 100 ns units


def _classify(e: BaseException) -> TtsError:
    if isinstance(e, TtsError):
        return e
    if isinstance(e, (aiohttp.ClientConnectorCertificateError, aiohttp.ClientSSLError)):
        return TtsUnavailable(f"TLS failure (proxy/antivirus intercepting?): {e}")
    if isinstance(e, aiohttp.ClientResponseError):  # includes WSServerHandshakeError
        return classify_http(e.status, e.message or "")
    if isinstance(e, (aiohttp.ClientConnectionError, asyncio.TimeoutError, ConnectionError)):
        return TtsTransientError(str(e) or type(e).__name__)
    if isinstance(e, (edge_exc.NoAudioReceived, edge_exc.ConnectionClosedBeforeAudio, edge_exc.IncompleteAudio, edge_exc.WebSocketError)):
        return TtsTransientError(f"{type(e).__name__}: {e}")
    if isinstance(e, (edge_exc.UnexpectedResponse, edge_exc.UnknownResponse)):
        return TtsUnavailable(f"Edge TTS protocol changed? {type(e).__name__}: {e}")
    # edge-tts validates voice/rate/pitch/volume formats with ValueError. Checked last: TLS certificate
    # errors are ValueErrors too (ssl.SSLCertVerificationError) and are handled above.
    if isinstance(e, ValueError):
        return TtsInvalidInput(str(e))
    return TtsUnavailable(f"{type(e).__name__}: {e}")


class EdgeTtsProvider:
    name = "edge"

    def __init__(
        self,
        communicate: type = edge_tts.Communicate,
        sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
        max_attempts: int = 3,
        concurrency: int = 2,
        known_voices: set[str] | frozenset[str] | None = None,
    ):
        """`known_voices`: the voice list (from `edge_tts.list_voices`) when it is available. With it,
        "no audio" for a voice that is not in the list is reported as a bad voice instead of retried."""
        self._known_voices = frozenset(known_voices) if known_voices is not None else None
        self._communicate = communicate
        self._sleep = sleep
        self._max_attempts = max_attempts
        self._slots = asyncio.Semaphore(concurrency)

    def capabilities(self) -> TtsCapabilities:
        return TtsCapabilities(
            languages=["th-TH", "en-US"],
            ssml=False,
            word_timings="unknown",  # Thai WordBoundary quality is measured in M0 (Task 10)
            requires_internet=True,
            official_api=False,
            cost_per_million_chars_usd=0.0,
        )

    async def _once(self, req: TtsRequest, part: Path) -> list[WordTiming]:
        words: list[WordTiming] = []
        comm = self._communicate(
            req.text, req.voice, rate=req.rate, pitch=req.pitch, volume=req.volume, boundary="WordBoundary"
        )
        with part.open("wb") as f:
            async for chunk in comm.stream():
                if chunk["type"] == "audio":
                    f.write(chunk["data"])
                elif chunk["type"] == "WordBoundary":
                    start = chunk["offset"] // TICKS_PER_MS
                    words.append(WordTiming(chunk["text"], start, start + chunk["duration"] // TICKS_PER_MS))
        return words

    async def synthesize(self, req: TtsRequest) -> TtsResult:
        if not req.text.strip():
            raise TtsInvalidInput("empty text")
        req.out_path.parent.mkdir(parents=True, exist_ok=True)
        part = req.out_path.with_name(req.out_path.name + ".part")
        async with self._slots:
            for attempt in range(1, self._max_attempts + 1):
                try:
                    words = await self._once(req, part)
                    part.replace(req.out_path)
                    return TtsResult(
                        audio_path=req.out_path,
                        word_timings=words,
                        provider=self.name,
                        voice=req.voice,
                        params_hash=params_hash(req.text, self.name, req.voice, req.rate, req.pitch, req.volume),
                    )
                except Exception as e:  # noqa: BLE001 — every failure is classified below
                    part.unlink(missing_ok=True)
                    if (
                        isinstance(e, edge_exc.NoAudioReceived)
                        and self._known_voices is not None
                        and req.voice not in self._known_voices
                    ):
                        raise TtsInvalidInput(f"unknown voice {req.voice}") from e
                    err = _classify(e)
                    if not err.retryable or attempt == self._max_attempts:
                        raise err from e
                    await self._sleep(0.5 * 2 ** (attempt - 1))
        raise AssertionError("unreachable")
