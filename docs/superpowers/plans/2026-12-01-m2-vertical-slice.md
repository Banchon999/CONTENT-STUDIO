# M2 Vertical Slice (topic → 60 s 9:16 clip) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Inside the app, turn a topic into an upload-ready 60-second 9:16 MP4 — AI script, Thai voice-over, word timings, an image per scene, a scene-based timeline the user can edit scene by scene, karaoke Thai subtitles, platform presets — and export it on machine G (NVENC) and C (Quick Sync).

**Architecture:** Rust Core stays the only DB writer and orchestrates a persisted workflow; every AI/TTS/STT call is a job in the app.db queue run by the Python worker, which asks Rust for the provider key per request (`secret.get`, only while it holds a lease for that provider). The workflow assembles the timeline through an Edit Proposal the user approves. Render is a pure function Timeline + Scenes + Preset → FFmpeg arguments, run by a Rust render queue; the timeline "preview" is a fast low-resolution render of the same plan.

**Tech Stack:** Rust (timeline, project, core-app, render, subtitles, thai-text, new `secrets`), Python worker (aiohttp/httpx adapters, edge-tts, optional faster-whisper), Tauri 2 + React/TS, FFmpeg 9 full build, Windows Credential Manager (`keyring` crate).

**Spec:** `docs/architecture/technical-architecture.md` v2.5 — §18 M2, §4.3, §4.5, §4.5.1, §4.8, §4.15.1, §4.19, §3.5, §8.4, §13.1, §13.4; ADR-001/003/004/026. M1 ledger deferred minors (listed in Task 14).

## Global Constraints

- Time is integer flicks (705,600,000/s); never float seconds as source of truth; edits snap to the sequence frame rate.
- Rust Core is the only writer of app.db / project.db; the Python worker never opens a database.
- API keys live only in Windows Credential Manager (in-memory/env store on Linux dev/CI); never in SQLite, project files, logs, job payloads or crash reports. Worker gets a key per request from Rust.
- Cost policy per provider defaults to `warn_only`; credit/quota exhaustion is never retried: the job goes `waiting_user` and the UI says which provider and which work is waiting; completed work is kept.
- A paid call that timed out after sending is not retried automatically: `needs_review`.
- No silent voice switch and no silent model fallback: a fallback is shown to the user and recorded on the job.
- AI never edits the timeline directly: Edit Proposal → validate → (stale base → `needs_review`) → user approves → one undo group.
- Generated audio/images are project assets with provenance (provider, model/voice, params, text hash); TTS cache key = hash(normalized text + provider + voice + params).
- Subtitles: karaoke per word from word timings; Thai lines break only at ICU word boundaries; libass via FFmpeg.
- Platform presets are editable data with an "updated" date (TikTok, Reels, Shorts 9:16; YouTube 16:9): resolution, fps, codec/bitrate, loudness target (default −14 LUFS), max length, safe zone.
- Encoder chosen from the Machine Profile (real test encode): NVENC > QSV > AMF > libx264; presets never name an encoder.
- UI defaults to Thai; every user-facing error is `{code, message}` localized.
- Built-in Skills are instructions-only SKILL.md files; skills grant no permissions.

## Review Focus

1. **Credit exhausted or key missing mid-workflow** — the step stops as `waiting_user` with a Thai message naming the provider; scenes already voiced/illustrated are kept; "ทำต่อ" resumes only what is missing. (Task 10 `credit_exhaustion_pauses_and_resume_redoes_only_missing_scenes`.)
2. **LLM returns broken or schema-invalid JSON** — one automatic repair request, then a readable error; nothing reaches the timeline. (Task 3 `invalid_json_gets_one_repair_then_a_clear_error`, Task 10 `bad_script_never_creates_a_proposal`.)
3. **Editing one scene's narration** — only that scene's voice, timings and subtitles are regenerated; other scenes' assets keep their ids and files. (Task 10 `editing_scene_text_regenerates_only_that_scene`.)
4. **Export cancelled or app killed mid-render** — no half-written file under the final name; job `cancelled`/`failed`; temp file removed. (Task 8 `cancelled_render_leaves_no_output_file`.)
5. **Proposal approved after the user edited the timeline** — stale base revision → `needs_review`, never applied blindly; approving an up-to-date proposal is one undo step. (Task 9 `stale_proposal_needs_review`.)

