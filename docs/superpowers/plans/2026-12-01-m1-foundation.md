# M1 — Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Windows desktop app in which you can create, open and close projects, import media with metadata and thumbnails, preview a clip, and never lose work when the process is killed — with a basic permission engine, logging and Thai/English UI.

**Architecture:** Product logic lives in Rust crates that are testable without Tauri (`core-app` gains an `AppCore` facade); the Tauri shell only maps commands to `AppCore`. Every timeline edit is committed as an `EditGroup` row in `project.db` inside one SQLite transaction (that *is* autosave); loading = latest snapshot + replay. M0 spike decisions apply (ADR-001…006, 017, 025).

**Tech Stack:** Rust (rusqlite, tokio, tracing), Tauri 2 (+ plugin-dialog), React + TypeScript (Vitest, Testing Library), FFmpeg/FFprobe, Python worker (unchanged)

**Spec:** `docs/architecture/technical-architecture.md` (§2.4, §3.5, §4.1–4.3, §4.6, §4.18, §7, §13, §14, §18 M1) · M0 results in `spikes/results/` and `docs/adr/`

## Global Constraints

- All M0 Global Constraints still hold (Rust is the only DB writer, flicks time, ULIDs, UTC ISO-8601, contracts single source, no secrets in DB/logs, Thai paths and > 260-char paths).
- M1 exit criterion (Spec §18): create/open/close a project; **kill the process during editing, reopen, no data lost — automated test**.
- UI default language **Thai**, English selectable (Spec §14.2 "i18n ตั้งแต่ M1").
- Cache (thumbnails, proxies) lives per machine under the app cache dir, never in the project package (Spec §3.5).
- Every timeline change goes through `EditGroup` + `base_revision` (Spec §4.3); deletes by non-user principals need approval (Spec §4.18).
- Python worker starts lazily on the first AI job (ADR-001).

## Review Focus

1. **Process killed during an edit or an import** — reopen shows the last *completed* edit, never half an edit; no asset row without its file and no orphan file without a row. (Tests: Task 3 kill test, Task 5 import atomicity test.)
2. **Project already open in another window/process** — a clear "already open" message, not a crash or a second writer. (Task 4.)
3. **Files FFprobe can't read** — 0-byte, renamed `.txt` → `.mp4`, unsupported formats — rejected with a readable error; the other files in the same import still import. (Task 5.)
4. **Project folder moved, renamed or deleted** while listed in Recent or in the restored session — shown as missing, never blocks startup. (Task 4.)
5. **An agent/client reaching outside its scope** — another project, or a delete — is denied or needs approval, and is written to the audit log. (Task 6.)

---

### Task 1: App paths, global job queue in app.db, lazy worker

**Files:**
- Create: `crates/core-app/src/paths.rs`, `crates/core-app/src/worker.rs`, `migrations/app/0002_jobs.sql`
- Modify: `crates/storage/src/lib.rs` (register app migration 2), `crates/core-app/src/lib.rs`
- Test: `crates/core-app/tests/paths_worker.rs`, `crates/storage/tests/db.rs`

**Interfaces:**
- Produces:
  - `pub struct AppPaths { pub data_dir: PathBuf, pub cache_dir: PathBuf, pub logs_dir: PathBuf, pub projects_root: PathBuf }`
  - `AppPaths::under(root: &Path) -> AppPaths` (= `root/data`, `root/cache`, `root/logs`, `root/Projects`), `AppPaths::ensure(&self) -> io::Result<()>`, `AppPaths::app_db(&self) -> PathBuf` (= `data_dir/app.db`), `AppPaths::project_cache(&self, project_id: &str) -> PathBuf` (= `cache_dir/<id>`)
  - `app.db` gains `jobs`, `job_attempts` (same columns as project migration 0001)
  - `pub struct LazyWorker` — `LazyWorker::new(spec: WorkerSpec, queue: Arc<Queue>)`, `async fn ensure_started(&self)`, `fn is_started(&self) -> bool`, `fn status(&self) -> Option<watch::Receiver<WorkerStatus>>`, `async fn shutdown(&self)`

