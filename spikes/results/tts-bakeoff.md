# Spike result — TTS adapter and bake-off (Task 9)

## Automated (Linux) — `uv run pytest tests/tts -m "not live"`: 14/14 pass

- Thai number reading: 60 → หกสิบ, 21 → ยี่สิบเอ็ด, 101 → หนึ่งร้อยเอ็ด, 1,000 → หนึ่งพัน, 1,000,001 → หนึ่งล้านเอ็ด,
  2.5% → สองจุดห้าเปอร์เซ็นต์; lexicon replaces whole words only (TikTok ≠ TikTokers).
- Cache key changes with any of text / provider / voice / rate / pitch.
- Error kinds: 5xx & connection reset → retry with backoff 0.5 s, 1 s (max 3 attempts); 402 / quota-429 → `TtsQuotaExhausted`
  (no retry → Credit-Exhaustion flow); 401/403/TLS failure → `TtsUnavailable` (no retry); empty text → `TtsInvalidInput`;
  no partial `.mp3` left behind on failure; WordBoundary offsets converted to ms.

## Live Edge TTS — PENDING-USER

Could not run in the cloud sandbox: its HTTPS proxy does not support WebSocket upgrades, which Edge TTS requires
(the adapter correctly reported `TtsUnavailable: TLS failure …` and did not retry). Run on Windows (from `python/ai-worker`):

```
uv run pytest -m live tests/tts/test_edge_live.py -s        # target: 60 s script in ≤ 20 s
uv run python ../../spikes/tts-bakeoff/run_bakeoff.py      # writes spikes/tts-bakeoff/out/edge/*.mp3 + word timings
```

Then listen and fill `spikes/tts-bakeoff/rubric.md`. Pass: Edge ≥ 3/5 for tones and naturalness, and one paid backup chosen
(Azure first — same voice names as Edge; adapters for paid providers are M1 work).

Script used: `spikes/tts-bakeoff/script_th.txt` (≈ 60 s: numbers 40 / 1,250 / 3.5 ล้าน / 60, TikTok / YouTube, ฤๅษี, เด็กๆ, สั้นๆ, quotes).
