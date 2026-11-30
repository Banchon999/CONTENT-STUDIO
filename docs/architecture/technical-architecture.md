# AI Content Studio
## Technical Architecture v2.5

**Document Type:** Software Architecture Specification
**Version:** 2.5 (revised from v2.4)
**Target Platform:** Windows 10/11 x64 Desktop
**Usage:** Personal (ผู้ใช้คนเดียว, ไม่แจกจ่าย/ไม่ขาย)
**Architecture:** Local-first, Modular, AI-native
**AI Desktop Integration:** Level 2 — Task Handoff
**Status:** Architecture Baseline — Draft for Review

---

# 0. Change Log

## M0 findings (2026-11-30) — details in `spikes/results/` and `docs/adr/`

| Area | Finding | Effect on this spec |
|---|---|---|
| Thai subtitles | libass 0.17.1 drops stacked marks with Sarabun / Noto Sans Thai (Loma OK) | §4.5: subtitle fonts must pass `check_thai_marks` per machine; ADR-017 |
| Thai search | FTS5 trigram recall 1.0 vs default tokenizer 0.379 | §10.3: trigram primary, segmented column secondary |
| Preview | WebCodecs decode keeps up (0 % dropped decode-only); frames over Tauri IPC too slow (6.7 fps @540×960 on WebKitGTK) | §4.4: Option A lead; confirm on G/C |
| MCP | Tool names must match `^[a-zA-Z0-9_-]{1,64}$` → `handoff_claim_task` etc. (dotted names kept for the gateway) | §6 names are the gateway methods |
| MCP | Clients need the result schema itself → `handoff_get_task` returns `expected_output_schema` | §5.3 |
| Pack | Lineage by sync id per pack; outcomes Imported / Replaced / Diverged / UpToDate | §3.5 |
| HW encode | Encoders listed by FFmpeg are not necessarily usable → verify by a test encode | §3.5 |
| TTS | Edge TTS cannot be tested behind proxies without WebSocket support; TLS errors are "unavailable", not transient | §4.15.1 |

## 0.0 v2.4 → v2.5

| # | การเปลี่ยนแปลง | เหตุผล |
|---|---|---|
| G1 | **ยกเลิก Timeline Interchange** (OTIO / FCPXML / EDL) — ตัดต่อจบในแอปนี้ทั้งหมด เหลือเฉพาะการส่งออกซับไตเติล SRT/VTT | ผู้ใช้แก้คำตอบ: ไม่ใช้โปรแกรมตัดต่ออื่น |
| G2 | เปลี่ยนจาก "งบรายเดือน" เป็น **Cost Policy แบบแจ้งเตือน** (`warn_only` เป็นค่าเริ่มต้น) และเพิ่มการจัดการเมื่อเครดิตหมด | ผู้ใช้ต้องการให้เตือนเมื่อเครดิตหมดแทนการตั้งเพดาน |

## 0.1 v2.3 → v2.4

| # | การเปลี่ยนแปลง | เหตุผล |
|---|---|---|
| F1 | เครื่อง C เป็น Intel → ใช้ Quick Sync เป็น Encoder หลัก | คำตอบข้อ 1 |
| F2 | เปลี่ยนการย้ายงานข้ามเครื่องจาก "โฟลเดอร์ Sync" เป็น **Project Pack / Unpack** (ไฟล์เดียว) พร้อมตรวจงานที่แก้คนละทาง | ผู้ใช้อัปโหลด Google Drive ด้วยมือ |
| F3 | เพิ่มรายชื่อ TTS แบบเสียเงินสำหรับสำรอง ทั้งเจ้าต่างประเทศและเจ้าไทย | คำตอบข้อ 3 |
| F4 | เพิ่ม **Timeline Interchange** (§4.5.1) และเลื่อนมาไว้ M3 | ต้องการ Export ไปโปรแกรมตัดต่ออื่น |

## 0.2 v2.2 → v2.3

| # | การเปลี่ยนแปลง | เหตุผล |
|---|---|---|
| E1 | เพิ่ม **Hardware Profiles** (เครื่องมี NVIDIA / ไม่มี) และกฎการใช้ Project ข้าม 2 เครื่อง (§3.5) | ผู้ใช้มี 2 เครื่อง |
| E2 | ย้าย Cache (Proxy/Thumbnail/Waveform) ออกจาก Project Package ไปเก็บต่อเครื่อง | ไม่ให้ Sync ไฟล์ที่สร้างใหม่ได้ข้ามเครื่อง |
| E3 | เพิ่ม **Output Variants** (9:16 + 16:9 จาก Project เดียว) และ Preset ของ TikTok / Reels / Shorts / YouTube + Batch Export | รองรับทุกแพลตฟอร์ม |
| E4 | เพิ่ม **TTS & Voice** (§4.15.1): Edge TTS เป็นหลัก, หลาย Provider, Fallback, Cache, Thai Text Normalization, Pronunciation Dictionary | เลือก Edge TTS เพราะฟรี |
| E5 | ตัดสินใจ Client: **Claude Code เป็นหลัก** + Claude Desktop, **DeepSeek รันใน OpenCode** | เลือกตัวที่เข้ากันที่สุด |

## 0.3 v2.1 → v2.2

| # | การเปลี่ยนแปลง | เหตุผล |
|---|---|---|
| D1 | กำหนด Primary Use Case: **คลิปสั้น** + **คลิปแนวเล่าเรื่อง** และเพิ่ม Scene Model, Word Timing, Platform Presets | คำตอบ Appendix A ข้อ 1 |
| D2 | ใช้ส่วนตัว → ใช้ FFmpeg Full/GPL Build ได้, ไม่บังคับ Code Signing/Auto-update | คำตอบข้อ 2 |
| D3 | Local ML เป็น **Optional Pack** (เช่น ถอดเสียง); Python Core ไม่มีไลบรารี ML หนัก | คำตอบข้อ 3 |
| D4 | เพิ่ม Target Client Matrix (Claude, Antigravity, Cursor, Grok, ChatGPT, OpenCode, DeepSeek + Harness) และแยก Harness ออกจาก Model | คำตอบข้อ 4 |
| D5 | เพิ่ม **Skill System** (§4.19) — รองรับรูปแบบ SKILL.md, Progressive Loading, แชร์ผ่าน MCP | คำขอเพิ่มเติม |

## 0.4 v2.0 → v2.1

| # | การเปลี่ยนแปลง | เหตุผล |
|---|---|---|
| C1 | กำหนด **Data Ownership** ใหม่: Rust Core เป็น System of Record เพียงผู้เดียว, Python เป็น Stateless Worker ที่เป็นเจ้าของได้เฉพาะ Derived Index | v2.0 ขัดกันเอง: §3.1 บอก Rust เป็นเจ้าของ DB แต่ Queue/Memory/Handoff อยู่ใน Python |
| C2 | แยก Database เป็น `app.db` (Global) + `project.db` (ต่อ Project) | Project ต้องพกพา, Backup, Snapshot และแยกความเสียหายได้ |
| C3 | เพิ่ม **Preview Engine** และ **Timeline Time Model** (Integer Ticks) | v2.0 ไม่มีสถาปัตยกรรม Preview แบบ Real-time และไม่ได้กำหนดหน่วยเวลา |
| C4 | เพิ่ม **MCP Bridge** process สำหรับ STDIO | STDIO MCP Server ถูก Client spawn เอง ไม่ใช่ Studio — ต้องมีตัวเชื่อมกลับเข้า Studio |
| C5 | อธิบาย Handoff ตามความจริงว่า MCP เป็น **Pull-based** | Studio ไม่สามารถ "สั่ง" AI Desktop ให้เริ่มงานเองได้ ต้องมีผู้ใช้เป็นผู้กระตุ้น |
| C6 | แก้ Handoff Contract: เพิ่ม `context_snapshot_id`, `base_revision`, `attempt`, `permission_scope`, `budget`; แก้ `status` ให้ตรงกับ State Machine | Rule 6 ของ v2.0 บังคับ Context Snapshot/Revision แต่ตัวอย่าง Contract ไม่มี |
| C7 | เอา `handoff.complete_task` ออกจาก Client Tools | ขัดกับ Rule 7 — Client ห้ามปิดงานเอง ต้องผ่าน Validation ของ Studio |
| C8 | Workflow เป็น DAG + **Bounded Loop Node** | Review Loop ใน v2.0 เป็น Cycle ซึ่งขัดกับคำว่า DAG |
| C9 | รวม State Model เป็น 3 ชั้น: Workflow Run / Step / Job พร้อม Transition Table | v2.0 มี State 3 ชุดที่ไม่ตรงกันและไม่มี Mapping |
| C10 | Handoff ไม่ใช้ Worker Pool | การรอคนไม่ใช่งานที่ต้องใช้ Worker |
| C11 | เพิ่มการรองรับ **ภาษาไทย** (Full-text Search, Subtitle Rendering) | FTS5 tokenizer ปกติตัดคำไทยไม่ได้ |
| C12 | เพิ่ม Security: Prompt Injection, Data Egress Policy, Local API Hardening, WASM Plugin Sandbox | v2.0 ระบุหลักการแต่ยังไม่มีกลไก |
| C13 | เพิ่ม Distribution: Code Signing, Auto-update, Python Runtime Packaging, FFmpeg Licensing | ยังไม่มีใน v2.0 แต่จำเป็นต่อการส่งมอบบน Windows |
| C14 | Contract: Single Source of Truth (JSON Schema) + Code Generation | v2.0 มี Contract กระจาย 4 ที่ (`crates/contracts`, `shared-types`, `schemas`, `handoff-schemas`) |
| C15 | ปรับ Roadmap: เพิ่ม **M0 Technical Spikes** และ Vertical Slice ก่อนสร้าง NLE เต็มรูปแบบ | ความเสี่ยงสูงสุดอยู่ที่ Preview/Timeline และการพิสูจน์คุณค่า AI ช้าเกินไป |
| C16 | จัดลำดับ ADR ใหม่ รวม ADR ที่ซ้ำ และเพิ่ม ADR ที่ขาด | 22 ADR มีหลายฉบับทับซ้อนกัน |
| C17 | ย้าย Claude Code Multi-Agent Development ไปเป็นเอกสารแยก | เป็น Development Process ไม่ใช่ Product Architecture |

---

# 1. Product Vision

AI Content Studio คือ Desktop Application สำหรับสร้างและจัดการคอนเทนต์โดยมี AI เป็นแกนกลางของระบบ

เป้าหมายไม่ใช่แค่สร้างโปรแกรมตัดต่อวิดีโอที่มี AI ช่วย แต่เป็นแพลตฟอร์มที่รวมเครื่องมือสร้างคอนเทนต์ ระบบ AI หลายค่าย ระบบ Multi-Agent ระบบจัดการความรู้ และระบบส่งต่องานระหว่าง AI Desktop เข้าไว้ใน Workspace เดียว

ผู้ใช้สามารถ:

- ตัดต่อวิดีโอและจัดการ Timeline
- ใช้ AI หลาย Provider และเปลี่ยนโมเดลได้
- ให้ AI หลายตัวทำงานร่วมกันผ่าน Workflow
- เชื่อมต่อ AI Desktop Client ที่รองรับ (เช่น Claude Desktop, ChatGPT Desktop/Codex, Gemini) ตามความสามารถที่ตรวจสอบแล้ว
- ส่งงานจาก AI ตัวหนึ่งไปยังอีกตัวหนึ่ง
- ใช้ AI Services จากผู้ให้บริการภายนอก
- จัดการ Asset ระดับ Global และ Project
- เชื่อมต่อ Obsidian Vault ที่มีอยู่
- ใช้ Internal Knowledge Base
- จัดเก็บ Memory ระยะยาวสำหรับ AI
- เปิดและจัดการหลายโปรเจกต์พร้อมกัน

## 1.1 Primary Use Case (ยืนยันแล้ว)

ผู้ใช้: Creator 1 คน ใช้งานส่วนตัว

| Use Case | รูปแบบ | ลักษณะ |
|---|---|---|
| **A. คลิปสั้น** | 9:16, 15–90 วินาที (TikTok / Reels / Shorts) | Hook แรงใน 3 วินาทีแรก, ตัดเร็ว, ซับไตเติลไฮไลต์ทีละคำ, B-roll/ภาพ AI, เสียงพากย์ |
| **B. คลิปแนวเล่าเรื่อง** | 16:9 หรือ 9:16, 1–20 นาที | สคริปต์เล่าเรื่องแบ่งฉาก, เสียงพากย์ยาว, ภาพประกอบตามฉาก, เพลงประกอบ, ซับไตเติล, Chapter |

Pipeline หลัก (ใช้ร่วมกันทั้ง A และ B):

```text
หัวข้อ/ไอเดีย → วิจัย → สคริปต์ (แบ่งฉาก) → เสียงพากย์ (TTS หรืออัดเอง)
→ ถอดเสียง/จับเวลาระดับคำ (STT alignment) → ภาพ/วิดีโอประกอบต่อฉาก
→ ประกอบ Timeline อัตโนมัติ → ซับไตเติลไทย → ผู้ใช้ปรับแก้ → Export ตาม Platform Preset
```

แพลตฟอร์มเป้าหมาย: **TikTok, Instagram Reels, YouTube Shorts (9:16) และ YouTube แนวนอน (16:9) ทั้งหมด**

ผลต่อสถาปัตยกรรม:

- Timeline ต้องมี **Scene Model** (ฉากของสคริปต์ผูกกับช่วงบน Timeline) เพื่อให้ AI ประกอบและแก้ได้ทีละฉาก (§4.3)
- **Word-level Timing** เป็นข้อมูลหลัก (ใช้ทำซับไฮไลต์คำ และตัดภาพตามจังหวะพูด) → STT/Alignment เป็น Service สำคัญ ทั้งแบบ Cloud และ Local
- Render Preset ต่อ Platform + Safe Zone Overlay (§4.5) และ **Output Variants** 9:16 / 16:9 จาก Project เดียว (§4.3)
- ต้องทำงานได้ทั้งบนเครื่องที่มีและไม่มี NVIDIA GPU (§3.5)
- ความสามารถ NLE ขั้นสูง (Keyframe ซับซ้อน, Color Grading) ลดความสำคัญลง

Feature ที่ไม่ช่วย Use Case A/B ให้เลื่อนไปหลัง M4

## 1.2 Non-Goals (สำหรับ v1.0)

- ไม่แข่งกับ NLE ระดับมืออาชีพ (Premiere, DaVinci Resolve) ในด้าน Color Grading, Multi-cam, Node Compositing
- ไม่รองรับ macOS/Linux (แต่ห้ามออกแบบที่ปิดทางไว้โดยไม่จำเป็น)
- ไม่มี Cloud Sync / Multi-user Collaboration แบบ Real-time
- ไม่เปิด Public Network Service ใด ๆ
- ไม่แจกจ่าย/ขายใน v1 (ใช้ส่วนตัว) — ถ้าเปลี่ยนใจภายหลังต้องทบทวน License และ Code Signing (ADR-020/021)
- ไม่มี Auto-publish ไปยังแพลตฟอร์ม Social ใน v1

งานตัดต่อจบในแอปนี้ทั้งหมด **ไม่มีการส่ง Timeline ไปหรือรับ Timeline มาจากโปรแกรมตัดต่ออื่น** (OTIO / FCPXML / EDL อยู่นอกขอบเขต)

## 1.3 Core Principles

