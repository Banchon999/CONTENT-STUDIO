from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Literal, Protocol


@dataclass(frozen=True)
class TtsRequest:
    text: str
    voice: str
    out_path: Path
    rate: str = "+0%"
    pitch: str = "+0Hz"
    volume: str = "+0%"


@dataclass(frozen=True)
class WordTiming:
    text: str
    start_ms: int
    end_ms: int


@dataclass(frozen=True)
class TtsResult:
    audio_path: Path
    word_timings: list[WordTiming] | None
    provider: str
    voice: str
    params_hash: str


@dataclass(frozen=True)
class TtsCapabilities:
    languages: list[str] = field(default_factory=list)
    ssml: bool = False
    rate_pitch_volume: bool = True
    word_timings: Literal["yes", "no", "unreliable", "unknown"] = "unknown"
    max_chars_per_request: int = 5000
    requires_internet: bool = True
    official_api: bool = True
    cost_per_million_chars_usd: float | None = None


class TtsProvider(Protocol):
    name: str

    def capabilities(self) -> TtsCapabilities: ...

    async def synthesize(self, req: TtsRequest) -> TtsResult: ...
