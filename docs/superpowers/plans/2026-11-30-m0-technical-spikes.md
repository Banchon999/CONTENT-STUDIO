# M0 — Technical Spikes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ลดความเสี่ยงทางเทคนิคก่อนเขียนโค้ด Production โดยพิสูจน์ด้วยตัวเลขจริงบนเครื่องของผู้ใช้ทั้ง 2 เครื่อง แล้วสรุปเป็น ADR-001 ถึง ADR-006 (และ ADR-017, 019, 025, 026)

**Architecture:** แบ่งงานเป็น 2 ชนิด — (1) **Foundation Spikes** (Task 1–5, 7–8) เขียนไว้ในตำแหน่งจริงของ Repo ตาม §16 พร้อม Test เพราะจะกลายเป็นฐานของ M1 และ (2) **Throwaway Spikes** (Task 6 bench, 9 bake-off, 10, 11) อยู่ใต้ `spikes/` ใช้วัดผลแล้วทิ้งได้ ผลการวัดทุกชิ้นบันทึกใน `spikes/results/<task>.md` เพื่อใช้เป็น Evidence ของ ADR (Task 12)

**Tech Stack:** Rust (stable), Tauri 2, React + TypeScript, Python 3.12 + uv, SQLite (rusqlite, FTS5), FFmpeg Full Build, ICU4X `icu_segmenter`, `interprocess` (local sockets), `rmcp` (Rust MCP SDK), `edge-tts`, whisper.cpp / faster-whisper

**Spec:** `docs/architecture/technical-architecture.md` (v2.5)

## Global Constraints

- Target: Windows 10/11 x64, ใช้ส่วนตัว; เครื่อง **G** = มี NVIDIA, เครื่อง **C** = Intel ไม่มี NVIDIA
- Rust Core เป็นผู้เขียน `app.db` / `project.db` เพียงผู้เดียว; Python Worker ห้ามเขียน DB ทั้งสอง
- เวลาภายในเป็น Integer Ticks: `TICKS_PER_SECOND = 705_600_000` (flicks); ห้ามใช้ float seconds เป็น Source of Truth
- Primary Key เป็น ULID; Timestamp เป็น UTC ISO-8601
- Contract: JSON Schema ใน `packages/contracts/` เป็นต้นฉบับเดียว; ห้าม `additionalProperties: true` ใน Contract ที่ข้าม Boundary; ห้ามเขียน Type ของ Contract ด้วยมือ
- IPC: Named Pipe (Windows) ตั้ง ACL เฉพาะ User ปัจจุบัน; Token ส่งทาง stdin ห้ามอยู่ใน Command-line
- ไม่เปิด Public Port; HTTP (ถ้ามี) bind `127.0.0.1` + Token + ตรวจ `Origin`
- Secrets ห้ามอยู่ใน DB, Log, Project File
- Path ทุกที่ต้องรองรับชื่อไฟล์ภาษาไทยและ Path ยาวกว่า 260 ตัวอักษร
- FFmpeg: Full Build (GPL) และ Pin เวอร์ชัน
- ทุก Spike บันทึกผลใน `spikes/results/<name>.md` ด้วยรูปแบบ: เครื่อง (G/C + สเปก), เวอร์ชันซอฟต์แวร์, วิธีวัด, ตัวเลข, ผ่าน/ไม่ผ่าน

## Where Each Task Runs

| Task | Cloud/Linux (เขียนโค้ด + Unit Test) | ต้องใช้เครื่อง Windows ของผู้ใช้ |
|---|---|---|
| 1 Contracts | ✅ ทั้งหมด | — |
| 2 Timeline Model | ✅ ทั้งหมด | — |
| 3 Storage + Pack | ✅ Logic + Test | Perf 2 GB, Path ยาว/ไทยบน NTFS |
| 4 IPC + Tauri Shell | ✅ Logic + Test (Unix socket) | Named Pipe ACL, Startup Time (G, C) |
| 5 MCP Bridge | ✅ Bridge + Integration Test | Probe กับ Claude Code / Desktop / OpenCode |
| 6 FFmpeg + Encoder | ✅ Parser + Selector | Encoder จริง + Benchmark (G, C) |
| 7 Thai Text + FTS | ✅ ทั้งหมด | — |
| 8 Thai Subtitles | ✅ ASS/SRT + Render | ตรวจด้วยตาบน Windows |
| 9 TTS | ✅ Adapter + Test | ฟังเสียงให้คะแนน (ผู้ใช้) |
| 10 STT | — | ✅ ทั้งหมด (G, C) + ผู้ใช้ทำ Label |
| 11 Preview | — | ✅ ทั้งหมด (G, C) |
| 12 ADRs | ✅ | — |

## Dependency Order

```text
T1 ─┬─► T2 ─────────────────────────────┐
    ├─► T3 ─► T5 ◄─ T4 ◄─ T1            │
    └─► T4                               │
T7 ─► T8 ◄─ T6 ─► T11                    ├─► T12
T9 ─► T10                                │
(T3, T5, T6, T8, T9, T10, T11) ──────────┘
```

ทำคู่ขนานได้: {T1→T2, T3, T4→T5}, {T7→T8}, {T6→T11}, {T9→T10}

## Review Focus

1. **ชื่อไฟล์ภาษาไทย + Path > 260 ตัวอักษร** — Pack/Unpack และ Argument ของ FFmpeg ต้องไม่พัง (Test อยู่ใน Task 3 และ Task 6)
2. **Process ตาย/ไฟฟ้าดับกลางงาน** — Pack ที่เขียนไม่เสร็จต้องไม่ถูกมองว่าเป็น Pack ที่ใช้ได้; Job ที่ Worker ตายระหว่างถือ Lease ต้องกลับเข้าคิว (Test ใน Task 3 และ Task 4)
3. **Edge TTS ใช้ไม่ได้/ถูกบล็อก** — ต้องได้ Error ที่แยกออกจาก "เครดิตหมด" และ "เน็ตหลุดชั่วคราว" (Test ใน Task 9)
4. **ข้อความไทยปนอังกฤษ ตัวเลข และไม้ยมก** — การตัดคำ ตัดบรรทัด และ Normalize ต้องไม่ทำคำขาด (Test ใน Task 7 และ Task 9)
5. **Studio ไม่ได้เปิดอยู่ตอน AI Client เรียก MCP** — ต้องได้ข้อความที่อ่านเข้าใจได้ ไม่ใช่ Timeout (Test ใน Task 5)