---

### Task 1: Timeline M2 — tracks, redo, replace asset, scenes table

**Files:** Modify `crates/timeline/src/{model.rs, ops.rs}`, `crates/project/src/timeline_store.rs`; Create `crates/project/src/scenes.rs`, `migrations/project/0004_scenes.sql`; Test `crates/timeline/tests/m2_ops.rs`, `crates/project/tests/scenes.rs`

**Interfaces — Produces:**
- `pub enum TrackKind { Video, Audio, Subtitle }`; `pub struct Track { id: TrackId, kind: TrackKind, name: String, locked: bool }`; `Timeline::tracks(&self) -> &[Track]`; snapshot includes tracks (old snapshots without tracks load with defaults).
- `Timeline::with_default_tracks() -> Timeline` = `v1` Video "ภาพ", `a1` Audio "เสียงพากย์", `a2` Audio "เพลง", `s1` Subtitle "ซับไตเติล".
- `EditOp::ReplaceClipAsset { clip_id, asset_id, source_in, source_out }` (reversible); ops on a `locked` track → `EditError::TrackLocked(TrackId)`.
- `Timeline::redo(&mut self) -> Result<u64, EditError>` (cleared by any new group); `ProjectPackage::redo_edit(&mut self, timeline_id, actor) -> Result<u64, ProjectError>` journaled like undo (`kind='redo'`).
- Table `scenes(id TEXT PK, timeline_id, idx INTEGER, narration TEXT, visual TEXT, voice_asset_id, image_asset_id, words_json, voice_hash, status TEXT, updated_at)`; `pub struct Scene {..}` (serde) with `status ∈ {draft, voiced, timed, illustrated, ready, stale}`.
- `ProjectPackage::{scenes(timeline_id) -> Vec<Scene>, upsert_scene(&Scene), set_scene_narration(id, text) -> Scene /* status=stale, keeps image */, delete_scene(id)}` — each bumps revision.

- [ ] **Step 1: Tests** — `redo_reapplies_and_new_edit_clears_redo`; `replace_clip_asset_is_undoable`; `locked_track_rejects_edits`; `old_snapshot_without_tracks_loads_with_default_tracks`; `redo_survives_reopen` (project); `scene_crud_bumps_revision_and_survives_reopen`; `narration_change_marks_scene_stale_and_keeps_image`.
- [ ] **Step 2: Run** `cargo test -p timeline -p project` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS (crash_recovery still green)
- [ ] **Step 5: Commit** `feat(timeline): tracks, redo, replace-asset op, scene model`

---

### Task 2: Secrets store + provider settings + `secret.get` RPC

**Files:** Create `crates/secrets/src/lib.rs`, `migrations/app/0004_providers.sql`, `crates/core-app/src/providers.rs`; Modify `crates/core-app/src/rpc_server.rs`; Test `crates/secrets/tests/store.rs`, `crates/core-app/tests/providers.rs`

**Interfaces — Produces:**
- `pub trait SecretStore: Send + Sync { fn get(&self, key: &str) -> Result<Option<String>, SecretError>; fn set(&self, key: &str, value: &str) -> Result<(), SecretError>; fn delete(&self, key: &str) -> Result<(), SecretError>; }`; `WindowsCredentialStore` (`keyring`, service `AIContentStudio`, cfg(windows)); `MemoryStore`; `EnvStore` (reads `ACS_KEY_<UPPER_KEY>` read-only, Linux dev/CI); `default_store() -> Arc<dyn SecretStore>`.
- Table `providers(id TEXT PK, kind TEXT /* llm|image|tts|stt */, adapter TEXT, base_url TEXT, enabled INTEGER, cost_policy TEXT /* warn_only|hard_cap|none */, cap_usd REAL, settings_json TEXT)`; `ai_usage(id, at, provider, model, job_id, input_tokens, output_tokens, chars, images, seconds, cost_usd, estimated INTEGER)`.
- Built-in provider rows: `openrouter` (llm+image, `https://openrouter.ai/api/v1`), `deepseek` (llm, `https://api.deepseek.com`), `edge` (tts, no key), `azure_tts` (tts, settings `{region}`), `openai_stt` (stt, OpenAI-compatible `/audio/transcriptions`, base_url editable e.g. Groq), `local_whisper` (stt, no key, optional), `titlecard` (image, local, free).
- `Providers::{list() -> Vec<ProviderInfo>, set_key(id, key), has_key(id) -> bool, set_policy(id, policy, cap)}`; `ProviderInfo` never contains the key.
- RPC `secret.get {job_id, provider}` → `{value}` only if the calling worker holds the live lease on `job_id` and the job payload's `provider` == `provider`; otherwise error `-32040 forbidden`; every call audited (`secret.get`, provider, job id — never the value).