- [ ] **Step 1: Tests** — `app_db_has_job_tables` (storage); `paths_under_root_are_separate_and_created` (all four dirs exist after `ensure`, `project_cache("X")` ends with `cache/X`); `worker_is_not_spawned_until_needed` (`is_started() == false`, no python child exists; after `ensure_started` status reaches `Ready` within 20 s and a job enqueued in app.db completes); `ensure_started_twice_spawns_one_worker` (same pid).
- [ ] **Step 2: Run** `cargo test -p storage -p core-app` · Expected: FAIL (missing items)
- [ ] **Step 3: Implement** — `LazyWorker` holds `tokio::sync::OnceCell<Supervisor>`.
- [ ] **Step 4: Run** the same · Expected: PASS
- [ ] **Step 5: Commit** `feat(core): app paths, app-level job queue, lazy worker start`

---

### Task 2: Logging with secret redaction

**Files:**
- Create: `crates/core-app/src/logging.rs`
- Test: `crates/core-app/tests/logging.rs`

**Interfaces:**
- Produces: `pub fn redact(s: &str) -> Cow<'_, str>`; `pub fn init_logging(logs_dir: &Path) -> io::Result<LogGuard>` — JSON lines, daily file `acs.YYYY-MM-DD.log`, keeps 14 files, every line passes through `redact`.
- Redaction patterns (replace with `[REDACTED]`): any run of ≥ 32 hex chars; `sk-` / `sk_` followed by ≥ 16 `[A-Za-z0-9_-]`; `Bearer <token>`; `ACS_CLIENT_TOKEN=<value>`.