---

### Task 1: Monorepo Scaffold + Contract Codegen (→ ADR-005)

ขนาด: M

**Files:**
- Create: `Cargo.toml` (workspace), `package.json` (pnpm workspace), `python/ai-worker/pyproject.toml` (uv)
- Create: `packages/contracts/schemas/common/ulid.schema.json`
- Create: `packages/contracts/schemas/handoff/handoff_task.schema.json` (ตาม §5.3 v1.1 ทุก Field และ Enum ใน §5.3–5.4)
- Create: `packages/contracts/schemas/timeline/edit_operation.schema.json` (ตาม Task 2 `EditOp`)
- Create: `packages/contracts/fixtures/handoff_task.valid.json`, `handoff_task.invalid_status.json` (ใช้ `"status": "ready"` ซึ่งเป็นค่าผิดจาก v2.0)
- Create: `scripts/codegen.mjs`, `scripts/lint-schemas.mjs`
- Generated: `crates/contracts/src/generated/`, `python/ai-worker/src/ai_worker/contracts/`, `apps/desktop/src/generated/`
- Create: `.github/workflows/ci.yml` (jobs: `contracts-drift`, `rust`, `python`, `ts`)
- Test: `crates/contracts/tests/fixtures.rs`, `python/ai-worker/tests/test_contracts.py`, `apps/desktop/src/generated/contracts.test.ts`

**Interfaces:**
- Produces: Rust `contracts::HandoffTask`, `contracts::EditOp`; Python `ai_worker.contracts.HandoffTask`; TS `HandoffTask`, `EditOp` — ทั้งหมด generate จาก Schema
- Produces: คำสั่ง `pnpm codegen` (รัน `scripts/codegen.mjs`: typify → Rust, datamodel-code-generator → pydantic v2, json-schema-to-typescript → TS)

- [ ] **Step 1: เขียน Test ทั้ง 3 ภาษา** — แต่ละภาษา: parse `handoff_task.valid.json` สำเร็จและ serialize กลับได้ JSON ที่เท่ากันเชิงความหมาย; parse `handoff_task.invalid_status.json` ต้อง **ล้มเหลว**
- [ ] **Step 2: รัน Test ให้เห็นว่า Fail** — Run: `cargo test -p contracts && uv run pytest python/ai-worker/tests/test_contracts.py && pnpm -C apps/desktop vitest run` · Expected: FAIL (ยังไม่มี Type)
- [ ] **Step 3: เขียน Schema + `scripts/codegen.mjs` แล้วรัน `pnpm codegen`**
- [ ] **Step 4: รัน Test ทั้ง 3 ภาษา** · Expected: PASS
- [ ] **Step 5: เขียน `scripts/lint-schemas.mjs`** — Fail ถ้าพบ `additionalProperties: true` หรือ Object ที่ไม่ประกาศ `additionalProperties: false`; Test: ใส่ Schema ตัวอย่างที่ผิดใน `scripts/__fixtures__/bad.schema.json` แล้ว `node scripts/lint-schemas.mjs scripts/__fixtures__` ต้อง exit 1
- [ ] **Step 6: CI job `contracts-drift`** — รัน `pnpm codegen && git diff --exit-code`; ตรวจโดยแก้ Schema โดยไม่ regen ใน branch ทดลองแล้ว CI ต้องแดง
- [ ] **Step 7: Commit** — `git commit -m "feat(contracts): single-source JSON Schema with codegen for Rust/Python/TS"`

---

### Task 2: Timeline Time Model + EditOperation (→ ADR-003)

ขนาด: M

**Files:**
- Create: `crates/timeline/src/time.rs`, `src/model.rs`, `src/ops.rs`, `src/lib.rs`
- Test: `crates/timeline/tests/time.rs`, `tests/ops_props.rs` (proptest)

**Interfaces:**
- Consumes: `contracts::EditOp` (Task 1) — `ops.rs` แปลงระหว่าง Contract กับ Type ภายใน
- Produces:
  - `pub struct Ticks(pub i64)`, `pub const TICKS_PER_SECOND: i64 = 705_600_000`
  - `pub struct FrameRate { pub num: u32, pub den: u32 }`
  - `Ticks::from_frames(frames: i64, rate: FrameRate) -> Ticks`, `Ticks::from_samples(samples: i64, sample_rate: u32) -> Ticks`, `Ticks::snap_to_frame(self, rate: FrameRate) -> Ticks` (ปัดลง)
  - `pub enum EditOp { InsertClip{..}, TrimClip{clip_id, in_ticks, out_ticks}, SplitClip{clip_id, at: Ticks}, MoveClip{clip_id, track_id, start: Ticks}, RemoveClip{clip_id} }`
  - `pub struct EditGroup { pub ops: Vec<EditOp> }`
  - `Timeline::apply_group(&mut self, group: &EditGroup, base_revision: u64) -> Result<u64 /*new revision*/, EditError>` — ทั้ง Group สำเร็จหรือไม่มีอะไรเปลี่ยนเลย
  - `Timeline::undo(&mut self) -> Result<u64, EditError>`
  - `pub enum EditError { RevisionMismatch{expected: u64, actual: u64}, ClipNotFound(ClipId), Overlap{track_id, at: Ticks}, InvalidRange }`
  - `Clip` มี `scene_id: Option<SceneId>`

