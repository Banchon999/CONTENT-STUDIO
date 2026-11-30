# คู่มือทดสอบ M0 บน Windows (เครื่อง G และเครื่อง C)

ทุกอย่างที่ทดสอบได้บนเครื่อง Cloud (Linux) ผ่านแล้ว ส่วนนี้คือสิ่งที่ **ต้องวัดบนเครื่องจริงของคุณ** เพื่อปิด M0
ผลแต่ละข้อให้กรอกในไฟล์ `spikes/results/*.md` ที่ระบุ (ช่องที่เขียนว่า PENDING-USER)

> ⏱ เวลาโดยประมาณ: ติดตั้งครั้งแรก ~45 นาที, ทดสอบต่อเครื่อง ~1.5–2 ชม. (ข้อ 6 และ 10 ใช้เวลามากสุด)

---

## 0. ติดตั้งเครื่องมือ (ทั้ง 2 เครื่อง)

| เครื่องมือ | วิธีติดตั้ง |
|---|---|
| Git | https://git-scm.com |
| Rust | https://rustup.rs (เลือก MSVC; ต้องมี "Desktop development with C++" ของ Visual Studio Build Tools) |
| Node.js 22 + pnpm | https://nodejs.org แล้วรัน `npm i -g pnpm@10` |
| uv (Python) | `powershell -c "irm https://astral.sh/uv/install.ps1 \| iex"` |
| FFmpeg **full** build | เช่น gyan.dev "ffmpeg-release-full" แตกไฟล์แล้วเพิ่มโฟลเดอร์ `bin` เข้า PATH (ต้องมี libass, libx264, NVENC/QSV) |
| Audacity | สำหรับข้อ 10 (ทำ Label) |

ดึงโค้ด:

```powershell
git clone https://github.com/Banchon999/CONTENT-STUDIO.git
cd CONTENT-STUDIO
git checkout claude/vigilant-turing-3xaqtw
```

ติดตั้ง dependency และรันชุดทดสอบอัตโนมัติก่อน (ควรผ่านหมด):

```powershell
cd python\ai-worker; uv sync; uv run pytest -m "not live"; cd ..\..
pnpm install
cargo test --workspace
```

ถ้ามีข้อไหนไม่ผ่านบน Windows ให้คัดลอกข้อความ error มาให้ผม — นั่นคือสิ่งที่ M0 ต้องการหาเจอ

---

## 1. Pack / Unpack 2 GB (Task 3) → `spikes/results/pack.md`

```powershell
cargo test -p project --release -- --ignored pack_perf --nocapture
```

ดูบรรทัด `RESULT pack=… unpack=…` เป้าหมาย ≤ 60 วินาทีทั้งคู่

## 2. เวลาเปิดแอป + ความปลอดภัย IPC (Task 4) → `spikes/results/ipc-startup.md`

```powershell
pnpm -C apps/desktop tauri build --no-bundle
pwsh spikes/ipc-startup/measure.ps1 -Machine G      # เครื่อง C ใช้ -Machine C
```

เป้าหมาย: UI ≤ 3,000 ms, Worker ≤ 5,000 ms, `token_on_cmdline = False`

ทดสอบ Pipe (ไม่บังคับ): ล็อกอินเป็นผู้ใช้ Windows อีกคนแล้วลองเปิด pipe ต้องเปิดไม่ได้ (รายละเอียดในไฟล์ผล)

## 3. MCP กับ AI Desktop จริง (Task 5) → `spikes/results/mcp-probe.md`

ทำตาม `spikes/mcp-probe/PROBE.md` ทีละขั้น ที่ต้องผ่าน: **Claude Code** และ **OpenCode + DeepSeek** ทำงานครบรอบ,
**Claude Desktop** อ่านงานได้ ส่วน Cursor / Antigravity / ChatGPT / Grok บันทึกผลอย่างเดียว

⚠️ ลบโฟลเดอร์ `%LOCALAPPDATA%\AIContentStudio-dev` เมื่อทดสอบเสร็จ (มี Token เก็บแบบข้อความธรรมดา)