- [ ] **Step 1: Tests** — `redact("token=" + 64 hex)` contains no hex run; `redact("Authorization: Bearer abc.def.ghi")` → `Authorization: Bearer [REDACTED]`; `redact("sk-ant-api03-AAAAAAAAAAAAAAAA")` redacted; `redact("ราคา 1,250 บาท")` unchanged (borrowed); `logs_are_written_redacted` — after `init_logging(tmp)` and `tracing::info!(token = %hex64, "hello")`, the day's file contains `hello` and not the token.
- [ ] **Step 2: Run** `cargo test -p core-app --test logging` · FAIL
- [ ] **Step 3: Implement** with `tracing-subscriber` (json) + `tracing-appender` rolling daily writer wrapped in a redacting `MakeWriter`; a test guard allows re-init per test (`LogGuard` drop flushes).
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(core): structured logs with secret redaction`

---

### Task 3: Timeline persistence — autosave journal and crash recovery (M1 exit criterion)

**Files:**
- Create: `migrations/project/0002_timeline.sql`, `crates/project/src/timeline_store.rs`, `crates/project/tests/timeline_store.rs`, `crates/project/tests/crash_recovery.rs`
- Modify: `crates/timeline/src/model.rs` (restore + inverse access), `crates/storage/src/lib.rs` (project migration 2), `crates/project/src/lib.rs`

**Interfaces:**
- Consumes: `timeline::{Timeline, EditGroup, EditOp, FrameRate}` (M0)
- Produces (timeline crate):
  - `Timeline::restore(snapshot: TimelineSnapshot, revision: u64) -> Timeline`
  - `Timeline::last_inverse(&self) -> Option<&[EditOp]>` (inverse of the most recent group/undo)
- Produces (project crate):
  - Tables: `timelines(id, name, fps_num, fps_den, created_at)`, `timeline_groups(timeline_id, revision, kind /* 'edit'|'undo' */, actor, ops_json, inverse_json, at, PRIMARY KEY(timeline_id, revision))`, `timeline_snapshots(timeline_id, revision, clips_json, at, PRIMARY KEY(timeline_id, revision))`
  - `ProjectPackage::create_timeline(&mut self, name: &str, rate: FrameRate) -> Result<String, ProjectError>`
  - `ProjectPackage::load_timeline(&self, id: &str) -> Result<Timeline, ProjectError>` — latest snapshot + replay of later groups
  - `ProjectPackage::commit_edit(&mut self, timeline_id: &str, group: &EditGroup, base_revision: u64, actor: &str) -> Result<u64, ProjectError>` — applies to the cached in-memory timeline, writes the group row **and** bumps the project revision in one transaction; on DB error the in-memory timeline is rolled back
  - `ProjectPackage::undo_edit(&mut self, timeline_id: &str, actor: &str) -> Result<u64, ProjectError>`
  - Snapshot every `SNAPSHOT_EVERY = 200` revisions; `ProjectError::Edit(EditError)` variant

- [ ] **Step 1: Tests (`timeline_store.rs`)** — `committed_edits_survive_close_and_reopen` (create timeline, 3 groups, close, open, `load_timeline` snapshot equals in-memory snapshot, revision 3, project revision bumped by 3); `undo_survives_reopen`; `stale_base_revision_is_rejected_and_nothing_written`; `snapshot_then_replay_equals_full_replay` (450 groups → snapshots at 200/400; load equals a fresh replay of all 450).
- [ ] **Step 2: Test (`crash_recovery.rs`)** — `killed_during_editing_reopens_at_last_completed_edit`: the test re-executes its own binary with `ACS_CRASH_CHILD=<dir>`; the child commits deterministic groups in a loop and prints `committed <rev>` after each `commit_edit` returns; the parent reads ≥ 50 lines, then kills the child (`Child::kill`), reopens the project and asserts: loaded revision ≥ last printed revision; loaded snapshot equals a fresh `Timeline` replaying the same deterministic groups up to that revision (no partial group); no clip overlap. Repeat 5 times with different kill points.
- [ ] **Step 3: Run** `cargo test -p timeline -p project` · FAIL
- [ ] **Step 4: Implement**
- [ ] **Step 5: Run** · PASS (also on Windows CI)
- [ ] **Step 6: Commit** `feat(project): timeline journal with autosave and crash recovery`

---

### Task 4: Workspace — create/open/close, recent projects, session restore

**Files:**
- Create: `crates/core-app/src/workspace.rs`
- Test: `crates/core-app/tests/workspace.rs`

**Interfaces:**
- Consumes: `ProjectPackage` (project crate), `AppPaths` (Task 1), `app.db` tables `recent_projects`, `settings`
- Produces:
  - `pub struct ProjectSummary { pub id: String, pub name: String, pub dir: PathBuf, pub revision: u64 }` (serde)
  - `pub struct RecentProject { pub id: String, pub name: String, pub dir: PathBuf, pub opened_at: String, pub missing: bool }` (serde)
  - `pub enum WorkspaceError { AlreadyOpen(String), LockedElsewhere(PathBuf), NotAProject(PathBuf), NotOpen(String), Project(ProjectError), Db(..) }` with Thai+English user messages via `fn message(&self, lang: Lang) -> String`
  - `Workspace::new(app_db: Connection, paths: AppPaths)`; `create_project(&mut self, name: &str, parent: Option<&Path>) -> Result<ProjectSummary, _>` (default parent `paths.projects_root`); `open_project(&mut self, dir: &Path) -> Result<ProjectSummary, _>` (returns the existing summary if already open in this workspace); `close_project(&mut self, id: &str)`; `open_projects(&self) -> Vec<ProjectSummary>`; `with_project<T>(&mut self, id, f: impl FnOnce(&mut ProjectPackage) -> T) -> Result<T, _>`; `recent(&self, limit: usize) -> Vec<RecentProject>`; `save_session(&self)` (settings key `session.open_projects` = JSON list of dirs); `restore_session(&mut self) -> Vec<(PathBuf, Result<ProjectSummary, WorkspaceError>)>`
  - `Lang::{Th, En}`

- [ ] **Step 1: Tests** — `create_lists_as_open_and_recent`; `open_twice_returns_same_project_not_error`; `locked_by_another_process_is_reported` (lock the package from a second `ProjectPackage::open` in the test → `LockedElsewhere`); `close_releases_lock`; `session_restores_after_unclean_exit` (save_session, drop workspace without closing, new workspace restores both); (Review Focus 4) `moved_project_is_marked_missing_and_restore_continues` (rename one dir: recent shows `missing: true`, restore returns an error for it and still opens the other); `thai_project_name_roundtrips`.
- [ ] **Step 2: Run** `cargo test -p core-app --test workspace` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(core): workspace with recent projects and session restore`

---

### Task 5: Asset import with metadata and thumbnails

**Files:**
- Create: `crates/assets/src/{lib.rs, probe.rs, import.rs, thumbs.rs}`, `migrations/project/0003_asset_media.sql`
- Modify: `crates/render/src/capability.rs` (`locate_ffprobe`), `crates/project/src/package.rs` (asset import bumps revision; transactional insert)
- Test: `crates/assets/tests/{probe.rs, import.rs}`