1. **Local-first:** ข้อมูลและโปรเจกต์หลักอยู่ในเครื่องผู้ใช้
2. **Modular:** ทุกโมดูลแยกความรับผิดชอบชัดเจน
3. **Provider-independent:** ไม่ผูกกับ AI Provider รายใดรายหนึ่ง
4. **Desktop-independent:** ไม่ผูกกับ AI Desktop รายใดรายหนึ่ง
5. **Contract-driven:** ทุกโมดูลสื่อสารผ่าน Contract ที่กำหนดไว้ (Single Source of Truth)
6. **Single Writer:** ข้อมูลแต่ละชิ้นมีเจ้าของเพียงหนึ่งเดียว
7. **Human-controlled:** ผู้ใช้มีอำนาจอนุมัติการดำเนินการสำคัญ
8. **Recoverable:** งานต้องกู้คืนได้เมื่อโปรแกรมหรือเครื่องหยุดทำงาน
9. **Observable:** ทุก Workflow ต้องตรวจสอบสถานะและประวัติได้ พร้อม Correlation ID
10. **Extensible:** เพิ่ม Service, Provider, Client และ Plugin ได้
11. **Performance-first:** UI ต้องไม่ถูกบล็อกด้วยงาน AI หรือ Media Processing
12. **Honest State:** ห้ามแสดงสถานะ (Connected, Completed, Synced) ที่ยังไม่ได้ตรวจสอบจริง

---

# 2. System Architecture

## 2.1 Logical Architecture

```text
AI CONTENT STUDIO
│
├── Desktop Frontend (React, WebView2)
│   ├── Workspace / Project Tabs
│   ├── Video Editor + Timeline UI
│   ├── Preview Viewer
│   ├── Asset Browser
│   ├── AI Assistant Panel
│   ├── Collaboration Center (Task Board, Handoff Inbox)
│   ├── Workflow Builder
│   └── Job Monitor
│
├── Rust Core (Tauri process) — System of Record
│   ├── Workspace Manager
│   ├── Project Manager
│   ├── Editing Engine (Timeline Model, Edit Proposals)
│   ├── Preview Engine
│   ├── Render Engine (FFmpeg orchestration)
│   ├── Asset Manager
│   ├── Job Queue (Durable)
│   ├── Workflow Engine (state + scheduling)
│   ├── Handoff Manager (lifecycle + persistence)
│   ├── Desktop Integration Hub (client registry, capabilities)
│   ├── Permission & Policy Engine
│   ├── Skill Manager (library, versions, install policy)
│   ├── MCP Gateway (Streamable HTTP, optional) + Bridge Endpoint
│   ├── Secrets Manager (Windows Credential Manager)
│   ├── File System Gateway + File Watcher
│   ├── Event Bus
│   └── Audit Log
│
├── Python AI Worker (sidecar, lazy start) — Stateless Compute
│   ├── AI Provider Hub (adapters, routing, cost)
│   ├── Agent Runtime (agent loop, tool calls, skill loading)
│   ├── Context Packager
│   ├── Result Validator (content-level)
│   ├── Memory / Knowledge Indexer + Retriever
│   ├── Service Adapters (TTS, STT, Image, Video ...)
│   └── Local ML Pack (optional add-on: STT, Embeddings)
│
├── MCP Bridge (acs-mcp.exe) — spawned by AI Desktop Clients via STDIO
│
├── Storage
│   ├── app.db (Global)
│   ├── Project Packages (*.acsproj/ → project.db + assets + snapshots)
│   ├── Global Asset Library
│   ├── Skill Library (Global Skills/ + Project skills/)
│   ├── Derived Indexes (knowledge-index.db, thumbnails, proxies) — rebuildable
│   ├── Obsidian Vaults (external, user-owned)
│   └── Windows Credential Manager (secrets)
│
└── External
    ├── AI Providers (LLM, Image, Video, TTS, STT, Embedding)
    ├── External Services / Plugins
    └── AI Desktop Clients
```

## 2.2 Process Architecture

```text
┌──────────────────────────────────────────────────────────┐
│ Tauri Process (Rust Core)                                │
│   WebView2 (React UI) ◄── Tauri IPC (commands/events) ──►│
│                                                          │
│   app.db / project.db  (Rust = only writer)              │
└───────▲──────────────────────▲───────────────▲───────────┘
        │ Named Pipe + token   │ Named Pipe    │ spawn/monitor
        │ (lease jobs,         │ + per-client  │
        │  read data,          │   token       │
        │  submit results)     │               ▼
┌───────┴────────────┐ ┌───────┴─────────┐ ┌──────────────────┐
│ Python AI Worker   │ │ MCP Bridge      │ │ FFmpeg / FFprobe │
│ (sidecar)          │ │ (acs-mcp.exe)   │ │ (child processes)│
└────────────────────┘ └───────▲─────────┘ └──────────────────┘
                               │ STDIO (MCP)
                       ┌───────┴─────────┐
                       │ AI Desktop      │
                       │ Client          │
                       └─────────────────┘
```

## 2.3 Architecture Boundaries

### Desktop Frontend

รับผิดชอบ UI, User Interaction, Project Navigation, Timeline Interaction และแสดงสถานะงาน

- ห้ามเข้าถึง Database หรือ File System โดยตรง ต้องผ่าน Tauri Commands ของ Rust Core
- Frontend ถือ UI State (Zustand) และ Cache ของ Server State (TanStack Query) เท่านั้น ไม่ใช่ Source of Truth

### Rust Core — System of Record

เป็นเจ้าของข้อมูลถาวรทั้งหมด (Database, Project Files, Assets, Queue, Workflow State, Handoff State, Audit Log) และงานที่ต้องการความเร็ว/ความถูกต้อง เช่น Timeline Operations, Preview, Rendering

### Python AI Worker — Stateless Compute

รับผิดชอบ AI Provider Integration, Agent Loop, Context Packaging, Retrieval และ External Service Adapters

- **ห้ามเขียน `app.db` หรือ `project.db`** ทุกการเปลี่ยนแปลงต้องส่งผ่าน Rust Core API
- เป็นเจ้าของได้เฉพาะ **Derived Data ที่สร้างใหม่ได้** เช่น `knowledge-index.db` (FTS/Vector Index), Model Cache
- ทำงานแบบ Worker: Lease Job จาก Rust Queue → ทำงาน → ส่งผล → Ack
- ถ้า Python Process ตาย Rust Core ต้อง Restart และ Job ที่ Lease ค้างต้องหมดอายุแล้วกลับเข้า Queue

### MCP Gateway + MCP Bridge

- **STDIO:** AI Desktop Client จะ spawn `acs-mcp.exe` เอง Bridge ทำหน้าที่แปล MCP ↔ Rust Core ผ่าน Named Pipe
  - ถ้า Studio ไม่ได้เปิดอยู่ Bridge ต้องตอบ Error ที่อ่านเข้าใจได้ (เช่น "AI Content Studio is not running") และ **ไม่** เปิด Studio เองโดยค่าเริ่มต้น
  - Bridge ยืนยันตัวตนด้วย Per-client Token ที่สร้างตอนผู้ใช้ "Register Client" ใน Studio
- **Streamable HTTP:** ปิดเป็นค่าเริ่มต้น เปิดได้เฉพาะ `127.0.0.1` พร้อม Token และการตรวจ `Origin` Header (ป้องกัน DNS Rebinding)

### Desktop Integration Hub

จัดการ Client Registration, Capability Registry (จากผลทดสอบจริง), Client Health และ Task Routing

## 2.4 Data Ownership Matrix

| Data | Owner (Writer) | Storage | Readers |
|---|---|---|---|
| Workspaces, Settings, UI Session | Rust Core | app.db | Frontend |
| Provider/Model Config, Usage, Cost | Rust Core | app.db | Python (read), Frontend |
| Desktop Clients, Capabilities | Rust Core | app.db | Frontend |
| Global Asset Index | Rust Core | app.db | All (via API) |
| Project Metadata, Timeline, Edit Ops | Rust Core | project.db | All (via API) |
| Project Asset References, Snapshots | Rust Core | project.db | All (via API) |
| Jobs, Workflow Runs, Handoff Tasks | Rust Core | project.db (project-scoped) / app.db (global) | All (via API) |
| Memory Records (source of truth) | Rust Core | Markdown files + project.db/app.db metadata | Python |
| Knowledge/Vector Index | Python Worker | knowledge-index.db (rebuildable) | Python |
| Audit Log | Rust Core | app.db (append-only) | Frontend |
| Skills (source of truth) | Rust Core | โฟลเดอร์ `Skills/` (SKILL.md) + Index ใน app.db | Python, MCP Clients (ผ่าน API) |
| Secrets | Rust Core | Windows Credential Manager | Python (ผ่าน short-lived handle เท่านั้น) |

กฎ: ถ้าข้อมูลใดไม่อยู่ในตารางนี้ ต้องเพิ่มก่อน Implement

---

# 3. Technology Stack

| Layer | Technology | หมายเหตุ |
|---|---|---|
| Desktop Framework | Tauri 2 | WebView2 บน Windows |
| Frontend | React + TypeScript | |
| UI State | Zustand | |
| Server State | TanStack Query (บน Tauri IPC) | |
| Styling | Tailwind CSS | |
| Core | Rust | |
| AI Worker | Python 3.12+ (sidecar) | Packaging ดู §3.3 |
| Rust ↔ Python | Named Pipe + JSON-RPC (หรือ gRPC) | ดู §3.1 |
| Database | SQLite (WAL) — `app.db` + `project.db` | |
| Full-text Search | SQLite FTS5 + Thai pre-segmentation | ดู §10.3 |
| Vector Search | sqlite-vec (optional) | เก็บ embedding model version |
| Media Processing | FFmpeg + FFprobe (sidecar binaries) | ใช้ส่วนตัว → Full/GPL Build ได้ ดู §3.4 |
| Local STT (optional) | whisper.cpp binary หรือ faster-whisper (Python ML Pack) | ดู §3.3 |
| Thai Word Segmentation | ICU segmenter (Rust) | ใช้ทั้ง Search และตัดบรรทัดซับ |
| Skills | SKILL.md (Agent Skills format) + Studio extension | ดู §4.19 |
| Preview | **ต้องตัดสินใจใน ADR (M0 Spike)** | ดู §4.4 |
| Subtitle Export | SRT / VTT | สำหรับอัปโหลดคำบรรยายแยกไปยังแพลตฟอร์ม |
| Desktop Integration | MCP (STDIO via Bridge, Streamable HTTP optional) | |
| Task Queue | SQLite Durable Queue (Rust-owned) | |
| File Watching | `notify` crate (ReadDirectoryChangesW) | |
| Contracts | JSON Schema (single source) + codegen | ดู §3.2 |
| Plugin Runtime | WASM (Wasmtime / Extism) | ดู §12 |
| Secrets | Windows Credential Manager | |
| Logging / Tracing | Structured logs + trace/correlation IDs | |
| Updates | Manual / Tauri Updater (optional) | ใช้ส่วนตัว — ไม่จำเป็นใน v1 |
| Testing | cargo test, pytest, Vitest, Playwright (E2E) | |

## 3.1 Runtime Communication

- Rust ↔ Python ใช้ **Windows Named Pipe** ที่ตั้ง ACL ให้เฉพาะ User ปัจจุบัน (หลีกเลี่ยง TCP Loopback ซึ่ง Process อื่นในเครื่องเข้าถึงได้)
- Token สร้างใหม่ทุกครั้งที่ Rust spawn Python และส่งผ่าน stdin/handle ไม่ใช่ Command-line Argument
- ใช้ Versioned API Contracts; Python ต้องประกาศ `contract_version` ตอน Handshake หากไม่ตรงต้องปฏิเสธ
- รองรับ Event Streaming (progress, token streaming)
- Rust Core เป็น Supervisor: Health Check, Restart with Backoff, Kill on Exit

## 3.2 Contract Single Source of Truth

```text
packages/contracts/  (JSON Schema, versioned)
        │  codegen (CI-enforced)
        ├──► Rust     (typify / schemars)
        ├──► Python   (pydantic via datamodel-code-generator)
        └──► TypeScript (json-schema-to-typescript)
```

- ห้ามเขียน Type ของ Contract ด้วยมือในภาษาใดภาษาหนึ่ง
- CI ต้อง Fail หาก Generated Code ไม่ตรงกับ Schema
- ห้ามใช้ `any` / `additionalProperties: true` ใน Contract ที่ข้าม Module Boundary
- ทุก Schema มี `$id` พร้อม Version และมี Migration Rule เมื่อเปลี่ยน Major Version

## 3.3 AI Worker และ Local ML

การตัดสินใจ (v2.2): Local ML เป็น **ตัวเลือกเสริม** ไม่ใช่ส่วนบังคับ

**Python AI Worker (Core)** — ยังคงไว้ สำหรับ Provider Hub, Agent Runtime, Skill Loading, Context Packager

- เหตุผล: SDK และไลบรารี AI ส่วนใหญ่ออกก่อนใน Python และพัฒนาด้วย AI ช่วยได้เร็ว
- Core มีเฉพาะไลบรารีเบา (HTTP Clients, pydantic) — **ไม่มี torch หรือโมเดล ML**
- **Lazy start:** ไม่ start จนกว่าจะมีงาน AI ครั้งแรก
- ใช้ส่วนตัว → จัดการ Runtime ด้วย `uv` + lockfile ได้ ไม่จำเป็นต้อง Freeze เป็น .exe

**Local ML Pack (optional)** — ติดตั้งแยกจากหน้า Settings

- ถอดเสียง + Word Timestamps มี 2 ตัวเลือก (ตัดสินด้วย Spike โดยวัดความแม่นยำภาษาไทยและความเร็ว):
  1. whisper.cpp เป็น Binary แยก (ไม่พึ่ง Python, ใช้ GPU ได้)
  2. faster-whisper ใน Python ML Pack
- Embeddings แบบ Local (optional) — ถ้าไม่ติดตั้ง ใช้ Embedding API แทนภายใต้ Egress Policy

**กฎ:**

- ทุก Service ที่มีตัวเลือก Local ต้องมีตัวเลือก Cloud ทดแทน และกลับกัน (Service Registry เลือกตาม Setting)
- การตัดคำภาษาไทยทำใน Rust (ICU segmenter) จึงไม่ต้องพึ่ง Python สำหรับ Search และการตัดบรรทัดซับไตเติล

## 3.4 FFmpeg และ Codec

- ใช้ส่วนตัว ไม่แจกจ่าย → ใช้ FFmpeg Full Build (GPL, มี libx264/libx265/libass/HarfBuzz) ได้
- ใช้ Hardware Encoder (NVENC / Quick Sync / AMF) เมื่อมี เพื่อให้ Export เร็ว
- Pin เวอร์ชัน FFmpeg และตรวจตอนเริ่มโปรแกรมว่ามี Encoder/Filter ที่ต้องใช้ครบ (libass, loudnorm ฯลฯ)
- ⚠️ ถ้าวันหนึ่งจะแจกจ่ายหรือขาย ต้องทบทวน License, Codec Patent และ Code Signing ใหม่ (ADR-020/021)

## 3.5 Hardware Profiles และการใช้ 2 เครื่อง

ผู้ใช้มี 2 เครื่อง: **เครื่อง G** (มี NVIDIA GPU) และ **เครื่อง C** (Intel, ไม่มี NVIDIA)

### Hardware Detection

ตอนเริ่มโปรแกรม ระบบตรวจ GPU และ Encoder ที่ใช้ได้จริง (ทดลอง Encode สั้น ๆ ไม่ใช่ดูแค่ชื่อการ์ด) แล้วบันทึกเป็น **Machine Profile** ใน `app.db` ของเครื่องนั้น