- [ ] **Step 1: Tests** — `memory_store_roundtrip`; `env_store_is_read_only`; `#[cfg(windows)] windows_store_roundtrip_and_delete` (CI); `provider_info_never_contains_the_key` (serde JSON has no key value); `secret_get_requires_live_lease_for_that_provider` (other job → forbidden; expired lease → forbidden; right lease → value); `secret_value_never_reaches_logs` (log file has no key after a `secret.get`).
- [ ] **Step 2: Run** `cargo test -p secrets -p core-app` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(core): secret store, provider settings, lease-gated secret.get`

---

### Task 3: Python provider adapters — LLM (OpenRouter, DeepSeek), image (OpenRouter, title card)

**Files:** Create `python/ai-worker/src/ai_worker/services/providers/{errors.py, openai_compat.py, image.py, titlecard.py}`, `python/ai-worker/src/ai_worker/jobs.py`; Modify `services/tts/errors.py` (re-export shared kinds), `handlers.py`, `rpc/client.py` (`secret_get`); Test `python/ai-worker/tests/providers/*.py`

**Interfaces — Produces (job kinds, payload → result):**
- Shared errors `ProviderError` kinds: `transient` (retry 0.5/1/2 s, max 3), `quota_exhausted`, `unavailable`, `invalid_input`, `sent_unknown` (timeout after the request was sent; never retried). Result of a failed job: `{"error_kind", "message", "provider"}`.
- `llm.chat {provider, model, messages, json_schema?, max_tokens, job_id}` → `{text, json?, usage:{input_tokens, output_tokens, cost_usd?}, model}`. With `json_schema`: request JSON output; if parse/validation fails, one repair turn ("your output was invalid because …, return only JSON"); still invalid → `invalid_input` "AI ส่งผลลัพธ์ไม่ตรงรูปแบบ".
- `image.generate {provider:"openrouter", model, prompt, width, height, out_path, job_id}` → `{path, model, usage}` (PNG written to `out_path.part`, renamed). `image.generate {provider:"titlecard", text, width, height, out_path, style}` → PNG via FFmpeg `drawtext`/`color` (free, offline; Thai font from kit fonts).
- Key: `client.secret_get(job_id, provider)` per request; never logged.

- [ ] **Step 1: Tests (local aiohttp test server, no network)** — `chat_returns_text_and_usage`; `invalid_json_gets_one_repair_then_a_clear_error`; `http_402_is_quota_exhausted_not_retried`; `timeout_after_send_is_sent_unknown_not_retried`; `429_rate_limit_retries_then_succeeds`; `deepseek_and_openrouter_use_their_base_urls`; `image_png_written_atomically`; `titlecard_renders_thai_text_png` (real ffmpeg); `api_key_is_not_in_logs_or_result`. Live (`-m live`): `openrouter_live_chat_json` (skipped without key).
- [ ] **Step 2: Run** `uv run pytest tests/providers` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(worker): LLM and image adapters with structured output and error kinds`

---

### Task 4: Rust AI job runner — submit, await, usage ledger, cost policy

**Files:** Create `crates/core-app/src/ai_jobs.rs`, `assets/data/prices.json`; Test `crates/core-app/tests/ai_jobs.rs`

**Interfaces — Produces:**
- `AiJobs::new(queue: Arc<Queue>, worker: Arc<LazyWorker>, providers: Arc<Providers>)`; `async fn run(&self, pool: &str, payload: Value) -> Result<Value, AiJobError>` (ensures worker started, enqueues, awaits terminal state).
- `pub enum AiJobError { WaitingUser { provider, reason: QuotaExhausted|MissingKey|HardCap }, NeedsReview { provider }, Unavailable { provider, message }, Invalid { message }, Cancelled }` with `code()` (`credit_exhausted`, `missing_key`, `hard_cap`, `needs_review`, `provider_unavailable`, `invalid_input`, `cancelled`) and Thai/English `message(lang)` naming the provider.
- Before enqueue: provider needs a key (except `edge`, `titlecard`, `local_whisper`) → `WaitingUser{MissingKey}`; `hard_cap` reached → `WaitingUser{HardCap}`.
- After success: insert `ai_usage` (provider cost if returned else estimate from `prices.json` `{updated, providers:{id:{model:{input_per_mtok, output_per_mtok, per_image, per_mchar}}}}`, `estimated=1`).
- `fn estimate(&self, plan: &[PlannedCall]) -> CostEstimate { total_usd, lines }`.
- Health/latency (§4.8): `ai_usage.latency_ms`; `AiJobs::test_provider(id) -> Result<ProviderHealth{ok, latency_ms, message}, AiJobError>` (smallest call: 1-token chat / voice list / tiny transcription), used by the Settings "ทดสอบ" button.

- [ ] **Step 1: Tests (fake worker: python stub handlers enabled by env `ACS_WORKER_FAKE=<comma list of job kinds | all>`, e.g. `all` in tests, `tts.synthesize` for the Linux windowed run)** — `success_records_usage_with_estimate_flag`; `quota_error_becomes_waiting_user_and_is_not_retried` (attempts == 1); `missing_key_fails_before_enqueue`; `hard_cap_blocks_next_call`; `test_provider_reports_latency`; `sent_unknown_becomes_needs_review`; `estimate_sums_scene_calls`.
- [ ] **Step 2: Run** `cargo test -p core-app --test ai_jobs` · FAIL
- [ ] **Step 3: Implement** (fake handlers live in `python/ai-worker/src/ai_worker/fake.py`, registered only for the kinds listed in `ACS_WORKER_FAKE`; the app never sets it)
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(core): AI job runner with usage ledger and cost policy`

---

### Task 5: TTS — Azure adapter, Voice Profile, Pronunciation Dictionary, scene voice job

**Files:** Create `python/ai-worker/src/ai_worker/services/tts/azure.py`, `migrations/project/0005_voice.sql`, `migrations/app/0005_lexicon.sql`; Modify `services/tts/__init__.py` (registry), `handlers.py`; Create `crates/core-app/src/voice.rs`; Test `python/ai-worker/tests/tts/test_azure.py`, `crates/core-app/tests/voice.rs`

**Interfaces — Produces:**
- Job `tts.synthesize {provider, voice, rate, pitch, volume, text, lexicon:[[from,to]], out_path, job_id}` → `{path, words:[[text, start_ms, end_ms]] | null, duration_ms, provider, voice, params_hash}`; Edge returns WordBoundary words; Azure REST (`https://{region}.tts.speech.microsoft.com/cognitiveservices/v1`, SSML, `audio-24khz-96kbitrate-mono-mp3`) returns `words: null`.
- Project table `voice_profile(id=1, provider, voice, rate, pitch, volume)` default Edge `th-TH-PremwadeeNeural`, `+0%`; tables `lexicon(scope /*project*/, from_text, to_text)` in project.db and `lexicon` in app.db (global). Project entry overrides global with the same `from_text`.
- `Voice::synthesize_scene(core, project_id, scene_id) -> Result<Scene, CoreError>`: text = normalize (worker) + lexicon; cache by `params_hash` → reuse existing asset; else job → import as asset (provenance JSON in `asset_media.info_json.provenance`) → scene.voice_asset_id, status `voiced`.
- Changing the profile's voice when scenes already have audio returns `voice_change_requires_full_regen` unless `regenerate_all=true` (no mixed voices).

- [ ] **Step 1: Tests** — Azure: `azure_sends_ssml_with_lexicon_applied`, `azure_401_is_unavailable`, `azure_429_quota_text_is_quota_exhausted` (local test server). Rust (fake worker): `scene_voice_is_cached_by_params_hash`; `project_lexicon_overrides_global`; `changing_voice_with_existing_audio_requires_full_regen`; `voice_asset_has_provenance`.
- [ ] **Step 2: Run** · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** `cargo test -p core-app --test voice && (cd python/ai-worker && uv run pytest)` · PASS
- [ ] **Step 5: Commit** `feat(tts): Azure adapter, voice profile, pronunciation dictionary, cached scene voice`

---

### Task 6: Word timings — provider boundaries, STT alignment, estimated fallback

**Files:** Create `crates/thai-text/src/align.rs`, `python/ai-worker/src/ai_worker/services/stt/{openai_compat.py, local_whisper.py}`, `crates/core-app/src/timing.rs`; Test `crates/thai-text/tests/align.rs`, `python/ai-worker/tests/stt/*.py`, `crates/core-app/tests/timing.rs`

**Interfaces — Produces:**
- `thai_text::align::align_words(script: &str, recognized: &[(String, i64, i64)], total_ms: i64) -> Vec<TimedWord>` where script tokens = ICU words of the script; times come from character-level DP alignment with recognized text; tokens with no match are interpolated between neighbours; result is monotonic, non-overlapping, covers `[first.start, last.end] ⊆ [0, total_ms]`. `TimedWord { text, start_ms, end_ms, source: Provider|Aligned|Estimated }`.
- `thai_text::align::estimate_words(script, total_ms) -> Vec<TimedWord>` — proportional to grapheme count, pauses at punctuation/spaces (Estimated).
- Job `stt.transcribe {provider, audio_path, language:"th", job_id}` → `{words:[[text,start_ms,end_ms]]}` (OpenAI-compatible `timestamp_granularities[]=word`; `local_whisper` uses faster-whisper `word_timestamps=True` if installed, else `unavailable`).
- `Timing::time_scene(core, project_id, scene_id) -> Scene`: provider words (if ≥ 80 % of script graphemes matched) → else configured STT → else estimate; scene.words_json, status `timed`; UI shows the source.

- [ ] **Step 1: Tests** — `align_exact_match_keeps_times`; `align_handles_missing_and_extra_words` (Thai, numbers spoken as words); `aligned_words_are_monotonic_and_cover_audio`; `estimate_is_proportional_and_pauses_at_spaces`; Python `openai_compat_requests_word_timestamps`; Rust `timing_falls_back_to_estimate_without_stt_and_marks_source`.
- [ ] **Step 2: Run** · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(timing): word timings from TTS, STT alignment or estimate`

---

### Task 7: Hardware detection → Machine Profile

**Files:** Create `crates/core-app/src/machine.rs` (stores into the existing app.db `machine_profile` key/value table, key `profile.json`); Modify `crates/render/src/capability.rs` (expose test-encode result); Test `crates/core-app/tests/machine.rs`

**Interfaces — Produces:** `MachineProfile { ffmpeg_version, encoders_ok: Vec<HwEncoder>, chosen_h264: EncoderChoice, gpu_label, detected_at }`; `machine::detect_or_load(db, ffmpeg) -> MachineProfile` (re-detects when ffmpeg version/path changes or on `force`); stored in `machine_profile`; `AppCore::machine_profile()`, command `machine_profile(force)`.

- [ ] **Step 1: Tests** — `profile_is_cached_until_ffmpeg_changes`; `software_fallback_when_no_hw_encoder_passes_test_encode` (CI Linux); `force_redetects`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(core): machine profile with tested encoder choice`

---

### Task 8: Render engine — presets, render plan, render queue, sidecars, preview render

**Files:** Create `crates/render/src/{plan.rs, presets.rs, queue.rs}`, `assets/data/platform_presets.json`; Modify `crates/subtitles/src/lib.rs` (cues from scenes); Test `crates/render/tests/{plan.rs, queue.rs, presets.rs}`

**Interfaces — Produces:**
- `presets.json`: `{updated:"2026-12-01", presets:[{id:"tiktok", name, aspect:"9:16", width:1080, height:1920, fps:30, video_kbps:8000, audio_kbps:192, loudness_lufs:-14, max_seconds:600, safe_zone:{top,bottom,left,right} /* fractions */}, reels, shorts (max 180), youtube 16:9 1920×1080 max 43200]}`; `load_presets(dir) -> Vec<Preset>` (user copy in app data overrides built-in).
- `pub struct RenderInput { timeline: TimelineSnapshot, scenes: Vec<Scene>, assets: HashMap<AssetId, PathBuf>, subtitle_style: SubtitleStyle, preset: Preset, encoder: EncoderChoice, scale: f32 /* 1.0 export, 0.5 preview */ }`; `fn build_plan(&RenderInput, out: &Path, work_dir: &Path) -> Result<RenderPlan, PlanError>` (pure: writes nothing) → `RenderPlan { args: Vec<String>, ass: String, duration: Ticks }`. Images: scale+pad/crop to frame, gentle zoom (`zoompan`) per clip; audio a1 + a2 (ducked −12 dB under voice) → `loudnorm=I={lufs}`; subtitles burned from ASS (karaoke).
- `RenderQueue::{submit(job: RenderJob) -> String, progress(id) -> Progress{ratio, eta_s, state}, cancel(id)}`; runs FFmpeg with `-progress pipe:1` into `<out>.partial.mp4`, renames on success; on cancel/kill: child killed, partial removed, state `cancelled`/`failed`; jobs recorded in app.db `jobs` (pool `render`, run by Rust).
- Sidecars: `export_srt/export_vtt(scenes, variant, path)`; length > preset `max_seconds` → `PlanWarning::TooLong`.

- [ ] **Step 1: Tests** — `plan_is_pure_and_deterministic`; `plan_uses_profile_encoder_not_preset`; `render_60s_9x16_produces_1080x1920_with_audio_and_burned_subs` (real ffmpeg, title-card images + sine voice; ffprobe checks size/duration ±1 frame, loudness within ±1.5 LU of −14); `cancelled_render_leaves_no_output_file`; `too_long_for_shorts_warns`; `user_presets_override_builtin`; `srt_matches_scene_word_timings`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(render): presets, pure render plan, render queue with progress/cancel, sidecars`