- [ ] **Step 1: เขียน Test เวลา**

```rust
assert_eq!(Ticks::from_frames(1, FrameRate{num:24, den:1}).0, 29_400_000);
assert_eq!(Ticks::from_frames(1, FrameRate{num:30000, den:1001}).0, 23_543_520);
assert_eq!(Ticks::from_frames(1, FrameRate{num:24000, den:1001}).0, 29_429_400);
assert_eq!(Ticks::from_samples(1, 48_000).0, 14_700);
assert_eq!(Ticks::from_samples(1, 44_100).0, 16_000);
```

- [ ] **Step 2: เขียน Property Test** (`ops_props.rs`): (a) `apply_group` แล้ว `undo` ได้ Timeline เท่าเดิมทุกประการ (b) หลังลำดับ Op ที่สำเร็จใด ๆ ไม่มี Clip ซ้อนกันใน Track เดียว (c) `SplitClip` รักษาความยาวรวม (d) Group ที่ Op ตัวที่ 2 ล้มเหลว → Timeline และ revision ไม่เปลี่ยน (e) `base_revision` ไม่ตรง → `RevisionMismatch`
- [ ] **Step 3: รัน `cargo test -p timeline`** · Expected: FAIL
- [ ] **Step 4: Implement ตาม Interfaces** — Inverse ของแต่ละ Op เก็บไว้ใน Undo Stack ต่อ Group
- [ ] **Step 5: รัน `cargo test -p timeline`** · Expected: PASS (proptest 1,000 cases)
- [ ] **Step 6: Commit** — `git commit -m "feat(timeline): flicks time model and reversible edit operations"`

---

### Task 3: Storage + Project Package + Pack/Unpack (→ ADR-002, ADR-025)

ขนาด: L

**Files:**
- Create: `crates/storage/src/{app_db.rs, project_db.rs, migrations.rs}`
- Create: `migrations/app/0001_init.sql`, `migrations/project/0001_init.sql` (ตาราง Core ตาม §7.2 ที่ M0 ใช้: `project_meta`, `project_revisions`, `assets`, `handoff_tasks`, `handoff_events`, `jobs`, `job_attempts`, `schema_migrations`)
- Create: `crates/project/src/{package.rs, pack.rs, lineage.rs}`
- Test: `crates/project/tests/{package.rs, pack.rs, lineage.rs}`, `crates/project/tests/pack_perf.rs` (`#[ignore]`)

**Interfaces:**
- Produces:
  - `ProjectPackage::create(parent: &Path, name: &str) -> Result<ProjectPackage>` → สร้าง `<name>.acsproj/` ตาม §4.2
  - `ProjectPackage::open(dir: &Path) -> Result<ProjectPackage>` — สร้าง `project.lock`; ถ้ามี Lock ที่ยังมีชีวิต → `Err(ProjectError::Locked)`
  - `ProjectPackage::close(self) -> Result<()>` — `PRAGMA wal_checkpoint(TRUNCATE)` แล้ว `journal_mode=DELETE`; หลังปิดต้องไม่มีไฟล์ `-wal`/`-shm`
  - `pack(project_dir: &Path, out_dir: &Path, opts: &PackOptions) -> Result<PackManifest>`
  - `pub struct PackOptions { pub collect_external: bool, pub include_snapshots: bool, pub exclude_global_assets: bool }`
  - `unpack(pack_file: &Path, projects_root: &Path) -> Result<UnpackOutcome>`
  - `pub enum UnpackOutcome { Imported{path}, Replaced{path, backup: PathBuf}, Diverged{local_revision: u64, pack_revision: u64} }`
  - `pub enum PackError { HashMismatch{path: String}, Truncated, UnsupportedSchema{found: u32}, Io(..) }`
  - ชื่อไฟล์ Pack: `{name}_rev{revision}_{machine}_{yyyy-mm-dd}.acspack`
- กฎ Lineage (ใน `project_meta`): `revision`, `last_sync_revision`
  - ตอน Pack: เขียน `revision` และ `parent_sync_revision = last_sync_revision` ลง Manifest แล้วตั้ง `last_sync_revision = revision`
  - ตอน Unpack ทับ Project ที่มีอยู่: ถ้า `local.revision == local.last_sync_revision` → `Replaced`; ไม่งั้น → `Diverged` (ไม่ Merge)

- [ ] **Step 1: เขียน Test** (`pack.rs`, `lineage.rs`):
  - create → close → pack → unpack ลงโฟลเดอร์ว่าง → `Imported` และ SHA-256 ทุกไฟล์ตรง Manifest
  - Archive ไม่มี `cache/`, ไม่มีไฟล์ `-wal`/`-shm`, ไม่มี Secret
  - แก้ 1 byte ใน Pack → `Err(PackError::HashMismatch{..})`; ตัดไฟล์ครึ่งหนึ่ง → `Err(PackError::Truncated)`
  - (Review Focus 1) Asset ชื่อ `ฉากที่ 1 เสียงพากย์.wav` และ Path รวม > 260 ตัวอักษร Pack/Unpack ได้ครบ
  - (Review Focus 2) Pack ถูกเขียนเป็น `*.acspack.partial` แล้ว rename; ไฟล์ `.partial` ที่ค้างอยู่ `unpack` ต้องปฏิเสธ
  - Lineage 3 กรณี: ไม่มีของเดิม → `Imported`; ของเดิมไม่ได้แก้ → `Replaced` และมี backup; ของเดิมแก้แล้ว → `Diverged`
  - เปิด Project เดียวกัน 2 ครั้ง → ครั้งที่ 2 `Err(ProjectError::Locked)`