**Interfaces:**
- Produces:
  - `render::locate_ffprobe() -> Option<PathBuf>` (`ACS_FFPROBE`, else next to located ffmpeg, else PATH)
  - `pub enum MediaKind { Video, Audio, Image }`; `pub struct MediaInfo { kind, duration_ticks: Option<i64>, width: Option<u32>, height: Option<u32>, fps: Option<FrameRate>, vfr: bool, video_codec: Option<String>, audio_codec: Option<String>, channels: Option<u32>, sample_rate: Option<u32> }` (serde)
  - `probe(ffprobe: &Path, file: &Path) -> Result<MediaInfo, AssetError>` — `ffprobe -v error -print_format json -show_streams -show_format`; `vfr = r_frame_rate != avg_frame_rate`; still images (png/jpg/webp, single frame) → `Image`
  - Table `asset_media(asset_id PRIMARY KEY REFERENCES assets(id), info_json)`
  - `pub enum ImportMode { Copy, Link }`; `import_files(pkg: &mut ProjectPackage, ffprobe: &Path, files: &[PathBuf], mode: ImportMode) -> Vec<(PathBuf, Result<AssetRecord, AssetError>)>`
  - `pub struct AssetRecord { pub id: String, pub file_name: String, pub storage: String, pub path: PathBuf, pub media: MediaInfo, pub size: u64 }` (serde); `list_assets(pkg: &ProjectPackage) -> Result<Vec<AssetRecord>, AssetError>`
  - `pub enum AssetError { NotMedia { file: PathBuf, reason: String }, Io(..), Project(..) }`
  - `thumbnail(ffmpeg: &Path, asset: &AssetRecord, out_dir: &Path) -> Result<PathBuf, AssetError>` → `out_dir/<asset_id>.jpg`, 320 px wide, frame at 10 % of duration (images: scaled copy; audio: none → `Ok` of a waveform-free placeholder is **not** created; returns `AssetError::NotMedia` for audio)

- [ ] **Step 1: Tests (generate fixtures with ffmpeg lavfi in a temp dir)** — `probes_video_with_audio` (2 s 640×360 30 fps h264 + aac: kind Video, duration ≈ 2 s ± 1 frame, 30/1 fps, channels 2); `probes_wav_and_png`; (Review Focus 3) `rejects_zero_byte_and_text_renamed_to_mp4_but_imports_the_rest` (3 files, one good → 1 Ok, 2 `NotMedia`, exactly 1 asset row); `copy_import_puts_file_under_assets_and_bumps_revision`; `link_import_keeps_external_path`; `thai_file_name_imports`; (Review Focus 1) `failed_copy_leaves_no_row_and_no_file` (destination made read-only → error, no row, no partial file); `thumbnail_is_written_to_cache_not_project`.
- [ ] **Step 2: Run** `cargo test -p assets` · FAIL
- [ ] **Step 3: Implement** — copy to `assets/<name>.part`, fsync, rename, then insert row in one transaction; delete the file if the insert fails.
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(assets): import with ffprobe metadata and cached thumbnails`

---

### Task 6: Basic permission engine and audit log

**Files:**
- Create: `crates/policy/src/lib.rs`, `migrations/app/0003_grants.sql`
- Modify: `crates/mcp-gateway/src/{server.rs, registry.rs, bin/acs-studio-dev.rs}`
- Test: `crates/policy/tests/policy.rs`, `crates/mcp-bridge/tests/bridge.rs` (new cases)

**Interfaces:**
- Produces:
  - `pub enum Principal { User, Agent(String), Client(String), Plugin(String) }` with `fn key(&self) -> String` (`user`, `agent:<id>`, `client:<id>`, `plugin:<id>`)
  - `pub enum Decision { Allow, Deny, NeedsApproval }`
  - Table `grants(principal TEXT, scope_pattern TEXT, PRIMARY KEY(principal, scope_pattern))`
  - `Policy::new(conn: Connection)`; `grant(&self, p: &Principal, pattern: &str)`; `revoke(..)`; `check(&self, p: &Principal, scope: &str) -> Decision`; `check_and_audit(&self, p, scope, action: &str) -> Decision` (appends `audit_logs` row: actor = principal key, action, data = `{"scope", "decision"}`)
  - Rules: `User` → Allow; scope segments split on `:`; pattern segment `*` matches one segment, trailing `**` matches the rest; a matching grant → Allow, except scopes whose last segment is `delete` → NeedsApproval for non-users; no matching grant → Deny
  - Gateway: client sees only projects with `project:<id>:read`; claim/submit require `project:<id>:handoff`; denial message `Permission denied: <scope>`; `acs-studio-dev setup` grants both scopes for the probe project

- [ ] **Step 1: Tests** — `user_is_always_allowed`; `default_is_deny`; `star_matches_one_segment_double_star_matches_rest`; `delete_needs_approval_even_with_grant`; `revoke_removes_access`; `every_check_is_audited`; (Review Focus 5) bridge: `client_without_grant_sees_no_projects_and_cannot_claim` (`project_list` → `[]`, `handoff_claim_task` → error containing `Permission denied`); existing bridge tests keep passing with grants.
- [ ] **Step 2: Run** `cargo test -p policy -p mcp-bridge -p mcp-gateway` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(policy): capability grants, approvals for deletes, audit log; enforce in MCP gateway`