| งาน | เครื่อง G (NVIDIA) | เครื่อง C (Intel) |
|---|---|---|
| Export H.264/HEVC | NVENC | **Quick Sync (QSV)** — ถ้าใช้ไม่ได้จึงใช้ libx264 บน CPU (preset เร็ว) |
| สร้าง Proxy | NVENC/NVDEC | QSV และใช้ Proxy ความละเอียดต่ำลง |
| ถอดเสียง (whisper) | GPU, ใช้โมเดลใหญ่ได้ | CPU + โมเดลเล็ก/Quantized, ทดลอง Backend ที่ใช้ Intel iGPU ได้ (เช่น OpenVINO/Vulkan — ต้องทดสอบ) หรือใช้ Cloud STT |
| Preview | ปกติ | ใช้ Proxy เสมอ |

- Render Preset **ไม่ผูกกับ Encoder** — Preset ระบุเป้าหมาย (Resolution, Bitrate, Codec) แล้วระบบเลือก Encoder ตาม Machine Profile
- Setting ที่ผูกกับเครื่อง (Encoder, Path ของ FFmpeg/whisper, จำนวน Worker) เก็บใน `app.db` ของแต่ละเครื่อง ไม่อยู่ใน Project

### การย้ายงานระหว่าง 2 เครื่อง (อัปโหลด Google Drive ด้วยมือ)

ผู้ใช้ย้ายงานโดยอัปโหลดและดาวน์โหลดไฟล์ผ่าน Google Drive เอง ระบบจึงต้องทำให้งานกลายเป็น **ไฟล์เดียว** ที่ย้ายได้ง่ายและปลอดภัย

**Project Pack / Unpack**

- คำสั่ง **Pack Project**: ปิด Project ให้สะอาด (WAL Checkpoint) แล้วรวมเป็นไฟล์เดียว เช่น `MyVideo_rev1042_G_2026-11-30.acspack` (zip) ประกอบด้วย `project.db`, `assets/`, `knowledge/`, `snapshots/` (เลือกได้) และ `manifest.json`
- **ไม่รวม:** Cache (Proxy / Thumbnail / Waveform), Secrets, Setting ของเครื่อง
- ตัวเลือก **Collect External Assets:** คัดลอกไฟล์ Linked External เข้าไปใน Pack ด้วย (ถ้าไม่คัดลอก อีกเครื่องจะเห็นเป็น Offline)
- ตัวเลือก **ไม่รวม Asset จาก Global Library:** ใส่แค่ Hash ใน Manifest แล้ว Relink ที่เครื่องปลายทาง เพื่อให้ไฟล์เล็กลง
- `manifest.json` เก็บ: project_id, revision, revision ที่ Import มาครั้งก่อน, Machine ID, App Version, Schema Version, รายการไฟล์ + SHA-256
- ตอน **Unpack** ตรวจ Hash ทุกไฟล์ ถ้าไฟล์เสียหรือดาวน์โหลดไม่ครบให้ปฏิเสธ

**กันงานทับกัน** (ไม่มี Lock ข้ามเครื่อง เพราะไม่ได้ Sync อัตโนมัติ)

- ทุก Project เก็บ Lineage: revision ปัจจุบัน + Pack ล่าสุดที่ Import มา
- เมื่อ Unpack แล้วพบว่าเครื่องนี้มี Project เดียวกันอยู่แล้ว:
  - ถ้าเครื่องนี้ยังไม่ได้แก้ต่อจากครั้งก่อน → แทนที่ได้เลย (เก็บ Backup ของเดิม)
  - ถ้าทั้ง 2 เครื่องแก้คนละทาง (Diverged) → เตือน และให้เลือกว่าจะเก็บทั้งคู่เป็น 2 Project หรือใช้ของใหม่ (เก็บ Backup ของเดิม) — **ไม่ Merge อัตโนมัติใน v1**
- หน้า Project แสดง "Pack ล่าสุดเมื่อ ... จากเครื่อง ..." เพื่อเตือนความจำ

**Library Pack** สำหรับ Skills / Global Knowledge / Global Assets / Presets / Pronunciation Dictionary — Export และ Import แบบเดียวกัน เลือกเฉพาะส่วนที่ต้องการได้

**สิ่งที่ไม่ย้าย:** API Key (ใส่เองทั้ง 2 เครื่อง), `app.db`, Knowledge Index และ Cache — แต่ละเครื่องสร้างของตัวเอง

ทางเลือกในอนาคต: เชื่อม Google Drive API ให้ Pack/Unpack ขึ้นลงอัตโนมัติ (ต้องใช้ OAuth และส่งข้อมูลออกนอกเครื่อง จึงต้องมี ADR แยก)

ทางเลือกในอนาคต (ไม่อยู่ใน v1): ให้เครื่อง C ส่งงานหนัก (whisper, Render) ไปทำบนเครื่อง G ผ่าน LAN (Remote Worker) — ต้องมี ADR และ Security Review แยก เพราะต้องเปิด Network Service ซึ่งขัดกับหลักปัจจุบัน

---

# 4. Core Modules

| # | Module | Process | Milestone |
|---|---|---|---|
| 4.1 | Workspace Manager | Rust | M1 |
| 4.2 | Project Manager | Rust | M1 |
| 4.3 | Editing Engine | Rust | M2 |
| 4.4 | Preview Engine | Rust (+Frontend) | M0 spike / M2 |
| 4.5 | Render Engine | Rust | M2 |
| 4.6 | Asset Manager | Rust | M1 |
| 4.7 | Job Queue | Rust | M1 |
| 4.8 | AI Provider Hub | Python | M3 |
| 4.9 | Agent Runtime | Python | M3 |
| 4.10 | Workflow Engine | Rust | M3 |
| 4.11 | Handoff Manager | Rust | M4 |
| 4.12 | Desktop Integration Hub + Client Adapters | Rust | M4 |
| 4.13 | Context Packager | Python | M3/M4 |
| 4.14 | Result Validator | Rust (schema) + Python (content) | M3 |
| 4.15 | Service Registry | Rust (registry) + Python (adapters) | M3 |
| 4.16 | Memory & Knowledge Engine (รวม Obsidian) | Rust (files/metadata) + Python (index/retrieval) | M5 |
| 4.17 | MCP Gateway + Bridge | Rust | M3 |
| 4.18 | Permission & Policy Engine | Rust | M1 (basic) → M3 |
| 4.19 | Skill System | Rust (library/policy) + Python (loading) | M2 (basic) → M3 |

## 4.1 Workspace Manager

- Multiple Workspaces, Multiple Project Tabs
- Workspace Preferences, Recent Projects
- Project Switching, Workspace Session Restore

แต่ละ Workspace รักษาสถานะ Project และ UI แยกกัน Project ที่ไม่ได้ Active ต้อง Unload ข้อมูลหนัก (Thumbnail Cache, Waveform) เพื่อควบคุม Memory

## 4.2 Project Manager

- Create / Open / Close Project
- Project Metadata, Settings, Snapshot, Version, Recovery
- Project Pack / Unpack เป็นไฟล์เดียว สำหรับย้ายเครื่องและ Backup (§3.5)

**Project Package Format:**

```text
MyVideo.acsproj/
├── project.json          (manifest: id, schema_version, app_version)
├── project.db            (timeline, edit ops, asset refs, jobs, handoff)
├── assets/               (Project Managed Assets)
├── snapshots/
├── knowledge/            (Project notes — Markdown)
└── project.lock          (กันเปิด Project ซ้ำ 2 หน้าต่างบนเครื่องเดียวกัน)
```

- Cache (Proxy / Thumbnail / Waveform) ไม่อยู่ใน Package — เก็บต่อเครื่องเพื่อไม่ให้ Sync ข้ามเครื่อง (§3.5)
- Project มี `revision` (เพิ่มขึ้นทุก Commit) ใช้สำหรับ Optimistic Concurrency และ Edit Proposal
- เปิด Project ที่ Schema Version เก่า → Migrate อัตโนมัติพร้อม Backup ก่อน Migrate
- Project ต้องเปิดได้แม้ Global Asset บางไฟล์หาย (แสดงเป็น Offline Media)

## 4.3 Editing Engine

### Timeline Time Model

- ใช้ **Integer Ticks** เป็นหน่วยเวลาภายใน (เสนอ: flicks = 1/705,600,000 วินาที ซึ่งหารลงตัวกับ Frame Rate และ Audio Sample Rate ทั่วไป) หรือ Rational Time (`value/rate` แบบ integer)
- **ห้ามใช้ Floating-point Seconds** เป็น Source of Truth
- Sequence มี Frame Rate ของตัวเอง ทุก Edit ถูก Snap กับ Frame Boundary ของ Sequence
- รองรับ VFR Source โดย Conform ระหว่าง Import/Proxy

### Capabilities

- Multi-track Timeline: Video, Audio, Image, Text/Subtitle Tracks
- Clip Trimming, Split / Merge, Ripple / Roll
- Transitions, Effects, Speed Control, Keyframes
- Undo / Redo (Operation-based), Edit History

### Scene Model (สำหรับ Use Case A/B)

- Timeline แบ่งเป็น **Scene** แต่ละ Scene ผูกกับ Script Segment (`scene_id`) และมีช่วงเวลา, เสียงพากย์, ภาพประกอบ, ซับไตเติลของตัวเอง
- AI แก้ไขได้ในระดับ Scene (เช่น "เปลี่ยนภาพฉากที่ 3", "ย่อฉากที่ 5 ให้สั้นลง") ผ่าน Edit Proposal
- เมื่อสคริปต์ของ Scene เปลี่ยน ระบบรู้ว่าต้อง Regenerate อะไรบ้าง (TTS, Timing, Subtitle) โดยไม่กระทบ Scene อื่น
- เก็บ **Word Timing** (คำ, เวลาเริ่ม/จบ) ต่อ Scene เพื่อใช้ทำซับไตเติลและการตัดภาพตามจังหวะพูด

### Output Variants (หลายแพลตฟอร์มจาก Project เดียว)

- Project หนึ่งมีได้หลาย Sequence Variant เช่น `vertical_9x16` (TikTok / Reels / Shorts) และ `horizontal_16x9` (YouTube) โดย **ใช้ Scene, เสียงพากย์ และ Word Timing ร่วมกัน**
- แต่ละ Variant มี Framing ของภาพเอง (Crop / Pan / Scale ต่อ Clip), Layout ซับไตเติล และ Safe Zone ของตัวเอง
- แก้ Scene ที่ใช้ร่วมกัน → ทุก Variant อัปเดตตาม; แก้ Framing → มีผลเฉพาะ Variant นั้น
- AI ช่วย Reframe (หาจุดสนใจของภาพเมื่อแปลง 16:9 ↔ 9:16) ผ่าน Edit Proposal — เป็น Feature ใน M3 ขึ้นไป

### EditOperation

ทุกการแก้ไขเป็น `EditOperation` ที่:

- Serialize ได้, Reversible (มี inverse) และ Group ได้ (หนึ่ง Undo Step = หลาย Operation)
- บันทึก `actor` (user / agent_id / client_id), `base_revision`, `timestamp`

### Edit Proposal Protocol (สำหรับ AI)

AI ห้ามแก้ Timeline โดยตรง ต้องส่ง Proposal:

```json
{
  "proposal_id": "ulid",
  "project_id": "ulid",
  "timeline_id": "ulid",
  "base_revision": 1042,
  "actor": { "type": "agent", "id": "editor-agent" },
  "rationale": "ตัดช่วงเงียบเกิน 1.5 วินาที",
  "operations": [ { "op": "trim_clip", "clip_id": "...", "in_ticks": 0, "out_ticks": 0 } ]
}
```

ขั้นตอน:

1. `validate` — Schema, Permission, Clip/Track มีอยู่จริง, ไม่ทับ Locked Track
2. `rebase` — ถ้า `base_revision` ไม่ตรงกับปัจจุบัน ลอง Rebase อัตโนมัติ; ถ้า Conflict → สถานะ `needs_review`
3. `preview` — ผู้ใช้เห็น Diff บน Timeline (Ghost Clips) ก่อนอนุมัติ
4. `apply` — Commit เป็น Undo Group เดียว, revision +1
5. ผู้ใช้สามารถ Approve ทั้งหมด / บางส่วน / Reject

## 4.4 Preview Engine

> v2.0 ไม่ได้กำหนดส่วนนี้ — เป็นความเสี่ยงทางเทคนิคสูงสุดของโปรเจกต์

ข้อกำหนด:

- Playback แบบ Real-time ของ Multi-track (อย่างน้อยกับ Proxy Media)
- Frame-accurate Scrubbing
- A/V Sync
- Preview Effect/Transition/Text ให้ตรงกับผล Render (หรือแจ้งความต่างอย่างชัดเจน)

ตัวเลือกที่ต้องทำ Spike ใน M0 แล้วบันทึกเป็น ADR:

| Option | แนวทาง | ข้อดี | ข้อเสีย |
|---|---|---|---|
| A | WebCodecs + WebGL/WebGPU ใน WebView2 ใช้ Proxy Media | Composite ใน UI โดยตรง, ไม่ต้องส่ง Frame ข้าม Process | Effect ต้อง Implement 2 ชุด (Preview vs FFmpeg Render) |
| B | Rust Native Decode + GPU Composite (wgpu) แล้วส่ง Frame ไปยัง UI | Pipeline เดียวกับ Render ได้ | การส่ง Frame เข้า WebView มีต้นทุนสูง |
| C | ใช้ Framework สำเร็จรูป (เช่น MLT, GStreamer Editing Services) | ได้ฟีเจอร์ตัดต่อจำนวนมาก | Dependency ใหญ่, Licensing, การ Integrate กับ Tauri |

เกณฑ์ตัดสิน: 1080p30, 3 Video Tracks + 2 Audio Tracks + Text Overlay บน Reference Hardware ต้องเล่นได้ไม่ Drop Frame เกิน 1%

## 4.5 Render Engine

- Video / Audio Export, Proxy, Thumbnail, Waveform Generation
- Batch Rendering, Render Queue, Presets, Progress, Cancellation
- เลือก Encoder อัตโนมัติตาม Machine Profile (NVENC / QSV / AMF / CPU) ดู §3.5
- Render ทำงานใน FFmpeg Child Process แยกจาก UI; Render Graph สร้างจาก Timeline Model (Pure Function: Timeline → FFmpeg filtergraph / render plan)
- Subtitle/Text ใช้ Renderer ที่รองรับ Complex Text Shaping (เช่น libass + HarfBuzz) และต้องมี Test สำหรับสระ/วรรณยุกต์ไทยซ้อน
- **Platform Presets** เก็บเป็นข้อมูลที่แก้ได้ ไม่ Hardcode เพราะแต่ละแพลตฟอร์มเปลี่ยนกฎบ่อย:

  | Preset | สัดส่วน | Variant |
  |---|---|---|
  | TikTok | 9:16 | vertical |
  | Instagram Reels | 9:16 | vertical |
  | YouTube Shorts | 9:16 | vertical |
  | YouTube (แนวนอน) | 16:9 | horizontal |

  แต่ละ Preset เก็บ Resolution, FPS, Codec/Bitrate, Loudness Target, ความยาวสูงสุด และ Safe Zone พร้อมวันที่อัปเดตข้อมูล
- **Batch Export:** สั่ง Export ทุกแพลตฟอร์มในครั้งเดียว ถ้า Preset หลายตัวมี Spec ตรงกัน Render ครั้งเดียวแล้วใช้ไฟล์ซ้ำ และเตือนเมื่อความยาวเกินข้อจำกัดของแพลตฟอร์ม

### 4.5.1 Sidecar Export (ส่งออกประกอบวิดีโอ)

> v2.5: ยกเลิกการส่ง Timeline ไปโปรแกรมตัดต่ออื่น เหลือเฉพาะไฟล์ประกอบที่ใช้ตอนอัปโหลด