---

### Task 9: Edit Proposals

**Files:** Create `packages/contracts/schemas/timeline/edit_proposal.schema.json` (+ codegen), `crates/project/src/proposals.rs`, `migrations/project/0006_proposals.sql`; Test `crates/project/tests/proposals.rs`

**Interfaces — Produces:**
- Schema as spec §4.3 (`proposal_id, project_id, timeline_id, base_revision, actor{type,id}, rationale, operations[]`) + `scene_updates[]` (scene rows to upsert with the proposal).
- Table `proposals(id PK, timeline_id, base_revision, actor_json, rationale, body_json, status /* pending|applied|rejected|needs_review */, created_at, decided_at)`.
- `ProjectPackage::{submit_proposal(&EditProposal) -> Result<ProposalStatus>, proposals(status?) -> Vec<..>, apply_proposal(id, actor) -> Result<u64>, reject_proposal(id)}`; validation: schema, clips/tracks exist, not locked; stale base at submit or apply → `needs_review` (no auto-rebase in M2); apply = one journal group + scene updates in the same transaction.

- [ ] **Step 1: Tests** — `valid_proposal_applies_as_one_undo_step`; `stale_proposal_needs_review`; `invalid_ops_are_rejected_with_reason`; `locked_track_rejected`; `scene_updates_apply_atomically_with_ops`; `rejected_proposal_changes_nothing`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(project): edit proposals with validation and stale detection`

---

### Task 10: Skills (built-in) + "topic → short clip" workflow

**Files:** Create `assets/skills/{short-hook-writer,short-script,voiceover-direction,broll-planner}/SKILL.md`, `crates/core-app/src/{skills.rs, workflow.rs}`, `migrations/project/0007_workflow.sql`; Modify `crates/mcp-gateway/src/server.rs` (`skill.list`, `skill.get`); Test `crates/core-app/tests/{skills.rs, workflow.rs}`

**Interfaces — Produces:**
- `Skills::load(builtin_dir, global_dir, project_dir) -> Skills`; `index() -> Vec<SkillIndex{name, description, scope, version, hash}>`; `get(name) -> Skill{frontmatter, body}`; project overrides global overrides built-in; `scripts/` never executed.
- Table `workflow_runs(id, kind, input_json, state_json, status /* running|waiting_user|needs_review|done|failed|cancelled */, created_at, updated_at)`.
- `Workflow::start_short_clip(core, project_id, ShortClipInput { topic, own_script: Option<String>, seconds: 60, image_mode: Ai|TitleCard|None, llm: ProviderModel, image: ProviderModel }) -> RunId`; steps (each persisted before/after): `script` (LLM with pinned skills `short-hook-writer`+`short-script`, output = ScriptResult contract; skipped with `own_script` split into scenes at blank lines) → `scenes` (create scene rows) → per scene `voice` → `timing` → `image` (prompt from `broll-planner`) → `proposal` (clips on v1/a1 laid end-to-end by voice duration, frame-snapped) → status `done` after the user approves.
- `Workflow::resume(run_id)` continues from persisted state; scenes already `voiced/timed/illustrated` are skipped. `Workflow::regenerate_scene(project_id, scene_id, what: Voice|Image|All)`; `Workflow::estimate(input) -> CostEstimate`.
- Errors from Task 4 map to run status (`waiting_user` / `needs_review`) with the message.

- [ ] **Step 1: Tests (fake worker)** — `skills_override_order_and_hash`; `skill_scripts_are_never_run`; `mcp_skill_list_returns_index`; `full_run_creates_scenes_and_one_pending_proposal`; `bad_script_never_creates_a_proposal`; `credit_exhaustion_pauses_and_resume_redoes_only_missing_scenes`; `killed_mid_run_resumes_without_redoing_done_steps`; `editing_scene_text_regenerates_only_that_scene`; `own_script_skips_llm_and_costs_nothing`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(workflow): built-in skills and resumable topic-to-clip workflow`