---

### Task 7: Pack/Unpack completion

**Files:**
- Modify: `crates/project/src/{pack.rs, package.rs}`
- Test: `crates/project/tests/pack.rs`, `crates/project/tests/lineage.rs`

**Interfaces:**
- Produces: `unpack_as_copy(pack_file: &Path, projects_root: &Path) -> Result<UnpackOutcome /* Imported */, PackError>` — new project id (in `project.json` and `project_meta`), name gets ` (2)`-style suffix by `target_dir`; `safe_name` also maps Windows reserved names (`CON PRN AUX NUL COM1–COM9 LPT1–LPT9`, case-insensitive, with or without extension) to `<name>_` and strips trailing dots/spaces.
- Behaviour fixes: Replace keeps the local package locked until both renames finish; if the second rename fails, the backup is renamed back and the error returned.

- [ ] **Step 1: Tests** — `diverged_pack_can_be_kept_as_a_copy` (both copies exist, different ids, both open); `reserved_windows_names_are_made_safe` (`CON` → `CON_`, `aux.txt` → `aux.txt_`, `ชื่อ.` → `ชื่อ`); `replace_restores_backup_when_second_rename_fails` (simulate by making the staging dir disappear before swap via a test hook `PACK_TEST_FAIL_SWAP` env var read only under `cfg(test)`/feature `test-hooks`).
- [ ] **Step 2: Run** `cargo test -p project` · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** · PASS
- [ ] **Step 5: Commit** `feat(project): keep-both import for diverged packs; safer replace and names`

---

### Task 8: AppCore facade + Tauri commands + app shell UI (Thai/English)

**Files:**
- Create: `crates/core-app/src/app.rs` (AppCore), `apps/desktop/src-tauri/src/commands.rs`, `apps/desktop/src/{i18n/th.json, i18n/en.json, i18n/index.ts, api.ts}`, `apps/desktop/src/components/{TopBar.tsx, ProjectHome.tsx, AssetBrowser.tsx, Preview.tsx, JobsPanel.tsx}`
- Modify: `apps/desktop/src-tauri/src/main.rs`, `apps/desktop/src/App.tsx`, `apps/desktop/src-tauri/{Cargo.toml, tauri.conf.json, capabilities/default.json}` (plugin-dialog, asset protocol)
- Test: `crates/core-app/tests/app_core.rs`, `apps/desktop/src/components/*.test.tsx`, `apps/desktop/scripts/smoke.sh` (extended)

**Interfaces:**
- Consumes: Tasks 1–7
- Produces:
  - `AppCore::start(paths: AppPaths) -> Result<AppCore, CoreError>` (ensures dirs, inits logging, opens app.db, restores session); methods mirror commands below; `AppCore::shutdown(&self)` saves session and closes projects
  - Tauri commands (JSON in/out, errors as `{ code: string, message: string }`, message in the UI language): `app_info() -> {version, language, projects_root}`, `set_language(lang)`, `project_create(name, parent?)`, `project_open(dir)`, `project_close(id)`, `projects_open()`, `projects_recent()`, `asset_import(project_id, paths, mode)`, `assets_list(project_id)`, `asset_thumbnail(project_id, asset_id) -> path`, `project_pack(project_id, out_dir)`, `project_unpack(file, keep_copy: bool)`, `worker_status()`
  - Asset protocol: scope is granted at runtime to each opened project dir and to `paths.cache_dir` only
  - UI (Spec §14 layout): TopBar (project tabs + language switch), left Sidebar (Projects | Assets), main area Preview (`<video>`/`<img>` of the selected asset via `convertFileSrc`), bottom JobsPanel (worker status); ProjectHome with New / Open / Recent (missing shown greyed with "ไม่พบโฟลเดอร์"); default language Thai