- **ซับไตเติล SRT / VTT** แยกไฟล์ ต่อ Output Variant — ใช้อัปโหลดเป็นคำบรรยายของแพลตฟอร์ม (เช่น YouTube) นอกเหนือจากซับที่ฝังในวิดีโอ
- **Audio-only Export** (เสียงพากย์อย่างเดียว / Mix ทั้งหมด) สำหรับใช้ซ้ำ
- **Thumbnail / Cover Frame** เลือก Frame จาก Timeline แล้ว Export เป็นภาพตามขนาดของแต่ละแพลตฟอร์ม
- **Safe Zone Overlay** ใน Preview แสดงพื้นที่ที่ UI ของแต่ละแพลตฟอร์มบัง
- **Subtitle Styles:** ไฮไลต์ทีละคำ (Karaoke) จาก Word Timing, ตัดบรรทัดภาษาไทยด้วย Word Segmentation (ห้ามตัดกลางคำ), จำกัดตัวอักษรต่อบรรทัด
- **Audio:** Loudness Normalization (ตั้งค่าเป้าหมายได้ เช่น -14 LUFS), Ducking เพลงประกอบเมื่อมีเสียงพากย์

## 4.6 Asset Manager

ประเภท Storage:

| ประเภท | ความหมาย |
|---|---|
| Global Managed | อยู่ใน Global Library ใช้ร่วมหลาย Project |
| Project Managed | อยู่ใน `assets/` ของ Project |
| Linked External | อ้างอิง Path ภายนอก ไม่คัดลอก (อาจหาย → Offline) |
| Imported Copy | เป็น *Action* ตอน Import (คัดลอกเข้า Global หรือ Project) ไม่ใช่ประเภทแยก |
| Snapshot | Asset ที่ถูก Pin กับ Version ของ Project |

Metadata: Asset ID, SHA-256, File Type, Size, Duration, Width/Height, FPS (+VFR flag), Codec, Audio Channels/Sample Rate, Color Space, Source URL, **Provenance** (generated_by: provider/model/prompt_ref, หรือ imported), License Information, Tags, Project References, Storage Location

กฎ:

- ห้ามลบ Asset ที่ยังถูกอ้างอิงโดย Project, Snapshot, Job, Workflow หรือ Handoff
- การลบเป็น 2 ขั้น: Mark → Garbage Collect (พร้อม Trash ที่กู้คืนได้)
- Hash คำนวณแบบ Background สำหรับไฟล์ใหญ่ ไม่บล็อกการ Import

## 4.7 Job Queue

ดู §8

## 4.8 AI Provider Hub

```text
Provider
   └── Model
         └── Capability (text, image, video, audio, stt, tts, embedding, vision, tool_calling)
```

- Multiple Providers, Model Selection
- Routing: Manual / Automatic / Fallback
- Health Checks, Token Usage, Cost Tracking, Latency Tracking
- **Cost Policy ต่อ Provider** (ตั้งได้):
  - `warn_only` — **ค่าเริ่มต้น:** ไม่ตั้งเพดาน ใช้จนเครดิตหมดแล้วแจ้งเตือน (ดู "เมื่อเครดิตหมด" ใน §4.15.1 ซึ่งใช้กับทุก Provider)
  - `hard_cap` — หยุดเมื่อถึงเพดานที่ผู้ใช้ตั้งเอง (ต่อวัน / เดือน / Workflow Run)
  - `none`
- **กันค่าใช้จ่ายพุ่งจาก Agent วนลูป:** ยังคงมี Max Iterations และ Token Budget ต่อ Agent Run เสมอ (เป็นกลไกความปลอดภัย ไม่ใช่งบรายเดือน)
- Price Table มี Version และวันที่อัปเดต; ค่าใช้จ่ายที่แสดงเป็น "ประมาณการ" จนกว่าจะได้ Usage จริงจาก Provider
- **Data Egress Policy ต่อ Provider:** ผู้ใช้กำหนดได้ว่า Provider ใดรับข้อมูลระดับใด (ดู §13.5)
- ห้ามเปลี่ยน Model โดยเงียบ ๆ ต้องแจ้งผู้ใช้เมื่อใช้ Fallback และบันทึกลง Job

## 4.9 Agent Runtime

Agent Roles (ค่าเริ่มต้น — ปรับได้):

Coordinator, Planner, Researcher, Scriptwriter, Reviewer, Visual Director, Asset Creator, Voice Director, Editor, Quality Checker

> หมายเหตุ: เริ่มด้วย Role น้อยที่สุดที่ Use Case หลักต้องใช้ (เช่น Scriptwriter, Reviewer, Editor) แล้วเพิ่มเมื่อมีหลักฐานว่าจำเป็น
> "Memory Manager" ไม่ควรเป็น Agent ที่เขียน Memory ได้เอง — ให้เป็นผู้สร้าง Memory Proposal เท่านั้น

Agent Definition (เป็น Versioned Config):

- Role, System Instructions, Allowed Tools, Allowed Projects
- Model Preference, Token Budget, Cost Limit
- Maximum Iterations, Timeout, Permission Scope
- Skills ที่ผูกไว้ (Pinned Skills + Version) และ Skills ที่อนุญาตให้โหลดเอง (§4.19)

Agent ไม่มีสิทธิ์เข้าถึง Database หรือ File System โดยตรง ทุกการกระทำผ่าน Tool → Permission Engine (Rust)

## 4.10 Workflow Engine

ดู §9 — State และ Scheduling อยู่ใน Rust; การทำงานของแต่ละ Step ถูก Dispatch เป็น Job ไปยัง Python Worker, Render Worker หรือ Handoff

## 4.11 Handoff Manager

เจ้าของ Lifecycle ของ Cross-Desktop Tasks:

- สร้าง Task, กำหนด Client ปลายทาง
- สั่ง Context Packager สร้าง Context Snapshot
- ติดตามสถานะ, รับผลลัพธ์และ Artifacts
- ส่งให้ Result Validator
- ส่งงานต่อไปยัง Step ถัดไปของ Workflow
- จัดการ Retry, Expiry, Manual Handoff

## 4.12 Desktop Integration Hub + Client Adapters

- Client Registration (สร้าง Per-client Token + ติดตั้ง Config ให้ Client เมื่อผู้ใช้อนุญาต)
- Capability Registry (จากการทดสอบจริงต่อ Client Version — ดู §5.5)
- Client Health (Last Seen, Bridge Version)
- Client Permissions, Task Routing

Client Adapter แปลง Task กลางให้เข้ากับ Client:

| Mode | กลไก |
|---|---|
| **MCP-connected (Pull)** | Client เชื่อม MCP Bridge แล้วดึง Task ผ่าน `handoff.*` Tools เมื่อผู้ใช้สั่งใน Client |
| **Assisted / Manual** | Studio สร้าง Prompt + Context Package (คัดลอก/ไฟล์ Zip) ผู้ใช้นำไปวางใน Client แล้วนำผลกลับมา (วาง Text / ลากไฟล์ / Import JSON) |

Manual Handoff ต้องเป็นเส้นทางที่ใช้งานได้จริงและผ่าน Validation เดียวกับ MCP

## 4.13 Context Packager

แหล่งข้อมูล: Project Metadata, Timeline Context, Asset Metadata, Memory, Knowledge Notes, Previous Results, Workflow Instructions

หลักการ:

- ส่งเฉพาะข้อมูลที่จำเป็น ไม่ส่งทั้ง Project หรือทั้ง Vault
- จำกัด Token Budget ต่อ Task
- ตรวจ Permission + **Data Egress Policy** ของปลายทาง ก่อนรวมข้อมูล
- **ทำเครื่องหมายแหล่งที่มา** ของแต่ละส่วน (trusted instruction vs. untrusted content) เพื่อลด Prompt Injection
- ผลลัพธ์เป็น **Context Snapshot** ที่ Immutable มี `context_snapshot_id`, hash, รายการ Source References — บันทึกโดย Rust Core

## 4.14 Result Validator

สองชั้น:

1. **Structural (Rust):** JSON Schema, Required Fields, Artifact References, File Type/Size/Hash, Project Ownership, `base_revision` Compatibility
2. **Content (Python, optional):** Completeness, Policy Checks, LLM-as-judge (ถ้ากำหนดใน Workflow)

ผลลัพธ์: `validated` / `rejected` (พร้อมเหตุผล) / `needs_review`

## 4.15 Service Registry

หมวดหมู่: Image Gen, Video Gen, Audio Gen, TTS, STT, Research, Media Processing, Image Processing, Knowledge, Editing

ทุก Service มี Manifest + Input/Output JSON Schema + Cost Model + Required Permissions

```text
Agent / Workflow Step
  ↓
Tool Registry
  ↓
Permission & Policy Check (Rust)   ← budget, egress, approval
  ↓
Job Queue
  ↓
Service Adapter (Python / Plugin WASM / Local Tool)
  ↓
External API / Local Tool
  ↓
Result Validator
  ↓
Asset Manager (+ Provenance)
```

### 4.15.1 TTS & Voice

**TTS Provider Abstraction** — ทุก Provider ประกาศ Capability:
`voices` (ภาษา/เพศ/สไตล์), `ssml`, `rate/pitch/volume`, `word_timings` (yes / no / unreliable), `max_chars_per_request`, `cost`, `requires_internet`, `official_api`

| Provider | บทบาท | หมายเหตุ |
|---|---|---|
| **Edge TTS** | **หลัก (ฟรี)** | มีเสียงไทยแบบ Neural (เช่น `th-TH-PremwadeeNeural`, `th-TH-NiwatNeural` — ต้องดึงรายชื่อจริงจาก Service) |
| TTS API แบบเสียเงิน (เพิ่มได้หลายเจ้า) | สำรอง / คุณภาพสูง | ผ่าน Provider Adapter มาตรฐาน |
| อัดเสียงเอง / Import ไฟล์เสียง | Optional | หา Word Timing ด้วย Alignment |

**ตัวเลือกสำรองแบบเสียเงิน** (ข้อมูลจากการค้นหาเบื้องต้น ราคาและเงื่อนไขต้องตรวจจากผู้ให้บริการ และต้องฟังเทียบเสียงไทยจริงก่อนเลือก):

| Provider | ที่มา | จุดเด่น |
|---|---|---|
| **Azure AI Speech** | ต่างประเทศ | **แนะนำเป็นสำรองอันดับแรก:** มีเสียงไทยชื่อชุดเดียวกับที่ Edge TTS ใช้ (ต้องฟังยืนยัน) จึงสลับมาแล้วเสียงไม่เปลี่ยน, เป็น API ทางการ, มี SSML และ Word Boundary |
| Google Cloud Text-to-Speech | ต่างประเทศ | มีเสียงไทย, API ทางการ |
| ElevenLabs | ต่างประเทศ | เสียงเป็นธรรมชาติ, Voice Cloning (ราคาสูงกว่า) |
| OpenAI TTS | ต่างประเทศ | รองรับหลายภาษารวมไทย แต่เสียงถูกปรับมาสำหรับภาษาอังกฤษเป็นหลัก |
| Botnoi Voice | ไทย | เสียงจำนวนมากหลายภาษา (รวมภาษาอาเซียน), คิดเงินตามการใช้งาน |
| iApp Technology (เสียง Kaitom, Cee) | ไทย | รองรับประโยคไทยปนอังกฤษ, ใช้ API Key, คิดเป็นเครดิตต่อจำนวนตัวอักษร |
| VAJA (NECTEC ผ่าน AI for Thai) | ไทย (หน่วยงานรัฐ) | เอนจิน TTS ไทย/อังกฤษของ NECTEC ให้บริการผ่านแพลตฟอร์ม AI for Thai |
| Paxa Labs | ไทย | เสียงพูดไทย/อังกฤษ/จีนปนกันในประโยคเดียวได้ |

**เมื่อเครดิตหมด (Credit Exhaustion)** — ใช้กับ Provider ที่เสียเงินทุกราย (TTS, LLM, Image, Video):

- Adapter ต้องแยก Error "เครดิต/โควตาหมด" (เช่น HTTP 402, 429 ที่เป็น Quota หรือ Error Code เฉพาะของ Provider) ออกจาก Error ชั่วคราว และ **ห้าม Retry วนซ้ำ** เมื่อเครดิตหมด
- เมื่อเกิดขึ้น: หยุด Job ของ Provider นั้น (สถานะ `waiting_user`) แล้วแจ้งเตือนชัดเจน (Toast + Badge ใน Job Monitor + Windows Notification) บอกว่า Provider ไหนหมด และงานไหนค้างอยู่
- ตัวเลือกให้ผู้ใช้:
  1. เติมเครดิตแล้วกด **"ทำต่อ"**
  2. เปลี่ยนไปใช้ Provider อื่น (ตามกฎห้ามสลับเสียงแบบเงียบ)
  3. กลับไปใช้ Edge TTS
  4. ยกเลิก
- งานที่สร้างสำเร็จแล้วไม่หาย ทำต่อเฉพาะส่วนที่เหลือ (เช่น ฉากที่ยังไม่มีเสียง)
- ถ้า Provider มี API ดูยอดคงเหลือ: แสดงเครดิตคงเหลือใน Settings และเตือนล่วงหน้าเมื่อต่ำกว่าเกณฑ์ (ค่าเริ่มต้น 10%, ปรับได้)
- ก่อนเริ่ม Workflow แสดง **ประมาณการค่าใช้จ่าย** (เช่น จำนวนตัวอักษร × ราคา) ให้รู้ล่วงหน้า แต่ไม่บล็อกการทำงาน

ใน M0 ให้ทำ **TTS Bake-off:** ใช้สคริปต์ทดสอบชุดเดียวกัน (มีตัวเลข, คำภาษาอังกฤษ, ชื่อเฉพาะ, ประโยคยาว) แล้วให้คะแนนความถูกต้องของวรรณยุกต์, ความเป็นธรรมชาติ, Word Timing และราคา

**ข้อควรระวังของ Edge TTS:**

- ไม่ใช่ API ทางการสำหรับนักพัฒนา (ใช้ผ่านไลบรารีชุมชน เช่น `edge-tts` ใน Python Worker) จึงอาจเปลี่ยน ใช้ไม่ได้ หรือถูกจำกัดได้ทุกเมื่อ ไม่มี SLA และผู้ใช้ต้องตรวจเงื่อนไขการใช้งานเอง
- ต้องใช้ Internet
- ดังนั้น:
  - แยก Adapter เป็น Module เดียว มี Health Check
  - มี Fallback Chain ที่ผู้ใช้กำหนดเอง (เช่น Edge TTS → Provider B)
  - **ห้ามสลับเสียงแบบเงียบ** เพราะเสียงคนละคนในคลิปเดียวเป็นปัญหา: ต้องถามผู้ใช้ก่อน หรือสร้างเสียงใหม่ทั้งคลิปด้วยเสียงเดียวกัน
  - จำกัด Concurrency ต่ำ + Backoff เพื่อไม่ให้ถูกบล็อก

**Word Timing:**

- ถ้า Provider ส่ง Word Boundary มาได้และแม่นยำกับภาษาไทย → ใช้ได้เลย (ต้องทดสอบใน M0)
- ถ้าไม่ได้หรือไม่แม่น → ทำ Forced Alignment ด้วย STT กับไฟล์เสียง (รู้ข้อความอยู่แล้ว จึงแม่นกว่าการถอดเสียงเปล่า)

**เตรียมข้อความภาษาไทยก่อนส่ง TTS:**

- Normalization: ตัวเลข, วันที่, จำนวนเงิน, ไม้ยมก (ๆ), คำย่อ, คำภาษาอังกฤษ
- **Pronunciation Dictionary** ระดับ Project และ Global (ชื่อเฉพาะ, ชื่อแบรนด์) — แทนข้อความ หรือใช้ SSML ถ้า Provider รองรับ
- แบ่งข้อความตาม Scene/ประโยคให้ไม่เกิน `max_chars_per_request` และตัดที่ขอบคำ (ICU Segmenter)

