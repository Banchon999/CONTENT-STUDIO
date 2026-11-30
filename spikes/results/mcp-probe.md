# Spike result — MCP Capability Probe (Task 5)

Must pass: Claude Code and OpenCode + DeepSeek complete list → claim → get → submit with a valid result; Claude Desktop can list + get.
Record only: Cursor, Antigravity, ChatGPT Desktop, Grok.

| Client | Version | Model | Sees tools | list/get | claim → submit (unattended after one prompt) | Retries after schema error | Resources/Prompts | SKILL.md support | "Not running" message shown | Pass |
|---|---|---|---|---|---|---|---|---|---|---|
| Claude Code | | | | | | | | | | PENDING-USER |
| Claude Desktop | | | | | n/a | | | | | PENDING-USER |
| OpenCode | | DeepSeek | | | | | | | | PENDING-USER |
| Cursor | | | | | | | | | | PENDING-USER |
| Antigravity | | | | | | | | | | PENDING-USER |
| ChatGPT Desktop | | | | | | | | | | PENDING-USER (Manual handoff expected) |
| Grok | | | | | | | | | | PENDING-USER (Manual handoff expected) |

Automated (Linux): `cargo test -p mcp-bridge -p mcp-gateway` — 7/7 pass: STDIO initialize/ping/tools list, pinned "not running" and "not registered" messages, list/claim/double-claim/invalid result rejected/valid result submitted, task includes a self-contained expected_output_schema.