## 4. Export คลิปสั้น + ตัวเข้ารหัส (Task 6) → `spikes/results/render-bench.md`

```powershell
cargo run --release -p render --bin render-bench -- --machine G   # เครื่อง C ใช้ --machine C
ffmpeg -hide_banner -encoders > crates\render\tests\fixtures\encoders_g.txt   # เครื่อง C: encoders_c.txt
```

เป้าหมาย: G (NVENC) ≤ 45 วินาที, C (Quick Sync) ≤ 90 วินาที ดูช่อง `encoder` ว่าเลือกตัวที่ถูกไหม

## 5. ฟอนต์ซับไตเติลไทย (Task 8) → `spikes/results/thai-subtitles.md` ⭐ สำคัญ

```powershell
cargo run --release -p subtitles --example font_check -- spikes\results\thai-subtitles\G
```

แล้ว **เปิดดูรูป PNG ในโฟลเดอร์นั้นด้วยตา** ว่าวรรณยุกต์บน ที่ / ญี่ปุ่น / น้ำ / ปู่ ครบไหม
(บน Linux ฟอนต์ Sarabun และ Noto Sans Thai ทำวรรณยุกต์หาย — ต้องรู้ว่าบน Windows เป็นด้วยไหม)

## 6. เสียงพากย์ Edge TTS (Task 9) → `spikes/results/tts-bakeoff.md` + `spikes/tts-bakeoff/rubric.md`

```powershell
cd python\ai-worker
uv run pytest -m live tests/tts/test_edge_live.py -s
uv run python ..\..\spikes\tts-bakeoff\run_bakeoff.py
cd ..\..
```

ฟังไฟล์ใน `spikes\tts-bakeoff\out\edge\` แล้วให้คะแนนใน `rubric.md`
ถ้ามี API Key ของเจ้าอื่น (Azure ฯลฯ) ค่อยเพิ่มใน M1 — ตอนนี้แค่ตัดสินว่า Edge ใช้เป็นตัวหลักได้ไหม

## 7. ความแม่นเวลาของคำ (Task 10) → `spikes/results/stt-bench.md`

1. แปลงเสียงจากข้อ 6 เป็น wav: `ffmpeg -i spikes\tts-bakeoff\out\edge\th-TH-PremwadeeNeural.mp3 spikes\stt-bench\refs\edge_60s.wav`
2. อัดเสียงตัวเองอ่าน `spikes\tts-bakeoff\script_th.txt` → `spikes\stt-bench\refs\own_voice_60s.wav`
3. เปิดใน Audacity ทำ Label ทีละคำ (Ctrl+B) → Export Labels → `*.labels.txt`
4. รันตามคำสั่งในไฟล์ผล (faster-whisper และ/หรือ whisper.cpp) แล้วให้คะแนนด้วย `align_eval.py`

เป้าหมาย: G ≥ 90 % ของคำคลาดไม่เกิน ±150 ms และเสียง 60 วินาทีถอดใน ≤ 15 วินาที · C ≥ 85 % ใน ≤ 90 วินาที (ไม่ผ่าน → เครื่อง C ใช้ Cloud)

## 8. Preview (Task 11) → `spikes/results/preview.md` ⭐ สำคัญ

ทำตามคำสั่งใน `spikes/results/preview.md` (เปิดหน้าใน **Microsoft Edge** 2 ลิงก์ และรัน Option B ในแอป)
เป้าหมาย Option A: เฟรมหลุด < 1 %, scrub P95 < 150 ms, A/V drift ≤ 40 ms บนทั้ง 2 เครื่อง

---

## ส่งผลกลับ

กรอกตารางในไฟล์ผลแล้ว commit/push หรือคัดลอกผล (JSON / ตัวเลข / รูป) มาวางในแชทก็ได้
จากนั้นผมจะสรุป ADR (ตอนนี้สถานะ `proposed`) ให้เป็น `accepted` และเริ่ม M1