**Cache & Regenerate:**

- ไฟล์เสียงที่สร้างแล้วเก็บเป็น **Asset ใน Project** (มี Provenance: Provider, Voice, Params, Text Hash) ไม่ใช่ Cache ชั่วคราว เพราะสร้างซ้ำอาจได้ผลต่างเดิมหรือบริการอาจใช้ไม่ได้
- Key = hash(ข้อความที่ Normalize แล้ว + Provider + Voice + Params) → ข้อความไม่เปลี่ยนก็ไม่สร้างใหม่
- แก้สคริปต์ฉากไหน สร้างเสียงใหม่เฉพาะฉากนั้น (Scene Model)
- **Voice Profile ต่อ Project** (Provider + Voice + Rate + Pitch) เพื่อให้เสียงทั้งคลิปเป็นเสียงเดียวกัน

## 4.16 Memory & Knowledge Engine (รวม Obsidian)

### Memory Scopes

| Scope | อายุ | ตัวอย่าง |
|---|---|---|
| Global | ถาวร | สไตล์การเขียนของผู้ใช้, Brand Guidelines |
| Project | ตามอายุ Project | ตัวละคร, โทนเรื่อง, การตัดสินใจ |
| Session | หมดเมื่อปิด Session (หรือสรุปเป็น Project Memory เมื่อผู้ใช้อนุมัติ) | บริบทการสนทนา |

### Source of Truth

- **Memory และ Knowledge Notes เก็บเป็น Markdown + YAML Frontmatter** (อ่านได้ด้วยคน, ใช้กับ Obsidian ได้)
- Database/Index เป็นเพียง **Derived Index** ลบแล้วสร้างใหม่ได้
- Frontmatter ต้องมี: `id`, `scope`, `source_refs`, `created_by` (user/agent), `status` (proposed/approved), `confidence`, `expires_at` (optional)

### Memory Lifecycle

- AI สร้างได้เฉพาะ **Memory Proposal** (`status: proposed`)
- ผู้ใช้อนุมัติ หรือกำหนด Auto-approve Policy ต่อประเภท
- Memory ที่ไม่มี Source Reference ห้ามใช้เป็นข้อเท็จจริง
- Conflict Detection: เมื่อ Memory ใหม่ขัดกับเดิม → แสดงให้ผู้ใช้เลือก

### Obsidian Integration

- Connect Existing Vault: **Read-only เป็นค่าเริ่มต้น**
- ถ้าผู้ใช้อนุญาตให้เขียน Studio เขียนได้เฉพาะในโฟลเดอร์ที่กำหนด (เช่น `AI Content Studio/`) เท่านั้น
- ห้ามแก้ `.obsidian/` Configuration หรือ Plugin Settings
- Markdown Read/Write, YAML Frontmatter, Wikilinks, Backlinks
- File Watcher + Incremental Indexing, Rename/Delete Detection
- Conflict Detection: ใช้ mtime + hash ก่อนเขียน; ถ้าไฟล์ถูกแก้ระหว่างนั้น → ไม่เขียนทับ สร้าง Conflict Record
- รองรับกรณี Vault อยู่บน Cloud Sync Folder (OneDrive/Dropbox) ซึ่ง File Event อาจซ้ำหรือมาช้า

## 4.17 MCP Gateway + Bridge

- Local STDIO ผ่าน `acs-mcp.exe` (Bridge)
- Streamable HTTP (optional, localhost only, ปิดค่าเริ่มต้น)
- Tool / Resource / Prompt Registration
- Authentication: Per-client Token
- Permission Scopes + Project Scopes ต่อ Client
- Rate Limiting ต่อ Client
- Audit Logging ทุก Tool Call (client_id, tool, args hash, result status)
- ไม่มี Public MCP Server

## 4.18 Permission & Policy Engine

Principal: `user`, `agent:{id}`, `client:{id}`, `plugin:{id}`

Permission เป็น Capability-based Scope แทน Level หยาบ ๆ:

```text
project:{project_id}:read
project:{project_id}:timeline:propose
project:{project_id}:asset:create
project:{project_id}:asset:delete      (ต้อง approval เสมอ)
service:{service_id}:execute
memory:{scope}:propose
egress:{provider_id}:level:{public|internal|confidential}
```

Policy เพิ่มเติม: Budget, Approval Required, Rate Limit, Time Window

ทุกการตัดสินใจของ Policy Engine ถูกบันทึกใน Audit Log

## 4.19 Skill System

Skill คือแพ็กเกจ "ความรู้วิธีทำงาน" ที่ AI โหลดมาใช้เมื่อเกี่ยวข้อง เช่น สูตรเขียน Hook คลิปสั้น, สไตล์การเล่าเรื่อง, กฎซับไตเติลภาษาไทย, Brand Voice

### ความต่างจากส่วนอื่น

| สิ่ง | คืออะไร | ตัวอย่าง |
|---|---|---|
| **Skill** | ความรู้ + คำสั่ง + Template (เป็นข้อความเป็นหลัก) | "Hook 3 วินาทีแรกสำหรับ TikTok" |
| Agent | บทบาทที่นำ Skill ไปใช้ | Scriptwriter |
| Workflow | ลำดับขั้นตอน | สคริปต์ → TTS → Timeline |
| Plugin / Service | ความสามารถที่เป็นโค้ด | TTS Adapter |

Skill อ้างถึง Workflow Template, Render Preset, Subtitle Style และ Tool ที่ต้องใช้ได้ แต่ **ไม่ให้สิทธิ์ใด ๆ เอง**

### Format (เข้ากันได้กับรูปแบบ SKILL.md)

```text
Skills/
└── short-hook-writer/
    ├── SKILL.md
    ├── references/          (เอกสารประกอบ — โหลดเมื่อจำเป็น)
    │   └── hook-patterns.md
    ├── templates/
    │   └── script-template.md
    ├── presets/             (เฉพาะ Studio: render/subtitle preset, workflow template)
    └── scripts/             (optional — ปิดการรันเป็นค่าเริ่มต้น)
```

```markdown
---
name: short-hook-writer
description: เขียน Hook 3 วินาทีแรกสำหรับคลิปสั้นแนวตั้ง ใช้เมื่อเขียนหรือรีวิวสคริปต์คลิปสั้น
studio:
  version: 1.2.0
  scope: global              # global | project
  applies_to: [scriptwriter, reviewer]
  requires_tools: [memory.search]
  input_schema: contracts://skills/script_brief/1.0
  output_schema: contracts://results/script_result/1.0
---
# Short Hook Writer
(คำสั่งและหลักการ...)
```

- `name` และ `description` ตามรูปแบบมาตรฐาน ส่วน `studio:` เป็นส่วนขยายที่เครื่องมืออื่นจะข้ามไป
- ทำให้นำ Skill ชุดเดียวกันไปใช้ใน AI Client อื่นที่รองรับ SKILL.md ได้ (ต้องตรวจกับแต่ละ Client ว่ารองรับแค่ไหน)
- Import Skill ที่มีอยู่แล้วจากเครื่องมืออื่น (เช่น Claude) เข้ามาได้โดยตรง

### Loading (Progressive Disclosure)

1. Agent เห็นเฉพาะ **Skill Index** (name + description) ของ Skill ที่ได้รับอนุญาต — ประหยัด Token
2. เมื่อเกี่ยวข้อง Agent เรียก `skill.load` เพื่อรับเนื้อหา SKILL.md
3. ไฟล์ใน `references/` โหลดเพิ่มเฉพาะเมื่อจำเป็น
4. Workflow Step **Pin Skill** ได้โดยตรง (ไม่ต้องให้ AI เลือกเอง) — แนะนำสำหรับงานที่ต้องการผลสม่ำเสมอ

### Sources & Lifecycle

- สร้างเองใน Skill Editor
- Import จาก Folder / Zip
- **Skill Proposal จาก AI:** หลัง Workflow Run ที่ผู้ใช้พอใจ AI เสนอสรุปเป็น Skill ใหม่หรืออัปเดต Skill เดิม → ผู้ใช้ดู Diff แล้วอนุมัติ
- Versioning: แก้ไขแล้ว Version เพิ่ม; Workflow Run Pin Version + Hash; Context Snapshot บันทึก Hash ของ Skill ที่ใช้
- Project Skill ชื่อเดียวกัน Override Global Skill

### Security

- Skill ที่ Import มา = **Untrusted Content** (อาจมี Prompt Injection) → แสดงเนื้อหาให้ตรวจก่อนเปิดใช้
- `requires_tools` เป็นแค่การประกาศ — สิทธิ์จริงมาจาก Permission Engine และต้องอนุมัติตอนติดตั้ง
- `scripts/` ไม่ถูกรันโดยค่าเริ่มต้น ถ้าเปิดต้องรันผ่าน Plugin Sandbox (WASM) หรือ Trusted Mode ที่ยืนยันเป็นราย Skill
- เมื่อส่ง Skill ให้ Client ภายนอก อยู่ภายใต้ Egress Policy เหมือนข้อมูลอื่น

### แชร์ Skill กับ AI Desktop Clients

- ผ่าน MCP: `skill.list`, `skill.get` (เปิดเป็น Resources/Prompts) — Client ภายนอกใช้ Skill ของ Studio ได้โดยไม่ต้องคัดลอก
- Export: คัดลอก Skill ไปยังโฟลเดอร์ Skill ของ Client ที่รองรับ (เมื่อผู้ใช้ยินยอม) — Studio ยังเป็น Source of Truth

### Built-in Skills เริ่มต้น (ตาม Use Case หลัก)

| Skill | ใช้กับ |
|---|---|
| `short-hook-writer` | Hook 3 วินาทีแรก (A) |
| `short-script` | โครงสคริปต์คลิปสั้น 15–90 วินาที (A) |
| `narrative-script` | สคริปต์เล่าเรื่องแบ่งฉาก (B) |
| `voiceover-direction` | จังหวะ น้ำเสียง การเว้นวรรคสำหรับ TTS (A, B) |
| `broll-planner` | วางภาพประกอบต่อฉาก + Prompt สร้างภาพ (A, B) |
| `thai-subtitle-style` | ตัดบรรทัด, ความยาวต่อบรรทัด, ไฮไลต์คำ (A, B) |
| `platform-specs` | ขนาด, ความยาว, Safe Zone ของแต่ละแพลตฟอร์ม (A, B) |

---

# 5. AI Desktop Integration — Level 2

## 5.1 Definition

Level 2 หมายถึง AI Desktop หลายตัวสามารถรับงานต่อเนื่องจากกันได้ผ่าน AI Content Studio โดย AI แต่ละตัวไม่ต้องเชื่อมต่อกันโดยตรง Studio เป็นผู้ควบคุม Task, Context, Artifacts และ Workflow ทั้งหมด

```text
Claude Desktop ──► Studio ──► ChatGPT Desktop ──► Studio ──► Gemini ──► Studio ──► Final Result
```

## 5.2 ข้อจำกัดจริงที่ต้องออกแบบรองรับ

1. **MCP เป็น Pull-based:** Studio ไม่สามารถสั่งให้ AI Desktop เริ่มทำงานเองได้ Client จะเรียก Tool ก็ต่อเมื่อผู้ใช้พิมพ์สั่งใน Client นั้น ดังนั้น "Dispatched" หมายถึง "พร้อมให้ Client ดึง" และ UI ต้องบอกผู้ใช้ว่า **ต้องไปเปิด Client ไหน และพิมพ์อะไร** (Studio ควรสร้างข้อความสั้นให้คัดลอกได้ เช่น "ตรวจงานที่ได้รับมอบหมายจาก AI Content Studio")
2. **ความสามารถของแต่ละ Client ต่างกัน:** บาง Client รองรับเฉพาะ Remote MCP (HTTPS) ไม่รองรับ Local STDIO ซึ่งขัดกับหลัก "No Public Server" — Client เหล่านั้นต้องใช้ Manual Handoff จนกว่าจะมีทางเลือกที่ปลอดภัย
3. **ไม่มีการรับประกันเวลาเสร็จ:** Task อาจรอเป็นชั่วโมงหรือหลายวัน ต้องมี `expires_at` และการแจ้งเตือน
4. **ไม่มีการรับประกันว่า Client ทำตาม Instruction:** ผลลัพธ์ต้องผ่าน Validation ทุกครั้ง

### เมื่อไรควรใช้ Desktop Handoff vs. API Agent

| ใช้ API Agent (อัตโนมัติ) เมื่อ | ใช้ Desktop Handoff เมื่อ |
|---|---|
| ต้องการทำงานอัตโนมัติไม่ต้องรอคน | ต้องการใช้ Subscription ของ Desktop App แทนการจ่าย API |
| ต้องควบคุม Model/Cost/Output Format อย่างแม่นยำ | ต้องการความสามารถเฉพาะของ Client (เครื่องมือ/ส่วนขยายของ Client) |
| Step อยู่กลาง Pipeline ที่ต้องเร็ว | ผู้ใช้ต้องการคุยโต้ตอบ/ปรับแต่งกับ AI ระหว่างทำงาน |

Workflow Engine ต้องรองรับให้ Step เดียวกันเลือกได้ว่าจะรันผ่าน API Agent หรือ Desktop Handoff

## 5.3 Handoff Task Contract (v1.1)

```json
{
  "schema_version": "1.1",
  "task_id": "ulid",
  "parent_task_id": null,
  "project_id": "ulid",
  "workflow_run_id": "ulid",
  "workflow_step_id": "ulid",
  "attempt": 1,
  "from": { "type": "studio", "id": "studio" },
  "to": { "type": "client", "id": "claude_desktop" },
  "task_type": "script_writing",
  "objective": "Write a documentary script",
  "instructions": ["..."],
  "context_snapshot_id": "ulid",
  "base_revision": 1042,
  "input_artifacts": [
    { "artifact_id": "ulid", "kind": "markdown", "sha256": "..." }
  ],
  "expected_output": {
    "format": "json",
    "schema_ref": "contracts://results/script_result/1.0"
  },
  "permission_scope": [
    "project:{project_id}:read"
  ],
  "constraints": {
    "project_access": "read_only",
    "max_iterations": 1
  },
  "budget": { "max_cost_usd": null, "max_tokens": null },
  "priority": 5,
  "status": "ready_for_handoff",
  "approval_policy": "before_dispatch",
  "idempotency_key": "string",
  "created_at": "2026-11-30T10:00:00Z",
  "expires_at": "2026-12-03T10:00:00Z",
  "trace_id": "string"
}
```

Enums (ต้องกำหนดครบใน Schema จริง):

- `status`: ดู §5.4
- `approval_policy`: `none` | `before_dispatch` | `before_accept` | `both`
- `constraints.project_access`: `none` | `read_only` | `propose_changes`
- `task_type`: ลงทะเบียนใน Registry พร้อม `schema_ref` ของผลลัพธ์ที่คาดหวัง

## 5.4 Task State Machine

```text
draft ──► waiting_approval ──► ready_for_handoff ──► claimed ──► submitted ──► validating ──► completed
                │                     │                 │            │              │
                ▼                     ▼                 ▼            ▼              ├──► needs_review ──► completed / rejected
            cancelled              expired          expired      (invalid) ──►      └──► rejected ──► (retry → new attempt) / failed
```