- [ ] **Step 2: รัน `cargo test -p project`** · Expected: FAIL
- [ ] **Step 3: Implement** — Zip ด้วย `zip` crate (Deflate สำหรับ DB/ข้อความ, Stored สำหรับไฟล์สื่อที่บีบอัดแล้ว); Path บน Windows ใช้ `\\?\` prefix ผ่าน `dunce`/`std::path` ให้รองรับ Path ยาว
- [ ] **Step 4: รัน `cargo test -p project`** · Expected: PASS
- [ ] **Step 5: Perf บน Windows (G และ C)** — Run: `cargo test -p project --release -- --ignored pack_perf` (สร้าง Project ขนาด 2 GB) · Expected: Pack ≤ 60 s และ Unpack ≤ 60 s; บันทึกใน `spikes/results/pack.md`
- [ ] **Step 6: Commit** — `git commit -m "feat(project): project package, pack/unpack with lineage and integrity checks"`

---

### Task 4: Process Model + IPC + Tauri Shell (→ ADR-001, ADR-006)

ขนาด: L

**Files:**
- Create: `crates/ipc/src/{transport.rs, framing.rs, auth.rs}` — `interprocess` local socket (Named Pipe บน Windows, Unix socket บน Linux), Framing = 4-byte LE length + JSON-RPC 2.0
- Create: `crates/queue/src/lib.rs` — คิว Job บน SQLite (ตาราง `jobs`, `job_attempts` จาก Task 3)
- Create: `crates/core-app/src/supervisor.rs`
- Create: `python/ai-worker/src/ai_worker/rpc/{client.py, lease_loop.py}`, `python/ai-worker/src/ai_worker/__main__.py`
- Create: `apps/desktop/` (Tauri 2 + React ขั้นต่ำ: หน้าเดียวแสดง `worker: starting | ready | crashed`)
- Test: `crates/ipc/tests/auth.rs`, `crates/queue/tests/lease.rs`, `crates/core-app/tests/supervisor.rs`, `python/ai-worker/tests/test_rpc.py`

**Interfaces:**
- Consumes: Schema ของ RPC Messages จาก Task 1 (เพิ่ม `packages/contracts/schemas/rpc/{hello,lease,complete}.schema.json`)
- Produces:
  - Handshake: Rust สร้าง Token สุ่ม 32 bytes → spawn Python → เขียน Token บรรทัดแรกของ stdin → Python ส่ง `{"method":"hello","params":{"token":"…","contract_version":"1.0"}}` ภายใน 5 s; Token ผิดหรือ Version ไม่ตรง → ตัดการเชื่อมต่อ
  - `Queue::lease(&self, pool: &str, worker_id: &str, lease_secs: u32) -> Result<Option<Job>>`, `Queue::heartbeat(&self, job_id) -> Result<()>`, `Queue::complete(&self, job_id, result: serde_json::Value) -> Result<()>`, `Queue::fail(&self, job_id, error: JobError) -> Result<()>`, `Queue::reap_expired(&self) -> Result<u32>`
  - Supervisor restart backoff: 1 s, 2 s, 4 s, … สูงสุด 30 s
  - Python **ไม่ import sqlite3** ในแพ็กเกจ `ai_worker` (เช็กใน Test)

- [ ] **Step 1: เขียน Test**
  - `auth.rs`: Token ผิด → ถูกตัด; `contract_version` ไม่ตรง → ถูกตัด; ไม่ส่ง hello ภายใน 5 s → ถูกตัด
  - `lease.rs`: Lease แล้วไม่ heartbeat เกิน `lease_secs` → `reap_expired` คืน Job เข้าคิว (attempt + 1); `complete` บน Job ที่ Lease หมดแล้ว → Error
  - `supervisor.rs` (Review Focus 2): kill Python ระหว่างถือ Job → Supervisor restart ตาม Backoff และ Job ถูกประมวลผลจนเสร็จ 1 ครั้ง
  - Token ไม่อยู่ใน Command-line ของ Process ลูก (Linux: อ่าน `/proc/<pid>/cmdline`; Windows: `Get-CimInstance Win32_Process` — ทำใน Step 5)
  - `test_rpc.py`: Lease loop รับ Job แบบ `echo` แล้ว complete; ตรวจว่า `sqlite3` ไม่อยู่ใน `sys.modules` หลัง import `ai_worker`
- [ ] **Step 2: รัน `cargo test -p ipc -p queue -p core-app && uv run pytest python/ai-worker`** · Expected: FAIL
- [ ] **Step 3: Implement ตาม Interfaces** — บน Windows สร้าง Pipe พร้อม Security Descriptor ที่อนุญาตเฉพาะ SID ของ User ปัจจุบัน
- [ ] **Step 4: รัน Test ชุดเดิม** · Expected: PASS
- [ ] **Step 5: ตรวจบน Windows (G และ C)** — (a) Token ไม่อยู่ใน CommandLine (b) ใช้ User อื่นบนเครื่องเดียวกันเชื่อม Pipe ไม่ได้ (c) วัด Cold Startup ของ Tauri Shell จนกดได้ ≤ 3 s และ Python Worker ready ≤ 5 s (วัด 10 ครั้ง ใช้ค่า P95) · บันทึก `spikes/results/ipc-startup.md`
- [ ] **Step 6: Commit** — `git commit -m "feat(core): supervised python worker over authenticated local IPC with leased job queue"`

---

### Task 5: MCP Bridge + Capability Probe (→ ข้อมูลให้ ADR-012, ADR-013)

ขนาด: M

**Files:**
- Create: `crates/mcp-bridge/src/main.rs` (binary `acs-mcp`, ใช้ `rmcp` ฝั่ง Server แบบ STDIO)
- Create: `crates/mcp-gateway/src/{tools.rs, clients.rs}` (ฝั่ง Studio รับคำขอจาก Bridge ผ่าน IPC ของ Task 4)
- Create: `spikes/mcp-probe/PROBE.md` (Checklist + ข้อความสั่งงานที่ใช้ใน Client แต่ละตัว), `spikes/mcp-probe/sample_task.json`
- Test: `crates/mcp-bridge/tests/bridge.rs`

**Interfaces:**
- Consumes: `transport` + Handshake จาก Task 4; ตาราง `handoff_tasks` จาก Task 3; `contracts::HandoffTask` จาก Task 1
- Produces Tools (ขอบเขต M0): `project.list`, `handoff.list_assigned_tasks`, `handoff.get_task`, `handoff.claim_task`, `handoff.submit_result`, `skill.list`
- Bridge อ่าน Client Token จาก Environment Variable `ACS_CLIENT_TOKEN` (ตั้งใน Config ของ Client)
- ข้อความที่ Pin ไว้ (ห้ามเปลี่ยนคำ):
  - Studio ไม่ได้เปิด: `AI Content Studio is not running. Open the app and try again.`
  - Token ไม่ถูกต้อง: `This client is not registered with AI Content Studio.`
- `initialize` และ `tools/list` ต้องสำเร็จเสมอแม้ Studio ไม่ได้เปิด (Client จะได้เห็นว่า Server มีอยู่) — เฉพาะ `tools/call` ที่คืน Error

- [ ] **Step 1: เขียน Integration Test** (`bridge.rs` ใช้ `rmcp` Client spawn `acs-mcp`):
  - (Review Focus 5) Studio ไม่ได้เปิด → `initialize` OK, `tools/list` มี 6 Tools, `tools/call project.list` → Error ข้อความตรงตามที่ Pin
  - Token ผิด → Error ข้อความตรงตามที่ Pin
  - `claim_task` ครั้งที่ 2 บน Task เดิม → Error `AlreadyClaimed`
  - `submit_result` ที่ไม่ผ่าน Schema `script_result` → Task ไม่เปลี่ยนเป็น `submitted`
  - Client เรียก Tool ที่เปลี่ยนสถานะเป็น `completed` ไม่ได้ (ไม่มี Tool นั้น)
- [ ] **Step 2: รัน `cargo test -p mcp-bridge`** · Expected: FAIL
- [ ] **Step 3: Implement Bridge + Gateway**
- [ ] **Step 4: รัน `cargo test -p mcp-bridge`** · Expected: PASS
- [ ] **Step 5: Capability Probe บน Windows** ตาม `PROBE.md` — บันทึกต่อ Client: เวอร์ชัน, Transport, เห็น Tools ไหม, Resources/Prompts, ทำ loop `list → claim → submit` เองหลังสั่งครั้งเดียวได้ไหม, รองรับ SKILL.md ไหม
  - **ต้องผ่าน:** Claude Code และ OpenCode + DeepSeek ทำ loop ครบกับ `sample_task.json` และผลผ่าน Validation
  - **ต้องผ่าน:** Claude Desktop เรียก `handoff.list_assigned_tasks` และ `handoff.get_task` ได้
  - **บันทึกผลอย่างเดียว:** Cursor, Antigravity, ChatGPT Desktop, Grok
  - บันทึก `spikes/results/mcp-probe.md`
- [ ] **Step 6: Commit** — `git commit -m "feat(mcp): stdio bridge with handoff tools and client capability probe"`

---

### Task 6: FFmpeg Capability + Encoder Selection + Render Benchmark (→ ADR-020, ADR-025)

ขนาด: M

**Files:**
- Create: `crates/render/src/{ffmpeg_locate.rs, capability.rs, encoder_select.rs}`
- Create: `crates/render/tests/fixtures/{encoders_g.txt, encoders_c.txt, filters_full.txt}` (ผลจริงจาก `ffmpeg -hide_banner -encoders` / `-filters` บนทั้ง 2 เครื่อง)
- Create: `spikes/render-bench/{make_fixture.ps1, bench.ps1}`
- Test: `crates/render/tests/{capability.rs, encoder_select.rs}`

**Interfaces:**
- Produces:
  - `probe_capabilities(ffmpeg: &Path) -> Result<FfmpegCaps, CapsError>`
  - `pub struct FfmpegCaps { pub version: String, pub encoders: BTreeSet<String>, pub filters: BTreeSet<String>, pub hw: Vec<HwEncoder> }`
  - `pub enum HwEncoder { Nvenc, Qsv, Amf }` — ยืนยันด้วยการ Encode `testsrc` 1 วินาทีจริง ไม่ใช่ดูจากรายชื่อ
  - `select_encoder(caps: &FfmpegCaps, codec: Codec) -> EncoderChoice` — ลำดับ `Nvenc > Qsv > Amf > Software`; Software = `libx264` / `libx265`
  - `CapsError::Missing(Vec<String>)` เมื่อขาด: `libx264`, `subtitles` (libass), `loudnorm`, `ass`

- [ ] **Step 1: เขียน Test** — Parse fixture ทั้ง 3 ไฟล์ได้; Caps ที่ไม่มี Nvenc แต่มี Qsv → `Qsv`; ไม่มี HW เลย → `Software`; Fixture ที่ไม่มี `loudnorm` → `CapsError::Missing(["loudnorm"])`; (Review Focus 1) สร้าง Command สำหรับ Input ชื่อ `C:\งาน\ฉากที่ 1 เสียงพากย์.wav` แล้ว Argument ไม่ถูกแตกคำ
- [ ] **Step 2: รัน `cargo test -p render`** · Expected: FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: รัน `cargo test -p render`** · Expected: PASS
- [ ] **Step 5: Benchmark บน G และ C** — Fixture: 60 s, 1080×1920, 30 fps, ภาพนิ่ง 3 Layer + เสียง 2 Track + ซับ ASS ภาษาไทย; Run: `pwsh spikes/render-bench/bench.ps1` · Expected: G (NVENC) ≤ 45 s, C (QSV) ≤ 90 s; บันทึก `spikes/results/render-bench.md` พร้อม Encoder ที่ระบบเลือกได้จริง
- [ ] **Step 6: Commit** — `git commit -m "feat(render): ffmpeg capability probe and hardware encoder selection"`

---

### Task 7: Thai Segmentation + Line Breaking + FTS5 Search (→ ADR-017)

ขนาด: M

**Files:**
- Create: `crates/thai-text/src/{segment.rs, width.rs, linebreak.rs}`
- Create: `spikes/thai-search/{fetch_corpus.py, queries.json, bench.rs}` (Corpus ดาวน์โหลดด้วยสคริปต์ ไม่ commit)
- Test: `crates/thai-text/tests/{segment.rs, linebreak.rs}`

**Interfaces:**
- Produces:
  - `segment_words(text: &str) -> Vec<&str>` (ICU4X `icu_segmenter` WordSegmenter)
  - `to_fts_text(text: &str) -> String` — คำคั่นด้วยช่องว่าง, เก็บ Token ภาษาอังกฤษและตัวเลขไว้ตามเดิม
  - `display_width(s: &str) -> usize` — สระบน/ล่างและวรรณยุกต์ (Combining) ไม่นับความกว้าง
  - `break_lines(text: &str, max_cols: usize) -> Vec<String>` — ไม่ตัดกลางคำ; คำเดียวที่ยาวเกิน `max_cols` อยู่บรรทัดเดียวของตัวเอง

- [ ] **Step 1: เขียน Test**

```rust
assert_eq!(segment_words("ฉันกินข้าว"), vec!["ฉัน", "กิน", "ข้าว"]);
let t = segment_words("ใช้ AI ทำคลิป TikTok 60 วินาที");
for w in ["AI", "TikTok", "60", "วินาที"] { assert!(t.contains(&w)); }
assert!(segment_words("เด็กๆ เล่น").iter().all(|w| !w.starts_with('ๆ')));
assert_eq!(display_width("ที่"), 1);
assert_eq!(display_width("กิน"), 2);
// break_lines: ทุกบรรทัดต้องประกอบจากคำเต็ม และ display_width ≤ max_cols (ยกเว้นคำเดี่ยวที่ยาวเกิน)
```

  (Review Focus 4) เพิ่มกรณีข้อความปนกัน: `"ราคา 1,250 บาท ลด 50% วันนี้"` — `break_lines(…, 10)` ไม่ตัด `1,250` และ `50%`
- [ ] **Step 2: รัน `cargo test -p thai-text`** · Expected: FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: รัน `cargo test -p thai-text`** · Expected: PASS
- [ ] **Step 5: Search Bench** — Corpus ภาษาไทย ≥ 300 เอกสาร (และชุดขยาย 10,000 เอกสาร), `queries.json` 30 คำค้นพร้อม doc id ที่ถูก; เทียบ 3 แบบ: `unicode61` ตรง ๆ, `trigram`, Pre-segmented (`to_fts_text`) · Expected: วิธีที่เลือกได้ Recall@10 ≥ 0.9 และ P95 < 500 ms ที่ 10,000 เอกสาร; บันทึก `spikes/results/thai-search.md`
- [ ] **Step 6: บันทึกประเด็นให้ ADR-017** — Spec ขัดกันเล็กน้อย: Knowledge Index เป็นของ Python (§2.4) แต่การตัดคำอยู่ใน Rust (§3.3) → เสนอให้ Build crate นี้เป็น Python Wheel ด้วย PyO3 (โค้ดตัดคำชุดเดียว) หรือย้าย Index ไป Rust — ใส่เป็น Alternatives ใน ADR-017
- [ ] **Step 7: Commit** — `git commit -m "feat(thai-text): word segmentation, display width and line breaking"`

---

### Task 8: Thai Subtitles (ASS Karaoke + SRT/VTT) (→ ADR-017)

ขนาด: S

**Files:**
- Create: `crates/subtitles/src/{ass.rs, srt.rs, vtt.rs, style.rs}`
- Create: `crates/subtitles/tests/fixtures/word_timings.json`
- Create: `assets/fonts/` (ฟอนต์ไทย License OFL เช่น Sarabun, Noto Sans Thai)
- Test: `crates/subtitles/tests/{ass.rs, srt.rs}`

**Interfaces:**
- Consumes: `Ticks` (Task 2), `break_lines` (Task 7), `probe_capabilities` (Task 6)
- Produces:
  - `pub struct WordTiming { pub text: String, pub start: Ticks, pub end: Ticks }`
  - `pub struct Cue { pub start: Ticks, pub end: Ticks, pub words: Vec<WordTiming> }`
  - `build_ass(cues: &[Cue], style: &SubtitleStyle, variant: Variant) -> String` — ไฮไลต์คำด้วย `\k` (หน่วย centisecond)
  - `build_srt(cues: &[Cue]) -> String`, `build_vtt(cues: &[Cue]) -> String`
  - ค่าเริ่มต้น `max_cols`: `Variant::Vertical9x16 = 20`, `Variant::Horizontal16x9 = 40` (ปรับได้)

- [ ] **Step 1: เขียน Test** — SRT timestamp ของ 1.25 s เป็น `00:00:01,250`; VTT เป็น `00:00:01.250`; ผลรวม `\k` ของแต่ละ Cue เท่ากับความยาว Cue ±1 cs; ทุกบรรทัดใน ASS มาจาก `break_lines`
- [ ] **Step 2: รัน `cargo test -p subtitles`** · Expected: FAIL
- [ ] **Step 3: Implement**
- [ ] **Step 4: รัน `cargo test -p subtitles`** · Expected: PASS
- [ ] **Step 5: ตรวจด้วยตาบน Windows (G และ C)** — Render เฟรมด้วย FFmpeg + libass จากประโยค `"ปู่ที่น้ำตกญี่ปุ่น ฤๅษี ก็ได้ 60 นาที"`; สระและวรรณยุกต์ซ้อนต้องไม่ลอย/ทับกัน; บันทึกภาพไว้ใน `spikes/results/thai-subtitles/`
- [ ] **Step 6: Commit** — `git commit -m "feat(subtitles): thai karaoke ASS and SRT/VTT export"`

---

### Task 9: TTS Adapter (Edge TTS) + Bake-off (→ ADR-026)

ขนาด: M

**Files:**
- Create: `python/ai-worker/src/ai_worker/services/tts/{base.py, errors.py, edge.py, normalize_th.py, cache_key.py}`
- Create: `spikes/tts-bakeoff/{script_th.txt, run_bakeoff.py, rubric.md}`
- Test: `python/ai-worker/tests/tts/{test_errors.py, test_normalize.py, test_cache_key.py, test_edge_live.py}`

**Interfaces:**
- Produces:
  - `class TtsProvider(Protocol)`: `def capabilities(self) -> TtsCapabilities`, `async def synthesize(self, req: TtsRequest) -> TtsResult`
  - `TtsResult(audio_path: Path, word_timings: list[WordTiming] | None, provider: str, voice: str, params_hash: str)`
  - Errors: `TtsTransientError` (Retry ได้), `TtsQuotaExhausted` (ห้าม Retry — ใช้กับ Credit Exhaustion §4.15.1), `TtsUnavailable` (บริการใช้ไม่ได้/ถูกบล็อก), `TtsInvalidInput`
  - `normalize(text: str, lexicon: dict[str, str]) -> str`
  - `params_hash(text_norm: str, provider: str, voice: str, rate: str, pitch: str) -> str` (sha256 hex)

- [ ] **Step 1: เขียน Test**

```python
assert normalize("มี 60 คน", {}) == "มี หกสิบ คน"
assert normalize("21 101 1,000", {}) == "ยี่สิบเอ็ด หนึ่งร้อยเอ็ด หนึ่งพัน"
assert normalize("ใช้ TikTok", {"TikTok": "ติ๊กต็อก"}) == "ใช้ ติ๊กต็อก"
assert params_hash("ก", "edge", "th-TH-PremwadeeNeural", "+0%", "+0Hz") == params_hash("ก", "edge", "th-TH-PremwadeeNeural", "+0%", "+0Hz")
assert params_hash("ก", "edge", "v1", "+0%", "+0Hz") != params_hash("ก", "edge", "v2", "+0%", "+0Hz")
```

  - (Review Focus 3) `test_errors.py` ด้วย Transport จำลอง: Connection reset / 5xx → `TtsTransientError`; 403 / Handshake ถูกปฏิเสธ → `TtsUnavailable`; 402 / 429 แบบ Quota → `TtsQuotaExhausted`
  - `test_edge_live.py` (marker `live`, ไม่รันใน CI): สังเคราะห์ `script_th.txt` (≈ 60 วินาที) เสร็จ ≤ 20 s; บันทึกว่าได้ `word_timings` หรือไม่
- [ ] **Step 2: รัน `uv run pytest python/ai-worker/tests/tts -m "not live"`** · Expected: FAIL
- [ ] **Step 3: Implement** — `edge.py` ใช้ไลบรารี `edge-tts` ขอ WordBoundary; Concurrency สูงสุด 2 + Exponential Backoff
- [ ] **Step 4: รัน Test ชุดเดิม** · Expected: PASS; แล้วรัน `-m live` หนึ่งครั้งและบันทึกผล
- [ ] **Step 5: Bake-off** — `run_bakeoff.py` สร้างเสียงจาก `script_th.txt` (มีตัวเลข, คำอังกฤษ, ชื่อเฉพาะ, ไม้ยมก, ประโยคยาว) กับ Edge TTS และทุก Provider ที่มี Key ใน Credential Manager (Azure, Google, ElevenLabs, OpenAI, Botnoi, iApp, VAJA) → `spikes/tts-bakeoff/out/<provider>/`; **ผู้ใช้ฟังและให้คะแนนตาม `rubric.md`** (วรรณยุกต์ 1–5, ความเป็นธรรมชาติ 1–5, อ่านตัวเลข/อังกฤษ/ชื่อเฉพาะถูก, มี Word Timing, ราคา)
  - **ผ่าน:** Edge TTS ได้ ≥ 3/5 ทั้งวรรณยุกต์และความเป็นธรรมชาติ และเลือก Provider สำรองได้ 1 ราย
  - บันทึก `spikes/results/tts-bakeoff.md`
- [ ] **Step 6: Commit** — `git commit -m "feat(tts): provider protocol, edge-tts adapter, thai normalization and bake-off"`

---

### Task 10: STT Word Timing Benchmark (→ ADR-019)

ขนาด: M (ต้องใช้ทั้ง 2 เครื่อง + ผู้ใช้ทำ Label)

**Files:**
- Create: `spikes/stt-bench/{run_whispercpp.ps1, run_faster_whisper.py, run_ctc_align.py, align_eval.py}`
- Create: `spikes/stt-bench/refs/{edge_60s.wav, own_voice_60s.wav, *.labels.txt}` (Label จาก Audacity Label Track)

**Interfaces:**
- Consumes: เสียงจาก Task 9 (`edge_60s.wav`) และ `word_timings` ของ Edge (ถ้ามี)
- Produces: `align_eval.py <labels.txt> <hyp.json> → {"within_150ms": float, "cer": float}`

- [ ] **Step 1: เขียน Test ของ `align_eval.py`** — Hypothesis เท่ากับ Label → `within_150ms == 1.0`, `cer == 0.0`; เลื่อนทุกคำ 200 ms → `within_150ms == 0.0`
- [ ] **Step 2: รัน `uv run pytest spikes/stt-bench`** · Expected: FAIL แล้ว Implement จน PASS
- [ ] **Step 3: ผู้ใช้ทำ Label** ขอบคำของคลิป 60 วินาที 2 ไฟล์
- [ ] **Step 4: รันผู้สมัคร**
  - เครื่อง G: whisper.cpp (CUDA, large-v3-turbo), faster-whisper (CUDA), CTC Forced Alignment (โมเดล wav2vec2 ภาษาไทย)
  - เครื่อง C: whisper.cpp (CPU และ Backend Intel iGPU ถ้า Build ได้ — OpenVINO/Vulkan), faster-whisper (CPU int8) ขนาด small/medium/turbo
  - เทียบ Word Timing จาก Edge TTS กับ Label ด้วย
- [ ] **Step 5: เกณฑ์ผ่าน** — G: `within_150ms ≥ 0.90` และเสียง 60 s ใช้เวลา ≤ 15 s; C: `within_150ms ≥ 0.85` และ ≤ 90 s — ถ้า C ไม่ผ่าน ให้บันทึกการตัดสินใจ "เครื่อง C ใช้ Cloud STT"; บันทึก `spikes/results/stt-bench.md` รวมคำตอบว่า "ใช้ Word Timing จาก Edge TTS ได้เลยหรือไม่"
- [ ] **Step 6: Commit** — `git commit -m "spike(stt): thai word-timing benchmark on both machines"`

---

### Task 11: Preview Engine Spike (→ ADR-004)

ขนาด: L (Time-box 5 วันต่อ Option)

**Files:**
- Create: `spikes/preview-a-webcodecs/` (Tauri 2 app: WebCodecs `VideoDecoder` + WebGL2 Compositing, demux ด้วย mp4box.js, เสียงผ่าน WebAudio ใช้นาฬิกาเสียงเป็นหลัก)
- Create: `spikes/preview-b-native/` (Rust decode ผ่าน FFmpeg libs + `wgpu` Compositing แล้วส่งภาพเข้า UI)
- Create: `spikes/preview-common/{make_test_project.ps1, metrics.md}`

**Interfaces:**
- Consumes: Proxy ที่สร้างด้วย Encoder จาก Task 6 (H.264, GOP สั้น, 540×960 และ 960×540)
- Produces: ตัวเลขวัดผลตามรูปแบบเดียวกันทั้ง 2 Option

- [ ] **Step 1: สร้าง Test Project** — 3 Video Tracks + 2 Audio Tracks + Text Overlay 1 ชั้น ทั้ง 16:9 (1080p30) และ 9:16 (1080×1920 30fps)
- [ ] **Step 2: ใส่ Instrumentation ให้ทั้ง 2 Option** — นับ Dropped Frames ระหว่างเล่น 60 s, เวลา Seek 100 จุดสุ่ม (P95), A/V Drift สูงสุด, CPU/GPU %, หน่วยความจำ
- [ ] **Step 3: Option A บน G และ C** (ตรวจด้วยว่า WebView2 บนเครื่อง Intel ใช้ Hardware Decode ได้)
- [ ] **Step 4: Option B บน G และ C**
- [ ] **Step 5: เกณฑ์ผ่าน (ต้องมีอย่างน้อย 1 Option ผ่านทุกข้อบนทั้ง 2 เครื่อง โดยใช้ Proxy)** — Dropped Frames < 1% ทั้ง 16:9 และ 9:16; Scrub to Frame P95 < 150 ms; A/V Drift ≤ 40 ms · ถ้า A และ B ไม่ผ่านทั้งคู่ → ศึกษา Option C (MLT / GStreamer) แบบ Desk Research แล้วนำเสนอผู้ใช้ก่อนทำต่อ
- [ ] **Step 6: บันทึก `spikes/results/preview.md`** พร้อมตารางเทียบ และ Commit — `git commit -m "spike(preview): webcodecs vs native compositing measurements"`

---

### Task 12: ADRs + M0 Exit Review

ขนาด: S

**Files:**
- Create: `docs/adr/template.md` (Context, Decision, Alternatives, Consequences, Implementation Notes, Status, Evidence)
- Create: `docs/adr/ADR-001-process-model.md` … `ADR-006-ipc-transport.md`
- Create: `docs/adr/ADR-017-thai-text.md`, `ADR-019-python-and-local-ml.md`, `ADR-025-hardware-and-pack.md`, `ADR-026-tts-provider.md`
- Modify: `docs/architecture/technical-architecture.md` — ปรับเป้า Performance ด้วยตัวเลขที่วัดได้จริง, แก้ประเด็นที่ Task 7 Step 6 พบ, ใส่สเปกเครื่อง G/C ใน §15

**Interfaces:**
- Consumes: `spikes/results/*.md` ทั้งหมด

- [ ] **Step 1: เขียน ADR แต่ละฉบับ** โดยช่อง Evidence ต้องลิงก์ไปยังไฟล์ผลใน `spikes/results/`
- [ ] **Step 2: M0 Exit Checklist** — ทุกข้อด้านล่างต้องเป็น ✅ หรือมีการตัดสินใจทดแทนที่บันทึกไว้:
  - Contracts codegen + drift check ใน CI (T1)
  - Timeline model ผ่าน property tests (T2)
  - Pack/Unpack ≤ 60 s ที่ 2 GB บน G และ C (T3)
  - Cold start ≤ 3 s, Python ready ≤ 5 s (T4)
  - Claude Code และ OpenCode + DeepSeek ทำ Handoff loop ได้ (T5)
  - Export 60 s 9:16: G ≤ 45 s, C ≤ 90 s (T6)
  - Thai search Recall@10 ≥ 0.9 และ P95 < 500 ms (T7)
  - ซับไทยแสดงถูกต้องบนทั้ง 2 เครื่อง (T8)
  - Edge TTS ≥ 3/5 และมีตัวสำรอง 1 ราย (T9)
  - STT ผ่านเกณฑ์ หรือมีการตัดสินใจใช้ Cloud บนเครื่อง C (T10)
  - Preview อย่างน้อย 1 Option ผ่าน (T11)
- [ ] **Step 3: ให้ผู้ใช้ Review ADR ทั้งหมด** แล้วเปลี่ยน Status เป็น `accepted`
- [ ] **Step 4: Commit** — `git commit -m "docs(adr): record M0 decisions with spike evidence"`
