# MCP Capability Probe (Task 5) — ทดสอบบน Windows

เป้าหมาย: ยืนยันว่า AI Desktop แต่ละตัว "รับงาน → ทำงาน → ส่งงานคืน" ผ่าน `acs-mcp` ได้จริง

## 1. Build (ครั้งเดียว)

```powershell
cargo build --release -p mcp-gateway -p mcp-bridge
```

ได้ไฟล์ `target\release\acs-studio-dev.exe` และ `target\release\acs-mcp.exe`

## 2. ลงทะเบียน Client + สร้างงานตัวอย่าง

```powershell
target\release\acs-studio-dev.exe setup
```

- สร้างข้อมูลที่ `%LOCALAPPDATA%\AIContentStudio-dev\`
- เขียนวิธีตั้งค่าของแต่ละ Client ไว้ที่ `%LOCALAPPDATA%\AIContentStudio-dev\mcp-configs\<client>.txt`
- ⚠️ ไฟล์เหล่านี้มี Token แบบข้อความธรรมดา ใช้สำหรับทดสอบเท่านั้น ลบโฟลเดอร์ทิ้งเมื่อทดสอบเสร็จ

## 3. เปิด Gateway ค้างไว้ (แทน Studio)

```powershell
target\release\acs-studio-dev.exe serve
```

## 4. ตั้งค่าแต่ละ Client ตามไฟล์ใน `mcp-configs\` แล้ว Restart Client

| Client | ไฟล์ | หมายเหตุ |
|---|---|---|
| Claude Code | `claude_code.txt` | รันคำสั่ง `claude mcp add …` ในไฟล์ |
| Claude Desktop | `claude_desktop.txt` | รวมเข้า `%APPDATA%\Claude\claude_desktop_config.json` |
| OpenCode (+ DeepSeek) | `opencode.txt` | ใส่ใน `opencode.json` และตั้ง Model เป็น DeepSeek |
| Cursor | `cursor.txt` | รวมเข้า `%USERPROFILE%\.cursor\mcp.json` |
| Antigravity | `antigravity.txt` | รวมเข้า MCP config ของ Antigravity |

ถ้ารูปแบบ Config ของ Client เวอร์ชันที่ใช้ไม่ตรง ให้ดูเอกสารของ Client นั้น (คีย์ที่ต้องมีคือ command = path ของ `acs-mcp.exe` และ env `ACS_CLIENT_TOKEN`)

## 5. ข้อความที่ใช้สั่งงาน (คัดลอกไปวางใน Client)

```
ใช้เครื่องมือของ ai-content-studio:
1) เรียก handoff_list_assigned_tasks
2) เลือกงานแรก แล้วเรียก handoff_claim_task
3) เรียก handoff_get_task เพื่ออ่าน objective และ expected_output_schema
4) เขียนสคริปต์ตาม objective เป็นภาษาไทย
5) ส่งผลด้วย handoff_submit_result โดย result ต้องตรงกับ expected_output_schema
ถ้าส่งแล้วถูกปฏิเสธ ให้อ่านข้อความ error แล้วแก้แล้วส่งใหม่
```

## 6. ตรวจผล

```powershell
target\release\acs-studio-dev.exe status
```

งานของ Client ที่ผ่านต้องมีสถานะ `submitted` และมีผลลัพธ์

## 7. ทดสอบกรณี Studio ไม่ได้เปิด

ปิด `serve` (Ctrl-C) แล้วสั่ง Client เรียก `project_list` → ต้องได้ข้อความ
`AI Content Studio is not running. Open the app and try again.`

## 8. บันทึกผล

กรอกตารางใน `spikes/results/mcp-probe.md`