| From | To | Trigger | Actor |
|---|---|---|---|
| draft | waiting_approval | `approval_policy` มี before_dispatch | Studio |
| draft / waiting_approval | ready_for_handoff | ผู้ใช้อนุมัติ หรือไม่ต้องอนุมัติ | User / Studio |
| ready_for_handoff | claimed | Client เรียก `handoff.claim_task` | Client |
| claimed | ready_for_handoff | Lease หมดอายุโดยไม่มีผล | Studio |
| claimed | submitted | Client เรียก `handoff.submit_result` | Client |
| submitted | validating | อัตโนมัติ | Studio |
| validating | completed | Validated (+ อนุมัติถ้า before_accept) | Studio / User |
| validating | needs_review | Validator ไม่แน่ใจ | Studio |
| validating | rejected | Validation ไม่ผ่าน | Studio |
| rejected | ready_for_handoff (attempt+1) | Retry Policy อนุญาต | Studio |
| rejected | failed | เกิน Retry | Studio |
| any non-terminal | needs_user_input | Client ขอข้อมูลเพิ่ม (`handoff.request_input`) | Client |
| any non-terminal | cancelled | ผู้ใช้ยกเลิก | User |
| any non-terminal | expired | เลย `expires_at` | Studio |

Terminal States: `completed`, `failed`, `cancelled`, `expired`

**มีเพียง Studio เท่านั้นที่เปลี่ยนเป็น `completed` ได้**

## 5.5 Client Capability Registry

```json
{
  "client_id": "claude_desktop",
  "client_version": "x.y.z",
  "verified_at": "2026-11-30T10:00:00Z",
  "verified_by": "capability_probe_v1",
  "transport": ["stdio"],
  "capabilities": {
    "tools": true,
    "resources": true,
    "prompts": true,
    "sampling": false,
    "background_execution": false,
    "artifact_submission": true
  },
  "handoff_modes": ["mcp_pull", "manual"]
}
```

ตัวอย่างเป็นข้อมูลจำลองสำหรับอธิบาย Schema ไม่ใช่ความสามารถที่ยืนยันแล้วของ Client จริง

- ความสามารถต้องมาจาก **Capability Probe** (การทดสอบอัตโนมัติ/กึ่งอัตโนมัติ) ต่อ Client Version
- เมื่อ Client Version เปลี่ยน → สถานะ Capability เป็น `unverified` จนกว่าจะ Probe ใหม่
- ห้ามแสดงสถานะ Connected จนกว่าจะมี Tool Call สำเร็จจาก Client นั้นจริง

## 5.6 Target Clients (v1)

แยก **Harness** (โปรแกรมที่ผู้ใช้คุยด้วยและรัน Tool ได้) ออกจาก **Model** (โมเดลที่อยู่ข้างใน) เพราะความสามารถ MCP ขึ้นกับ Harness ไม่ใช่ Model
Client Record จึงมีทั้ง `harness` และ `model_label` เช่น `opencode + deepseek`

| Client | ประเภท | ช่องทางที่คาดว่าใช้ได้ (**ต้อง Probe ยืนยัน**) | Handoff Mode เริ่มต้น |
|---|---|---|---|
| **Claude Code (หลัก)** | Agent (CLI) | Local MCP (STDIO / HTTP), SKILL.md | `mcp_pull` |
| Claude Desktop | Chat App | Local MCP (STDIO) | `mcp_pull` |
| Cursor | Agent (IDE) | Local MCP | `mcp_pull` |
| Antigravity | Agent (IDE) | Local MCP (ตรวจตามเวอร์ชัน) | `mcp_pull` |
| OpenCode | Agent (CLI/TUI) | Local MCP | `mcp_pull` |
| ChatGPT Desktop | Chat App | คาดว่าเน้น Remote MCP (ต้องเข้าถึงผ่าน HTTPS) ซึ่งขัดกับหลัก No Public Server | `manual` (ถ้าใช้ Codex CLI อาจใช้ `mcp_pull` ได้) |
| Grok | Chat App | ยังไม่ทราบว่ามี Local MCP | `manual` |
| **DeepSeek ใน OpenCode** | Model ใน Harness | ใช้ Local MCP ของ OpenCode | `mcp_pull` |

ข้อสังเกต:

- **Agent-type Clients** (Claude Code, Cursor, Antigravity, OpenCode) สั่งครั้งเดียวแล้วทำวนเองได้ (list → claim → ทำงาน → submit) เหมาะกับ Handoff มากที่สุด ส่วน **Chat Apps** มักต้องสั่งทีละ Task
- Grok และ DeepSeek ใช้เป็น **API Provider** ใน AI Provider Hub ได้ด้วย (ทำงานอัตโนมัติเต็มรูปแบบโดยไม่ต้องผ่าน Desktop)
- Client แต่ละตัวมีรูปแบบไฟล์ Config ของ MCP ต่างกัน Client Adapter ต้องมี **Config Installer** ที่เขียน Config ให้เมื่อผู้ใช้ยินยอม (พร้อม Backup ไฟล์เดิม) หรือแสดงวิธีตั้งค่าแบบคัดลอกได้
- ลำดับการรองรับใน M4: Claude Code → Claude Desktop → OpenCode + DeepSeek → Cursor → Antigravity → ChatGPT / Grok (Manual)

**การตัดสินใจ (v2.3):**

- **Claude:** รองรับทั้งคู่ โดยให้ **Claude Code เป็นหลัก** เพราะทำงานแบบ Agent วนรับงานเองได้ และรองรับทั้ง MCP และ SKILL.md ส่วน Claude Desktop ใช้กับงานคุยหรือระดมไอเดีย
- **DeepSeek:** รันใน **OpenCode** เพราะ:
  - รองรับหลาย Provider โดยตรง ตั้งค่า DeepSeek ได้โดยไม่ต้องหลอก Endpoint
  - เป็น Agent ที่รองรับ Local MCP
  - อยู่ในรายการ Client อยู่แล้ว จึงใช้ Bridge และ Config ชุดเดียวกัน
  - ทางเลือกสำรอง: ให้ Claude Code ชี้ไปที่ Endpoint ของ DeepSeek ที่เข้ากันได้กับ Anthropic API (ต้องตรวจสอบ) — ใช้ได้ แต่บางฟีเจอร์ของ Claude Code อาจทำงานไม่ครบ
- ทั้งสองตัวต้องผ่าน Capability Probe ใน M0

---

# 6. MCP Tool Specification

Tool ทุกตัว: ตรวจ Permission + Project Scope, มี Input/Output Schema, Audit Log, Rate Limit

## Project Tools

- `project.list`, `project.get_overview`, `project.get_context`
- (`project.open` ใช้เฉพาะเมื่อผู้ใช้อนุญาต — การเปิด Project เปลี่ยน UI ของผู้ใช้)

## Timeline Tools

- `timeline.get`, `timeline.get_tracks`
- `timeline.validate_edit` (dry-run)
- `timeline.propose_edit` (สร้าง Proposal ไม่ใช่แก้ตรง)

## Asset Tools

- `asset.search`, `asset.get`, `asset.get_metadata`
- `asset.import` (จาก Artifact ที่ Client ส่งมา → เข้า Validation ก่อน)

## Memory Tools

- `memory.search`, `memory.get`
- `memory.propose` (ไม่ใช่ create ตรง)

## Service Tools

- `service.list`, `service.get`
- `service.estimate_cost`
- `service.execute` (ผ่าน Budget/Approval Policy → สร้าง Job)

## Job Tools

- `job.submit`, `job.status`, `job.cancel` (เฉพาะ Job ที่ Client นั้นสร้าง)

## Skill Tools

- `skill.list` (Index: name + description ตามสิทธิ์)
- `skill.get` / `skill.load` (เนื้อหา SKILL.md และไฟล์อ้างอิง)
- `skill.propose` (เสนอ Skill ใหม่หรือแก้ไข — ผู้ใช้ต้องอนุมัติ)

## Handoff Tools

- `handoff.list_assigned_tasks`
- `handoff.get_task`
- `handoff.get_context` (คืน Context Snapshot ตาม Permission)
- `handoff.claim_task` (ได้ Lease)
- `handoff.report_progress`
- `handoff.submit_artifact`
- `handoff.submit_result` (เปลี่ยนสถานะเป็น `submitted` เท่านั้น)
- `handoff.request_input` (ขอข้อมูลเพิ่มจากผู้ใช้)
- `handoff.request_revision` (เฉพาะ Task ประเภท Review — ขอให้ Task ต้นทางแก้ไข)

> เอา `handoff.complete_task` ออก — การปิดงานเป็นสิทธิ์ของ Studio หลัง Validation เท่านั้น

---

# 7. Database Architecture

## 7.1 Layout

| ไฟล์ | ขอบเขต | Writer |
|---|---|---|
| `%APPDATA%/AIContentStudio/app.db` | Global | Rust Core |
| `<project>.acsproj/project.db` | ต่อ Project | Rust Core |
| `%LOCALAPPDATA%/AIContentStudio/index/knowledge-index.db` | Derived | Python Worker |

เปิดใช้: WAL, Foreign Keys, Migrations (ต่อไฟล์), Explicit Indexes, FTS5, sqlite-vec (optional), `busy_timeout`

> ระวัง: ห้ามเปิด SQLite (WAL) ผ่าน Network Drive หรือโฟลเดอร์ที่ Cloud Sync อยู่ ให้ย้ายงานข้ามเครื่องด้วย Project Pack / Unpack (§3.5)

## 7.2 Core Tables

**app.db**

```text
workspaces, workspace_tabs, recent_projects, settings
providers, provider_models, provider_prices, provider_usage
services, service_manifests
plugins, plugin_permissions
skills, skill_versions, skill_proposals
desktop_clients, client_capabilities, client_tokens (hash only)
global_assets, global_asset_locations, global_asset_tags, collections
global_memory_index (metadata only)
vaults, vault_sync_state
jobs (global-scoped), job_attempts, job_events
audit_logs (append-only)
schema_migrations
```

**project.db**

```text
project_meta, project_settings, project_revisions, project_snapshots
timelines, tracks, clips, effects, keyframes
scenes, scene_word_timings
output_variants
voice_profiles, tts_renders, pronunciation_entries
project_skill_pins
edit_operations, edit_groups, edit_proposals
assets, asset_references, asset_locations, asset_provenance
jobs, job_dependencies, job_attempts, job_events
workflow_definitions (pinned version), workflow_runs, workflow_steps
agent_runs, agent_messages
context_snapshots
handoff_tasks, handoff_attempts, handoff_artifacts, handoff_events, handoff_approvals
memory_records (metadata; content in Markdown)
sync_conflicts
schema_migrations
```

## 7.3 Database Rules

- ULID เป็น Primary Key (เรียงตามเวลาได้)
- Timestamps เป็น UTC ISO-8601
- Foreign Keys + Explicit Indexes
- Migration แบบ Forward-only พร้อม **Backup อัตโนมัติก่อน Migrate** (แทน Rollback Script ซึ่งใน SQLite ทำได้ยาก)
- No Secrets, No Binary Media ใน Database
- Repository Pattern (ใน Rust)
- Optimistic Concurrency ผ่าน `version`/`revision` column
- Event/History Tables (`*_events`, `audit_logs`) เป็น Append-only และมี Retention Policy

---

# 8. Durable Job Queue

ใช้ SQLite Durable Queue ที่ Rust เป็นเจ้าของ ไม่จำเป็นต้องใช้ Redis/Celery

## 8.1 Unified State Model

```text
Workflow Run   : pending → running → (paused) → succeeded | failed | cancelled
   └─ Step     : pending → ready → running | waiting_external | waiting_approval → succeeded | failed | skipped | cancelled
        └─ Job : queued → leased → running → succeeded | failed | cancelled
                               └→ retry_scheduled → queued
```

- Step ที่เป็น Handoff อยู่ในสถานะ `waiting_external` และ **ไม่สร้าง Job ที่ถือ Worker** — รอ Event จาก Handoff Manager
- Step ที่รอผู้ใช้อยู่ในสถานะ `waiting_approval` — ไม่ใช่สถานะของ Job

## 8.2 Features

- Priority, Concurrency Control ต่อ Pool
- Retry Policy (Exponential Backoff + Jitter) แยกตามประเภท Error (Transient vs Permanent)
- Timeout, Cancellation (Cooperative + Hard Kill สำหรับ FFmpeg)
- Checkpoint สำหรับงานยาว
- Dependency
- Idempotency Key
- Crash Recovery ผ่าน Lease + Heartbeat
- Dead Letter (Failed Jobs ที่ตรวจดู/รันใหม่ได้)

## 8.3 Worker Pools

| Pool | Executor | Concurrency เริ่มต้น |
|---|---|---|
| llm | Python | 4 |
| image / video gen | Python | 2 |
| tts / stt | Python | 2 |
| local_ml | Python | 1 (GPU/CPU bound) |
| render | Rust → FFmpeg | 1 |
| media_analysis (probe, thumbnail, proxy, waveform) | Rust → FFmpeg | 2 |

## 8.4 External Paid Calls — Retry Safety

- งานที่ "ส่ง Request ไปแล้วแต่ไม่รู้ผล" (Timeout หลังส่ง) ห้าม Retry อัตโนมัติถ้า Provider ไม่รองรับ Idempotency — ให้สถานะ `needs_review` เพื่อป้องกันการเรียกเก็บเงินซ้ำ
- ใช้ Provider-side Idempotency Key เมื่อรองรับ
- งาน Async ของ Provider (เช่น Video Gen ที่คืน Job ID) ต้องเก็บ Remote Job ID เพื่อ Resume การ Poll หลัง Crash

---

# 9. Workflow Engine

Workflow Definition เป็น **DAG** ที่มี Node พิเศษสำหรับ Loop แบบจำกัดรอบ

## 9.1 Node Types

- `task` (API Agent / Service / Local Tool)
- `handoff` (Desktop Client)
- `approval` (Human)
- `condition` (Branch)
- `parallel` / `join`
- `loop` (Bounded: `max_iterations`, `exit_condition`) — Runtime จะ Unroll เป็น Iteration ที่บันทึกแยกกัน ทำให้ Graph ที่ถูกบันทึกยังเป็น DAG

## 9.2 Example

```text
Start
  │
  ▼
┌──────────── loop (max 3, exit when review.approved) ─────────────┐
│  Generate/Rewrite Script ──► Review Script                       │
└──────────────────────────────────────────────────────────────────┘
  │
  ▼
Approval (User) ──► Visual Direction ──► parallel ┬─► TTS
                                                  └─► Asset Creation
                                                         │
                                                       join
                                                         │
                                                         ▼
                                          Assemble Timeline (Edit Proposal)
                                                         │
                                                         ▼
                                                     QA Review
                                                         │
                                                         ▼
                                                      Export
```

## 9.3 Requirements

- Conditional Branches, Parallel Tasks, Bounded Loops
- Retry ต่อ Step, Human Approval
- Failure Recovery: Resume จาก Step ที่ล้มเหลวโดยไม่รัน Step ที่สำเร็จแล้วซ้ำ
- **Versioned Workflow Definitions:** Run ที่เริ่มแล้วผูกกับ Version เดิมเสมอ (Pin)
- Workflow Cancellation
- ประมาณการค่าใช้จ่ายต่อ Workflow Run และ Budget แบบ Optional (ตาม Cost Policy)
- Templates สำเร็จรูปสำหรับ Use Case หลัก

---

# 10. Knowledge Architecture

## 10.1 Storage Structure

Internal Knowledge Base (Studio เป็นเจ้าของ):

```text
Knowledge/
├── Global/
├── AI-Memory/
│   └── Global/
└── Templates/
```

Project Knowledge อยู่ใน Project Package:

```text
MyVideo.acsproj/knowledge/
├── Story/
├── Research/
├── Production/
├── Notes/
└── AI-Memory/
    └── Sessions/
```

External Obsidian Vault: Read-only โดยค่าเริ่มต้น เขียนได้เฉพาะโฟลเดอร์ที่ผู้ใช้อนุญาต

## 10.2 Retrieval Pipeline