---

### Task 11: UI — timeline view and scene editor

**Files:** Create `apps/desktop/src/components/{Timeline.tsx, ScenePanel.tsx, ProposalReview.tsx}` (+ tests); Modify `commands.rs`, `app.rs` (commands: `timeline_get`, `timeline_edit(ops)`, `timeline_undo/redo`, `scenes_list`, `scene_update_text`, `scene_regenerate`, `scene_replace_image(asset_id)`, `proposals_list`, `proposal_apply/reject`, `preview_render`)

**Interfaces:** Timeline shows tracks (locked badge), clips sized by duration with scene number, playhead; select clip → Split at playhead / Delete / drag to move / edge-drag to trim (snapped to frames); Ctrl+Z / Ctrl+Shift+Z; scene list with narration textarea, voice ▶, image thumb, status chip (Thai), buttons "สร้างเสียงใหม่", "สร้างภาพใหม่", "เลือกภาพจากสื่อ"; proposal banner "AI เสนอการแก้ไข N รายการ" → อนุมัติ / ปฏิเสธ; "อัปเดตตัวอย่าง" renders a 540×960 preview and plays it.

- [ ] **Step 1: Vitest** — `timeline_renders_clips_proportionally_with_scene_numbers`; `split_calls_timeline_edit_with_split_op_at_playhead`; `undo_redo_shortcuts`; `scene_text_edit_marks_stale_and_offers_regenerate`; `proposal_banner_apply_and_reject`; `needs_review_proposal_cannot_be_applied`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(desktop): timeline view, scene editor, proposal review`

---

### Task 12: UI — workflow wizard, export panel, settings

**Files:** Create `apps/desktop/src/components/{ClipWizard.tsx, ExportPanel.tsx, Settings.tsx, SafeZone.tsx, CreditBanner.tsx}` (+ tests); commands `workflow_start/resume/cancel/estimate/status`, `export_start/progress/cancel`, `export_sidecars`, `providers_list`, `provider_set_key/policy`, `voice_profile_get/set`, `lexicon_list/set`, `voices_list`, `usage_summary`, `machine_profile`

**Interfaces:** Wizard: topic, length (15/30/60/90 s), "ใช้สคริปต์ของฉันเอง" textarea, image mode (AI / การ์ดข้อความ ฟรี / ไม่มี), model pickers, estimate shown ("ประมาณ ฿x / $y"), Start → progress per step/scene. Credit banner on `waiting_user`: provider name, 4 choices (ทำต่อ / เปลี่ยนผู้ให้บริการ / ใช้ Edge TTS / ยกเลิก). Export: preset checklist (TikTok/Reels/Shorts/YouTube), too-long warning, progress bar + ยกเลิก, open folder, SRT/VTT checkbox. Safe-zone overlay toggle over the preview. Settings: API keys (masked, test button), cost policy, usage this month, voice profile (voice list + preview), dictionary editor, machine profile (encoder) with "ตรวจใหม่".

- [ ] **Step 1: Vitest** — `wizard_shows_estimate_and_free_path_costs_zero`; `credit_banner_offers_four_choices_and_resume`; `export_warns_when_too_long_for_shorts`; `export_progress_and_cancel`; `api_key_input_is_never_echoed_back` (field cleared after save, only "ตั้งค่าแล้ว"); `safe_zone_overlay_matches_preset_fractions`.
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `feat(desktop): clip wizard, export panel, settings`

---

### Task 13: Windowed end-to-end — topic to MP4

**Files:** Extend `apps/desktop/scripts/e2e.sh` (`ACS_E2E_SCRIPT=m2`), `commands.rs` (`e2e_config` gains `mode`), App e2e flow

- [ ] **Step 1:** Scripted flow (free path; `ACS_WORKER_FAKE=tts.synthesize` only on Linux where Edge is unreachable): own 6-scene Thai script → voice → timing → title cards → approve proposal → export TikTok preset → report `{ok, duration_s, width, height, subs:true}`; screenshot after export with the timeline and scene list visible.
- [ ] **Step 2:** One live run here with OpenRouter (LLM script + 1 AI image) to verify real adapters; record cost in the ledger.
- [ ] **Step 3:** Look at screenshots and a frame grab of the MP4 (Thai karaoke subtitle, image, safe zone respected).
- [ ] **Step 4: Commit** `test(desktop): windowed topic-to-mp4 check`

---

### Task 14: M1 deferred minors

**Files:** `crates/core-app/src/{app.rs, workspace.rs}`, `apps/desktop/src-tauri/{src/main.rs, tauri.conf.json, Cargo.toml}`, `crates/assets/src/probe.rs`, `crates/mcp-gateway/src/server.rs`, `crates/project/src/pack.rs`

- [ ] **Step 1: Tests, one per item** — `startup_failure_shows_a_message_not_a_crash` (AppCore::start error → `StartupError` rendered by a minimal error window path; test the Rust side returns localized text); `second_instance_focuses_first` (tauri-plugin-single-instance wired; unit test of the arg handler); `ffprobe_times_out` (30 s, injectable); `leftover_unpack_and_partial_files_are_cleaned_on_start` (`.unpack-*` and `*.partial` older than 1 h; backups listed, not deleted); `fallback_errors_have_no_english_internals_in_thai`; `gateway_checks_permission_before_existence` + list filtering audited; `closing_a_project_revokes_asset_scope` (forbid list); default window fits 1024×768 (`maximized: false`, size 1180×720, `minWidth 960`).
- [ ] **Step 2–4:** FAIL → implement → PASS
- [ ] **Step 5: Commit** `fix: M1 deferred minors`

---

### Task 15: Windows kit + CI + docs for M2

**Files:** `.github/workflows/windows-kit.yml`, `tools/test-kit/{M2-SELF-CHECK.bat, scripts/m2-selfcheck.ps1, START-HERE.txt}`, `docs/m2-windows-testing.md`

- [ ] **Step 1:** Windows self-check runs the free path for real (Edge TTS live from the runner, title cards, export TikTok preset with the profile encoder) and uploads the MP4 frame grab + screenshot.
- [ ] **Step 2:** START-HERE M2 checklist: set OpenRouter key → topic → 60 s clip; edit scene 3 text → only it regenerates; replace an image; credit-exhausted behaviour (use an empty/invalid key); export on G (NVENC) and C (QSV) — note encoder and time.
- [ ] **Step 3:** Push; CI green Linux + Windows; read self-check output and images.
- [ ] **Step 4: Commit** `ci: M2 test kit`
