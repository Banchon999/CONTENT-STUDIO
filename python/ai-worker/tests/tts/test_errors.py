from pathlib import Path
from unittest.mock import MagicMock

import aiohttp
import pytest

from ai_worker.services.tts.base import TtsRequest
from ai_worker.services.tts.edge import EdgeTtsProvider
from ai_worker.services.tts.errors import (
    TtsInvalidInput,
    TtsQuotaExhausted,
    TtsTransientError,
    TtsUnavailable,
    classify_http,
)


def test_http_status_classification():
    assert isinstance(classify_http(503, ""), TtsTransientError)
    assert isinstance(classify_http(429, "slow down"), TtsTransientError)
    assert isinstance(classify_http(429, "quota exceeded for this month"), TtsQuotaExhausted)
    assert isinstance(classify_http(402, ""), TtsQuotaExhausted)
    assert isinstance(classify_http(403, ""), TtsUnavailable)
    assert isinstance(classify_http(401, ""), TtsUnavailable)
    assert isinstance(classify_http(400, "bad ssml"), TtsInvalidInput)
    assert TtsTransientError("x").retryable and not TtsQuotaExhausted("x").retryable


class FakeCommunicate:
    """Stands in for edge_tts.Communicate."""

    script: list = []
    created: list = []

    def __init__(self, text, voice, **kw):
        FakeCommunicate.created.append((text, voice, kw))

    async def stream(self):
        for item in FakeCommunicate.script.pop(0):
            if isinstance(item, Exception):
                raise item
            yield item


def provider(script, tmp_path, retries=3):
    FakeCommunicate.script = list(script)
    FakeCommunicate.created = []
    sleeps = []

    async def no_sleep(s):
        sleeps.append(s)

    p = EdgeTtsProvider(communicate=FakeCommunicate, sleep=no_sleep, max_attempts=retries)
    return p, sleeps


def req(tmp_path: Path) -> TtsRequest:
    return TtsRequest(text="สวัสดีครับ", voice="th-TH-NiwatNeural", out_path=tmp_path / "a.mp3")


def handshake(status):
    return aiohttp.WSServerHandshakeError(MagicMock(), (), status=status, message="x")


async def test_success_writes_audio_and_word_timings(tmp_path):
    ok = [{"type": "audio", "data": b"ID3"}, {"type": "WordBoundary", "offset": 5_000_000, "duration": 3_000_000, "text": "สวัสดี"},
          {"type": "audio", "data": b"more"}]
    p, _ = provider([ok], tmp_path)
    r = await p.synthesize(req(tmp_path))
    assert (tmp_path / "a.mp3").read_bytes() == b"ID3more"
    assert [(w.text, w.start_ms, w.end_ms) for w in r.word_timings] == [("สวัสดี", 500, 800)]
    assert r.provider == "edge" and r.voice == "th-TH-NiwatNeural" and len(r.params_hash) == 64
    assert FakeCommunicate.created[0][2]["boundary"] == "WordBoundary"


async def test_connection_reset_is_retried_with_backoff(tmp_path):
    ok = [{"type": "audio", "data": b"ok"}]
    p, sleeps = provider([[aiohttp.ClientConnectionError("reset")], [aiohttp.ClientConnectionError("reset")], ok], tmp_path)
    r = await p.synthesize(req(tmp_path))
    assert r.audio_path.read_bytes() == b"ok"
    assert sleeps == [0.5, 1.0]


async def test_blocked_service_is_unavailable_and_not_retried(tmp_path):
    p, sleeps = provider([[handshake(403)]], tmp_path)
    with pytest.raises(TtsUnavailable):
        await p.synthesize(req(tmp_path))
    assert sleeps == []


async def test_quota_is_not_retried(tmp_path):
    p, sleeps = provider([[handshake(402)]], tmp_path)
    with pytest.raises(TtsQuotaExhausted):
        await p.synthesize(req(tmp_path))
    assert sleeps == []