- [ ] **Step 1: Rust tests (`app_core.rs`)** — `create_import_list_close_reopen_flow` (create project, import generated mp4, list shows metadata + thumbnail path in cache dir, shutdown, start again restores session and the asset is listed); `errors_carry_localized_messages` (open a non-project dir → code `not_a_project`, message Thai by default, English after `set_language("en")`).
- [ ] **Step 2: UI tests (Vitest + Testing Library, `invoke` mocked)** — `TopBar` switches language and calls `set_language`; `ProjectHome` shows recent projects and marks missing ones; `AssetBrowser` renders a card per asset with duration `0:02` and resolution `640×360`; an import error shows the localized message.
- [ ] **Step 3: Run** `cargo test -p core-app --test app_core && pnpm -C apps/desktop test` · FAIL
- [ ] **Step 4: Implement**
- [ ] **Step 5: Run** · PASS
- [ ] **Step 6: Windowed check** — build, run under Xvfb, create a project + import a generated clip through the real commands (debug env `ACS_E2E_SCRIPT=1` runs a scripted flow), screenshot the window, look at it (tabs, asset card with thumbnail, preview frame, Thai labels)
- [ ] **Step 7: Commit** `feat(desktop): app shell with projects, assets, preview and Thai/English UI`

---

### Task 9: Deferred M0 review minors

**Files:** `crates/core-app/src/supervisor.rs`, `crates/ipc/src/address.rs`, `crates/mcp-gateway/src/store.rs`, `crates/subtitles/src/lib.rs`, `crates/render/src/encoder.rs`, `python/ai-worker/{pyproject.toml, src/ai_worker/services/tts/edge.py}` and their tests

- [ ] **Step 1: Tests, one per item** — `backoff_resets_after_a_healthy_minute` (restart counter back to 0 after the worker ran ≥ 60 s; test uses an injectable healthy threshold); `shutdown_interrupts_spawn_failure_backoff`; `unix_socket_is_never_world_accessible` (umask set before bind; stat right after bind is 0600); `claim_and_submit_are_idempotent_for_the_same_client`; `ass_text_cannot_inject_backslash_codes_or_new_events` (`\N`, `\h`, newline in word text are neutralized); `srt_vtt_neutralize_arrow_and_blank_lines`; `filter_path_escapes_equals_sign` (`/a=b.ass` renders in real ffmpeg); `edge_bad_voice_is_invalid_input` (ValueError → `TtsInvalidInput`; `NoAudioReceived` on first attempt with a voice not in the list → InvalidInput, no retry); `live_tests_are_deselected_by_default` (pytest `addopts = "-m 'not live'"`).
- [ ] **Step 2: Run** · FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run** `cargo test --workspace && (cd python/ai-worker && uv run pytest)` · PASS
- [ ] **Step 5: Commit** `fix: M0 review minors (backoff reset, socket perms, idempotent claim, subtitle/filter escaping, TTS errors)`

---

### Task 10: Windows kit + CI for M1

**Files:** `.github/workflows/windows-kit.yml`, `tools/m0-kit/*` → `tools/test-kit/*` (rename), `docs/m1-windows-testing.md`

- [ ] **Step 1:** Kit self-check also runs the crash-recovery test binary on Windows and the scripted UI flow (`ACS_E2E_SCRIPT=1`) with a screenshot uploaded as an artifact.
- [ ] **Step 2:** `START-HERE.txt` gains an M1 checklist: create project (Thai name) → import a phone video → preview plays → close → kill from Task Manager while importing → reopen; pack → unpack on the other machine; keep-both.
- [ ] **Step 3:** Push; CI green on Linux + Windows; kit artifact built; read the self-check output and screenshot.
- [ ] **Step 4: Commit** `ci: M1 test kit`
