# ADR-026: TTS provider abstraction

- **Status:** proposed (needs listening test) — **Date:** 2026-11-30 — **Evidence:** `spikes/results/tts-bakeoff.md`

## Decision
`TtsProvider` protocol with capabilities; Edge TTS (community `edge-tts`, free, unofficial) is the default; Azure AI Speech
is the first paid fallback (same voice names). Errors map to four kinds: transient (retry 0.5/1 s, max 3), quota exhausted
(no retry → credit-exhaustion flow), unavailable (blocked/unauthorised/TLS → switch provider), invalid input.
Thai text is normalised (numbers, decimals, %) and a whole-word lexicon applied before synthesis; audio is cached by
`params_hash(text, provider, voice, rate, pitch)` and stored as a project asset.