```text
Task / User Request
    ↓
Scope Resolution (project, vaults, permission, egress policy)
    ↓
Query Building (keywords + optional embedding)
    ↓
Hybrid Search (FTS5 + Vector) 
    ↓
Ranking (recency, scope priority, approved > proposed)
    ↓
Deduplication
    ↓
Context Builder (mark sources, mark untrusted)
    ↓
Token Budget Check
    ↓
Context Snapshot (stored by Rust)
    ↓
AI Provider / Desktop Handoff
```

## 10.3 Thai Language Support

- FTS5 tokenizer มาตรฐาน (`unicode61`) **ไม่ตัดคำภาษาไทย** เพราะภาษาไทยไม่มีช่องว่างระหว่างคำ ทำให้ค้นหาคำย่อยไม่เจอ
- ทางเลือก (ตัดสินใน ADR):
  1. Pre-segmentation ก่อน Index (เช่น ICU Word Break หรือ Thai Word Segmenter) แล้วเก็บคอลัมน์ที่คั่นด้วยช่องว่าง
  2. FTS5 `trigram` tokenizer (ค้นหาแบบ Substring ได้ แต่ Index ใหญ่และ Query ต้องยาว ≥ 3 ตัวอักษร)
  3. Hybrid: Segmentation + Vector Search
- ต้องมีชุด Test Query ภาษาไทยเป็น Acceptance Test
- Embedding Model ต้องรองรับภาษาไทย และบันทึก `embedding_model` + `version` ในทุก Vector; เปลี่ยน Model → Re-index

---

# 11. Hybrid Asset Storage

| ประเภท | Path |
|---|---|
| Global Assets | `%USERPROFILE%/AIContentStudio/Library/assets/` (ผู้ใช้เปลี่ยนได้) |
| Project Assets | `<project>.acsproj/assets/` |
| External | เก็บเป็น Reference (Path + Hash + Size + mtime) |
| Snapshots | `<project>.acsproj/snapshots/` |
| Cache (Proxy/Thumbnail/Waveform) | `%LOCALAPPDATA%/AIContentStudio/cache/<project_id>/` — ต่อเครื่อง, ลบได้, สร้างใหม่ได้ |

- SHA-256 สำหรับ Duplicate Detection (คำนวณใน Background)
- External Asset ที่หาย: ค้นหาใหม่ด้วย Hash/ชื่อไฟล์ (Relink)
- Snapshot ใช้ Hard Link / Reference ถ้าเป็นไปได้ เพื่อไม่ให้เปลืองพื้นที่
- Path ทั้งหมดรองรับ Unicode (ชื่อไฟล์ภาษาไทย) และ Long Path (> 260 ตัวอักษร)

Garbage Collection ต้องตรวจ: Active Project References, Workflow, Job, Handoff, Snapshot References และ Global Asset Ownership — และย้ายเข้า Trash ก่อนลบจริง

---

# 12. Plugin and Service SDK

## 12.1 Runtime

- Plugin ทำงานใน **WASM Sandbox** (Wasmtime / Extism) เป็นค่าเริ่มต้น
- Plugin ไม่มีสิทธิ์เข้าถึง File System, Network, Process โดยตรง — ใช้ผ่าน Host Functions ที่ตรวจ Permission
- Network Access ต้องประกาศ Allowed Hosts ใน Manifest
- Plugin ที่ต้องใช้ Native Code / Python ต้องเป็นระดับ **"Trusted Plugin"** ที่ผู้ใช้ติดตั้งด้วยการยืนยันชัดเจน และรันเป็น Process แยก

## 12.2 Manifest

```json
{
  "plugin_id": "image_generator",
  "name": "Image Generator",
  "version": "1.0.0",
  "sdk_version": "1.0",
  "runtime": "wasm",
  "category": "image",
  "capabilities": ["image_generation"],
  "permissions": ["asset:create"],
  "network": { "allowed_hosts": ["api.example.com"] },
  "secrets": ["example_api_key"],
  "cost_model": { "unit": "image", "estimated_usd": 0.04 },
  "input_schema": { "$ref": "..." },
  "output_schema": { "$ref": "..." },
  "signature": "..."
}
```

ข้อกำหนด: Permission-based, Sandboxed, Versioned SDK, Schema Validation, Timeout, Memory Limit, Cost Limit, Error Handling, Audit Logging, Signature Verification

---

# 13. Security Architecture

## 13.1 Secrets

- ใช้ Windows Credential Manager (หมายเหตุ: Credential Blob มีขนาดจำกัด — Token ยาวมากต้องแบ่งเก็บหรือเข้ารหัสด้วย DPAPI แล้วเก็บไฟล์)
- ห้ามเก็บ API Keys ใน: SQLite, Project Files, Logs, Plain-text Config, Context Snapshot, Crash Report
- Python Worker ไม่ถือ Secret ถาวร — ขอจาก Rust ต่อ Request
- Log Redaction อัตโนมัติสำหรับ Pattern ที่ดูเหมือน Key

## 13.2 Permissions

ดู §4.18 (Capability-based Scopes ต่อ Principal)

## 13.3 AI Security

- AI ห้ามเข้าถึง Database, ไฟล์ระบบ, Shell โดยตรง
- AI ห้ามอ่าน Project ที่ไม่มีสิทธิ์
- AI ห้ามลบ Asset โดยไม่มี Approval
- AI ต้องส่ง Edit Proposal ก่อนแก้ Timeline และ Memory Proposal ก่อนสร้าง Memory
- ทุกการดำเนินการมี Audit Log

## 13.4 Prompt Injection Defense

ข้อมูลจากไฟล์ภายนอก, เว็บ, Obsidian Notes, ผลลัพธ์จาก AI Client อื่น = **Untrusted Input เสมอ**

กลไก:

- Context Packager แยกส่วน Instruction (จาก Workflow/User) กับ Content (Untrusted) อย่างชัดเจน
- Tool Call ที่มีผลข้างเคียง (เขียน, ลบ, ใช้เงิน, ส่งข้อมูลออก) ที่ถูกกระตุ้นระหว่างประมวลผล Untrusted Content ต้องผ่าน Policy Check และ Approval ตามระดับความเสี่ยง
- จำกัด Tool ต่อ Step ให้น้อยที่สุด (Least Privilege)
- ผลลัพธ์จาก Client หนึ่งที่ส่งต่อให้อีก Client ห้ามถูกนำไปเป็น Instruction โดยไม่ผ่าน Workflow Definition

## 13.5 Data Egress Policy

- ข้อมูลแบ่งระดับ: `public` / `internal` / `confidential` (ตั้งได้ต่อ Project, Folder, Note, Asset)
- ผู้ใช้กำหนดต่อ Provider/Client ว่ารับข้อมูลได้ถึงระดับใด
- Context Packager ปฏิเสธการรวมข้อมูลที่เกินระดับ และแจ้งผู้ใช้
- Audit Log บันทึกว่าข้อมูลใดถูกส่งไปที่ใด (อ้างอิง Context Snapshot)

## 13.6 Handoff Security

ทุก Handoff ต้องมี: Task Scope, Project Scope, Client Identity (Token), Permission Scope, Context Snapshot, Artifact Validation (type/size/hash, ห้ามไฟล์ Executable), Audit Event

## 13.7 Local Attack Surface

- ไม่เปิด Port สาธารณะ; ถ้าเปิด HTTP ต้อง bind `127.0.0.1` + Token + ตรวจ `Origin`
- Named Pipe ตั้ง ACL เฉพาะ User ปัจจุบัน
- Tauri: เปิดเฉพาะ Commands ที่จำเป็น (Capabilities/Permissions ของ Tauri 2), ตั้ง CSP เข้มงวด, ไม่โหลด Remote Content ใน WebView หลัก
- Markdown/HTML จาก Note หรือ AI ต้อง Sanitize ก่อน Render ใน UI

## 13.8 Distribution Security (ใช้ส่วนตัว)

- ไม่บังคับ Code Signing ใน v1 (ยอมรับคำเตือน SmartScreen ได้)
- ดาวน์โหลด FFmpeg, whisper และโมเดลจากแหล่งทางการเท่านั้น และตรวจ SHA-256 ที่ Pin ไว้
- ยังควรทำ Dependency Vulnerability Scan ใน CI เพราะแอปเชื่อมต่อ Network และรัน Binary ภายนอก
- Backup: ใช้คนเดียวบนเครื่องเดียว จึงต้องมี Backup ของ Projects / Skills / Knowledge ไปยัง Drive อื่นหรือ Cloud ที่ผู้ใช้เลือก (Basic ใน M1, เต็มรูปแบบใน M6)

---

# 14. UI Architecture

```text
┌──────────────────────────────────────────────────────────┐
│ Top Bar / Workspace / Project Tabs / Credit & Cost Badge │
├──────────┬──────────────────────────────┬────────────────┤
│ Sidebar  │  Main Workspace              │ AI Panel       │
│          │                              │                │
│ Projects │  Preview                     │ Assistant      │
│ Assets   │  Timeline                    │ Inspector      │
│ Knowledge│                              │ Context        │
│ Agents   │                              │ Proposals      │
├──────────┴──────────────────────────────┴────────────────┤
│ Bottom Panel: Jobs / Handoff / Render / Logs             │
└──────────────────────────────────────────────────────────┘
```

## 14.1 Collaboration Center

หน้าจอ: Client Manager, Capability Viewer, Task Board, Workflow Builder, Handoff Inbox, Artifact Comparison (Diff ระหว่างผลลัพธ์หลาย AI), Activity Log

ผู้ใช้ต้องเห็น:

- Client ที่เชื่อมต่อ (ยืนยันแล้ว) / ใช้ Manual Handoff
- Task ที่รอ Client ดึงงาน **พร้อมคำแนะนำว่าต้องไปทำอะไรใน Client ไหน**
- Task ที่รอผู้ใช้ / ล้มเหลว / รอตรวจสอบ
- ค่าใช้จ่ายสะสมของ Workflow Run

## 14.2 UX Rules

- ห้ามแสดงสถานะ Connected หากยังไม่ได้ตรวจสอบจริง
- ทุก Proposal (Edit / Memory) ต้องแสดง Diff ก่อนอนุมัติ
- ทุกงานยาวมี Progress + Cancel
- รองรับ UI ภาษาไทยและอังกฤษ (i18n ตั้งแต่ M1)
- Keyboard Shortcuts สำหรับ Timeline (J/K/L, I/O, Split ฯลฯ)

---

# 15. Performance Requirements

Reference Hardware มี 2 Profile (ต้องใส่สเปกจริง):

- **Profile G:** เครื่องที่มี NVIDIA GPU
- **Profile C:** เครื่อง Intel ที่ไม่มี NVIDIA (CPU + การ์ดจอออนบอร์ด Intel, Encode ด้วย Quick Sync)

ค่าในตารางเป็นของ Profile G เว้นแต่จะระบุไว้ Profile C ต้องผ่านทุกข้อโดยใช้ Proxy ยกเว้นค่า Export และถอดเสียงที่แยกไว้

| Metric | Target |
|---|---|
| Cold Startup (UI interactive, ไม่รวม Python) | ≤ 3 s |
| Python Worker Ready (first AI action) | ≤ 5 s |
| UI Interaction P95 | < 100 ms |
| Project Open P95 (500 clips) | < 2 s |
| Timeline Scroll/Zoom (1,000 clips) | ≥ 55 fps |
| Scrub to Frame (proxy) P95 | < 150 ms |
| Playback 1080p30, 3V+2A tracks (proxy) | dropped frames < 1% |
| Playback 1080×1920 (9:16) 30fps, 3V+2A + Subtitle (proxy) | dropped frames < 1% |
| Export คลิปสั้น 60 วินาที 1080×1920 — Profile G (NVENC) | ≤ 45 s |
| Export คลิปสั้น 60 วินาที 1080×1920 — Profile C (Quick Sync) | ≤ 90 s |
| Pack / Unpack Project 2 GB | ≤ 60 s (ไม่รวมเวลาอัปโหลด/ดาวน์โหลด) |
| ถอดเสียง/Alignment เสียง 60 วินาที — Profile G | ≤ 15 s |
| ถอดเสียง/Alignment เสียง 60 วินาที — Profile C | ≤ 90 s (หรือใช้ Cloud STT) |
| สร้างเสียง TTS สคริปต์ 60 วินาที (Edge TTS) | ≤ 20 s |
| Asset Search P95 (10k assets) | < 300 ms |
| Knowledge Search P95 (10k notes) | < 500 ms |
| Autosave | ≤ 1 s after idle, ไม่ทำให้ UI กระตุก |
| Idle Memory (1 project open) | < 800 MB |

ข้อกำหนดเพิ่มเติม: Timeline Virtualization, Background Thumbnail/Waveform, Proxy Media, Lazy Asset Loading, Incremental Indexing, Background Rendering, Worker Memory Limits

Performance Target ต้องผ่าน Benchmark อัตโนมัติใน CI (หรือ Nightly) บน Hardware ที่ระบุ

---

# 16. Repository Structure

```text
ai-content-studio/
├── apps/
│   └── desktop/
│       ├── src/                    (React)
│       │   ├── app/
│       │   ├── components/
│       │   ├── features/
│       │   │   ├── workspace/ projects/ editor/ timeline/ preview/
│       │   │   ├── assets/ ai/ agents/ collaboration/ workflows/
│       │   │   ├── knowledge/ settings/
│       │   ├── generated/          (codegen from contracts — do not edit)
│       │   └── stores/
│       └── src-tauri/              (thin shell: wiring, commands → crates)
│
├── crates/
│   ├── core-app/                   (composition root, supervisor)
│   ├── contracts/                  (generated from packages/contracts)
│   ├── storage/                    (sqlite, migrations, repositories)
│   ├── project/                    (project package, workspace)
│   ├── timeline/                   (time model, edit ops, proposals)
│   ├── preview/
│   ├── render/                     (ffmpeg orchestration)
│   ├── assets/
│   ├── queue/
│   ├── workflow/
│   ├── handoff/
│   ├── desktop-integration/
│   ├── policy/                     (permissions, budget, egress)
│   ├── mcp-gateway/
│   ├── mcp-bridge/                 (acs-mcp.exe)
│   ├── knowledge-files/            (markdown, frontmatter, vault watcher)
│   ├── plugin-host/                (wasm)
│   ├── skills/                     (skill library, SKILL.md parser, install policy)
│   └── event-bus/
│
├── python/
│   └── ai-worker/
│       └── src/ai_worker/
│           ├── rpc/                (pipe client, job lease loop)
│           ├── contracts/          (generated)
│           ├── providers/
│           ├── agents/
│           ├── context/
│           ├── validators/
│           ├── knowledge/          (indexer, retriever, thai segmentation)
│           └── services/
│
├── packages/
│   ├── contracts/                  (JSON Schema — SINGLE SOURCE OF TRUTH)
│   ├── ui/
│   └── plugin-sdk/
│
├── plugins/builtin/
├── skills/builtin/                 (built-in skills — SKILL.md)
├── migrations/
│   ├── app/
│   └── project/
├── docs/
│   ├── architecture/ contracts/ database/ security/ workflows/
│   ├── adr/
│   └── development/                (รวม AI-assisted development process)
├── tests/
│   ├── integration/ e2e/ performance/ security/
│   └── fixtures/                   (media samples, thai text corpus)
├── scripts/
├── CLAUDE.md
└── .claude/
    ├── agents/
    └── rules/
```

---

# 17. Development Process

รายละเอียด AI-assisted Development (Roles, Rules, Responsibilities) ย้ายไปที่ `docs/development/ai-assisted-development.md` และสรุปกฎสำคัญไว้ใน `CLAUDE.md`

กฎที่ต้องคงไว้:

1. อ่าน Architecture, Contracts, Data Ownership Matrix ก่อนแก้โค้ด
2. ห้ามเปลี่ยน Contract โดยไม่มี Impact Analysis + ADR (ถ้าเป็น Breaking Change)
3. ทุก Database Change ต้องมี Migration + Test
4. ห้ามใช้ Mock แทน Integration จริงแล้วรายงานว่าเสร็จ
5. Placeholder ต้องมี `TODO(issue-id)` และแสดงใน Feature Status
6. ทดสอบ Failure Recovery สำหรับทุก Module ที่ถือ State

---

# 18. Development Roadmap

## M0 — Technical Spikes (ลดความเสี่ยงก่อน)

- Preview Engine Prototype (เทียบ Option A/B/C ตาม §4.4)
- Tauri ↔ Rust ↔ Python Sidecar ผ่าน Named Pipe + Packaging ทดลองบน Windows สะอาด
- MCP Bridge ↔ Claude Desktop (หรือ Client อื่นหนึ่งตัว) end-to-end: เรียก Tool ได้จริง
- Thai FTS Prototype
- Contract Codegen Pipeline (Schema → Rust/Python/TS) ใน CI
- Edge TTS ภาษาไทย: คุณภาพเสียง, Word Boundary ใช้ได้หรือไม่, Rate Limit
- whisper ภาษาไทยบนทั้ง 2 เครื่อง: ความแม่นยำ Word Timing และความเร็ว
- Project Pack / Unpack ระหว่าง 2 เครื่อง + ตรวจจับงานที่แก้คนละทาง
- TTS Bake-off เสียงไทย: Edge TTS เทียบกับตัวสำรอง (§4.15.1)
- Capability Probe: Claude Code และ OpenCode + DeepSeek เรียก MCP Bridge ได้จริง

Exit Criteria: มี ADR-001 ถึง ADR-006 ที่ตัดสินจากผล Spike พร้อมตัวเลข

## M1 — Foundation

Tauri + React, Rust Core, Storage (app.db/project.db), Workspace, Project Package + Pack/Unpack, Asset Import + Metadata, Media Preview (single clip), Autosave, Crash Recovery, Basic Permission Engine, Job Queue, Logging/Tracing, i18n

Exit Criteria: เปิด/สร้าง/ปิด Project ได้, Kill Process ระหว่างแก้ไขแล้วเปิดใหม่ข้อมูลไม่หาย (ทดสอบอัตโนมัติ)

## M2 — Vertical Slice: คลิปสั้นด้วย AI (Use Case A)

- Timeline พื้นฐาน + Scene Model (Video/Image/Audio/Subtitle Tracks, Trim/Split/Move, Undo/Redo)
- AI Provider Hub (2 Providers เช่น Aggregator แบบ OpenRouter + Provider ตรง 1 ราย) + Cost Tracking
- TTS: Edge TTS (หลัก) + TTS API อีก 1 ราย + Voice Profile + Pronunciation Dictionary
- STT Word Timing / Alignment (Cloud หรือ Local Option)
- Hardware Detection + การเลือก Encoder อัตโนมัติ
- Workflow สำเร็จรูป: หัวข้อ → สคริปต์คลิปสั้น → TTS → Word Timing → ภาพประกอบต่อฉาก → ประกอบ Timeline (Edit Proposal) → ซับไตเติลไทยไฮไลต์คำ → Export 9:16
- Platform Render Presets + Safe Zone Overlay
- Skill พื้นฐาน (Instructions-only, Built-in 3–4 ตัว) ที่ Workflow Pin ได้
- Render Queue + Export

Exit Criteria: สร้างคลิปสั้น 9:16 ความยาว 60 วินาทีจากหัวข้อจนได้ MP4 ที่พร้อมอัปโหลด ภายในแอป แก้ไขผลของ AI ได้ทีละฉาก และ Export ได้ทั้งบนเครื่อง G และเครื่อง C

## M3 — AI Ecosystem

Agent Runtime, Workflow Engine เต็มรูปแบบ (Branch/Parallel/Loop/Approval), Service Registry, MCP Gateway + Bridge (Read Tools + Proposals + Skill Tools), Context Packager, Result Validator, Budget/Egress Policy, Skill System เต็มรูปแบบ (Editor, Import, Skill Proposal), Workflow สำหรับคลิปแนวเล่าเรื่อง (Use Case B), Local ML Pack (optional), Output Variants 9:16 ↔ 16:9 + AI Reframe, Batch Export ทุกแพลตฟอร์ม, Sidecar Export (SRT / VTT, Audio-only, Thumbnail)

Exit Criteria: AI Desktop ภายนอกอ่าน Project และส่ง Edit Proposal ได้ผ่าน Permission; Workflow ที่ Crash ระหว่างทาง Resume ได้

## M4 — Desktop Collaboration (Level 2)

Desktop Integration Hub, Capability Probe, Handoff Manager, Client Adapters + Config Installer, Task Board, Handoff Inbox, Manual Handoff, MCP-pull Handoff, Artifact Comparison — รองรับ Client ตามลำดับใน §5.6

Exit Criteria: Workflow ที่มี Step ส่งงาน Client A → Validation → Client B → Validation → Timeline ทำงานจริงทั้งแบบ MCP และ Manual

## M5 — Knowledge System

Obsidian Integration, Internal KB, Memory Proposals, Hybrid Search (Thai), Context Retrieval, Conflict Detection

Exit Criteria: AI ดึงข้อมูลจาก Knowledge Base ตาม Project Scope ได้, Thai Query Test Set ผ่านเกณฑ์ Recall ที่กำหนด

## M6 — Production

Plugin SDK (WASM), Advanced Editing (Transitions/Effects/Keyframes ครบ), Vision Indexing, Security Review, Performance Optimization, Installer + Update Script, Backup/Restore, Skill Scripts (Sandboxed), Documentation

Exit Criteria: ติดตั้งบน Windows สะอาด, อัปเดต, Backup/Restore ได้, ผ่าน Security Review และ Performance Benchmark ทั้งหมด

---

# 19. Architecture Decision Records

## Priority 1 — ต้องตัดสินก่อนเขียนโค้ด Production (M0)

| ADR | Title |
|---|---|
| ADR-001 | Process Model & Rust/Python Boundary (รวม Data Ownership) |
| ADR-002 | Database Layout (app.db + project.db) & Project Package Format |
| ADR-003 | Timeline Data Model & Time Representation |
| ADR-004 | Preview Engine |
| ADR-005 | Contract Single Source of Truth & Codegen |
| ADR-006 | IPC Transport (Named Pipe, Auth, Versioning) |

## Priority 2 — ก่อน Milestone ที่เกี่ยวข้อง

| ADR | Title |
|---|---|
| ADR-007 | Asset Storage Strategy |
| ADR-008 | Durable Job Queue & Unified State Model |
| ADR-009 | AI Provider Abstraction, Routing & Cost Control |
| ADR-010 | Workflow Engine (DAG + Bounded Loop) |
| ADR-011 | Permission & Policy Model (Capability Scopes, Egress) |
| ADR-012 | MCP Gateway, Bridge & Transports |
| ADR-013 | Desktop Client Integration: Capability Probe & Handoff Modes |
| ADR-014 | Handoff Task Contract & State Machine |
| ADR-015 | Artifact Transfer & Validation |
| ADR-016 | Knowledge & Memory: Files as Source of Truth, Obsidian Write Policy |
| ADR-017 | Thai Text Search & Rendering |
| ADR-018 | Plugin Runtime & Security (WASM) |
| ADR-019 | Python Runtime & Local ML Pack (optional) |
| ADR-020 | FFmpeg Build Selection & Hardware Encoding (ใช้ส่วนตัว) |
| ADR-021 | Installer & Update (ใช้ส่วนตัว — ลดขอบเขต) |
| ADR-022 | Observability (Logs, Tracing, Crash Reporting) |
| ADR-023 | Skill System (Format, Loading, Versioning, Security, MCP Sharing) |
| ADR-024 | Scene Model, Word Timing & Output Variants |
| ADR-025 | Hardware Profiles & Project Pack/Unpack ข้ามเครื่อง |
| ADR-026 | TTS Provider Abstraction (Edge TTS หลัก, Azure สำรอง, Fallback, Cache) |
| ADR-027 | Cost Policy & Credit Exhaustion Handling |

> ADR จาก v2.0 ที่ถูกรวม: Multi-Desktop AI Integration + Client Capability Registry + Manual/Automated Handoff → ADR-013; Cross-Client Task Handoff + Handoff Task Contract → ADR-014; Cross-Client Workflow Orchestration → ADR-010; Shared AI Workspace / Desktop Extension Packaging → ประเมินใน ADR-012/013

ADR แต่ละฉบับต้องระบุ: Context, Decision, Alternatives, Consequences, Implementation Notes, **Status** (proposed/accepted/superseded) และ **Evidence** (ผล Spike / Benchmark)

---

# 20. Definition of Done

Feature จะถือว่าเสร็จเมื่อ:

- Implementation ใช้งานได้จริงผ่าน UI และ/หรือ API (ไม่ใช่แค่ UI แสดงผล)
- Contract ผ่าน Validation และ Codegen ตรงกับ Schema
- มี Unit Tests และ Integration Tests ตามความเหมาะสม
- มี Error Handling (Error Code ตาม Taxonomy + ข้อความที่ผู้ใช้เข้าใจ)
- มี Logging พร้อม Correlation ID
- มี Documentation
- ผ่าน Security Review ตามระดับความเสี่ยง
- ผ่าน Acceptance Criteria
- ไม่มี Critical Placeholder
- มี Recovery Strategy สำหรับงานที่ถือข้อมูลสำคัญ (และมี Test)
- ไม่ทำให้ Performance Benchmark ถดถอยเกินเกณฑ์

---

# 21. Final Architecture Rules

1. Studio เป็นเจ้าของ Project และ Workflow
2. **Rust Core เป็นผู้เขียนข้อมูลถาวรเพียงผู้เดียว**
3. AI ทุกตัวทำงานผ่าน Contract
4. Agent ห้ามแก้ไข Database หรือไฟล์โดยตรง
5. AI Desktop ภายนอกเข้าถึงเฉพาะข้อมูลที่ได้รับอนุญาต (Scope + Egress Policy)
6. Handoff Manager เป็นเจ้าของ Task Lifecycle; **มีเพียง Studio ที่ปิดงานเป็น completed ได้**
7. Task ต้องมี Context Snapshot และ Base Revision
8. Result ต้องผ่าน Validation ก่อนรับเข้าระบบ
9. Timeline แก้ผ่าน Edit Proposal; Memory สร้างผ่าน Memory Proposal
10. Asset ต้องผ่าน Asset Manager และมี Provenance
11. Memory ต้องมี Source Reference
12. Plugin ต้องมี Permission และ Sandbox
13. Queue ต้องรองรับ Crash Recovery และห้ามเรียกเก็บเงินซ้ำจากการ Retry
14. ระบบต้องทำงานได้แม้ไม่มี Desktop AI ภายนอก และแม้ไม่มี Internet (ฟีเจอร์ที่ไม่ใช้ AI)
15. Client ที่ไม่รองรับ Local MCP ต้องมี Manual Handoff
16. ห้ามผูก Architecture กับ AI Vendor รายใดรายหนึ่ง
17. ห้ามแสดงสถานะที่ยังไม่ได้ตรวจสอบจริง
18. Skill ให้ความรู้ ไม่ให้สิทธิ์ — สิทธิ์มาจาก Permission Engine เท่านั้น

---

# 22. Product Success Criteria

AI Content Studio จะถือว่าบรรลุเป้าหมายหลักเมื่อ:

- ผู้ใช้สร้างวิดีโอตาม Primary Use Case ตั้งแต่หัวข้อจนถึงไฟล์ Export ได้ภายในแอปเดียว (วัดเวลาเทียบกับ Workflow เดิมของผู้ใช้)
- ใช้ AI ได้อย่างน้อย 2 Provider และสลับได้โดยไม่ต้องแก้ Workflow
- สร้าง Workflow ที่มี AI หลายตัวทำงานต่อเนื่องกันได้ และ Resume ได้หลัง Crash
- เชื่อมต่อ AI Desktop ภายนอกผ่านช่องทางที่ Client รองรับได้ (อย่างน้อย 1 Client ผ่าน MCP และทุก Client ผ่าน Manual)
- ส่ง Task และรับผลลัพธ์กลับพร้อม Validation ได้
- เปรียบเทียบผลลัพธ์จาก AI หลายตัวได้
- จัดการ Asset แบบ Hybrid ได้
- ใช้ Obsidian และ Internal Knowledge Base ร่วมกันได้ รวมถึงค้นหาภาษาไทยได้ถูกต้อง
- AI ใช้ Memory ระยะยาวโดยไม่ต้องส่งข้อมูลทั้งหมดทุกครั้ง
- ระบบกู้คืนงานได้เมื่อเกิดความผิดพลาด
- ผู้ใช้ควบคุมข้อมูล ค่าใช้จ่าย และสิทธิ์ของ AI ได้ และเห็นว่าข้อมูลใดถูกส่งออกไปที่ใด

---

# Appendix A — Decisions (ตอบแล้ว 2026-11-30)

| # | คำถาม | คำตอบ | ผลต่อเอกสาร |
|---|---|---|---|
| 1 | Primary Use Case | คลิปสั้น + คลิปแนวเล่าเรื่อง | §1.1, §4.3 Scene Model, §4.5 Presets, M2 |
| 2 | ขายหรือใช้ส่วนตัว | ใช้ส่วนตัว | §3.4, §13.8, ADR-020/021 ลดขอบเขต |
| 3 | Local ML | เป็นตัวเลือกเสริม (เช่น ถอดเสียง) | §3.3 Local ML Pack |
| 4 | AI Desktop ที่ต้องรองรับ | Claude, Antigravity, Cursor, Grok, ChatGPT, OpenCode, DeepSeek + Harness | §5.6 |
| 5 | ระบบ Skill | เพิ่ม | §4.19, §6 Skill Tools, ADR-023 |
| 6 | การ์ดจอ | มี 2 เครื่อง: มี NVIDIA 1 เครื่อง ไม่มี 1 เครื่อง | §3.5, §15, ADR-025 |
| 7 | แพลตฟอร์ม | TikTok, Reels, Shorts และ YouTube แนวนอน ทั้งหมด | §4.3 Output Variants, §4.5 Presets |
| 8 | TTS | เลือกได้หลายเจ้า, Edge TTS เป็นหลัก (ฟรี) | §4.15.1, ADR-026 |
| 9 | Claude / DeepSeek Harness | เลือกที่เข้ากันที่สุด → Claude Code (หลัก) + Claude Desktop, DeepSeek ใน OpenCode | §5.6 |

| 10 | ชิปของเครื่องที่ไม่มี NVIDIA | Intel | §3.5 (Quick Sync), §15 |
| 11 | วิธีย้ายงานระหว่าง 2 เครื่อง | อัปโหลด Google Drive ด้วยมือ | §3.5 Project Pack / Unpack, ADR-025 |
| 12 | TTS แบบเสียเงินสำรอง | เจ้าดังที่มี API + เจ้าของไทย | §4.15.1 รายชื่อ + TTS Bake-off |
| 13 | Export ไปโปรแกรมตัดต่ออื่น | **ไม่ต้องการ** (แก้คำตอบใน v2.5) — ตัดต่อจบในแอปนี้ | §1.2, §4.5.1 เหลือ Sidecar Export |
| 14 | งบ TTS แบบเสียเงิน | ไม่ตั้งเพดาน เมื่อเครดิตหมดให้แจ้งเตือน | §4.8 Cost Policy, §4.15.1 Credit Exhaustion, ADR-027 |

# Appendix B — Open Questions

ไม่มีคำถามค้าง — พร้อมเริ่ม M0

**END OF TECHNICAL ARCHITECTURE v2.5**