async def test_transient_errors_give_up_after_max_attempts(tmp_path):
    p, _ = provider([[aiohttp.ClientConnectionError("x")]] * 3, tmp_path)
    with pytest.raises(TtsTransientError):
        await p.synthesize(req(tmp_path))
    assert not (tmp_path / "a.mp3").exists(), "no partial audio file left behind"


async def test_empty_text_is_invalid_input(tmp_path):
    p, _ = provider([], tmp_path)
    with pytest.raises(TtsInvalidInput):
        await p.synthesize(TtsRequest(text="   ", voice="th-TH-NiwatNeural", out_path=tmp_path / "x.mp3"))


async def test_tls_certificate_failure_is_unavailable_not_retried(tmp_path):
    import ssl

    cert_err = aiohttp.ClientConnectorCertificateError(MagicMock(), ssl.SSLCertVerificationError("self-signed"))
    p, sleeps = provider([[cert_err]], tmp_path)
    with pytest.raises(TtsUnavailable):
        await p.synthesize(req(tmp_path))
    assert sleeps == []


def test_rate_limit_is_transient_not_quota():
    assert isinstance(classify_http(429, "Rate limit exceeded"), TtsTransientError)
    assert isinstance(classify_http(429, "Too many requests, limit exceeded"), TtsTransientError)


class BadVoiceCommunicate:
    """edge_tts.Communicate rejects a malformed voice name with ValueError when constructed."""

    def __init__(self, text, voice, **kw):
        raise ValueError(f"Invalid voice '{voice}'.")


async def test_edge_bad_voice_is_invalid_input(tmp_path):
    sleeps = []

    async def no_sleep(s):
        sleeps.append(s)

    p = EdgeTtsProvider(communicate=BadVoiceCommunicate, sleep=no_sleep)
    with pytest.raises(TtsInvalidInput):
        await p.synthesize(TtsRequest(text="สวัสดี", voice="not a voice", out_path=tmp_path / "a.mp3"))
    assert sleeps == [], "a bad voice is not retried"


async def test_edge_no_audio_for_unknown_voice_is_invalid_input_without_retry(tmp_path):
    from edge_tts import exceptions as edge_exc

    FakeCommunicate.script = [[edge_exc.NoAudioReceived("No audio was received.")]] * 3
    FakeCommunicate.created = []
    sleeps = []

    async def no_sleep(s):
        sleeps.append(s)

    p = EdgeTtsProvider(communicate=FakeCommunicate, sleep=no_sleep, known_voices={"th-TH-PremwadeeNeural", "th-TH-NiwatNeural"})
    with pytest.raises(TtsInvalidInput, match="th-TH-Nobody"):
        await p.synthesize(TtsRequest(text="สวัสดี", voice="th-TH-NobodyNeural", out_path=tmp_path / "a.mp3"))
    assert len(FakeCommunicate.created) == 1 and sleeps == []


async def test_edge_no_audio_for_a_known_voice_is_still_retried(tmp_path):
    from edge_tts import exceptions as edge_exc

    FakeCommunicate.script = [[edge_exc.NoAudioReceived("x")], [{"type": "audio", "data": b"ID3"}]]
    FakeCommunicate.created = []

    async def no_sleep(s):
        pass

    p = EdgeTtsProvider(communicate=FakeCommunicate, sleep=no_sleep, known_voices={"th-TH-NiwatNeural"})
    r = await p.synthesize(req(tmp_path))
    assert r.audio_path.read_bytes() == b"ID3" and len(FakeCommunicate.created) == 2


def test_live_tests_are_deselected_by_default():
    import tomllib

    cfg = tomllib.loads((Path(__file__).parents[2] / "pyproject.toml").read_text(encoding="utf-8"))
    assert "-m 'not live'" in cfg["tool"]["pytest"]["ini_options"]["addopts"]
