//! `acs-mcp` — MCP server over STDIO, spawned by AI desktop clients (Claude Code, Claude Desktop,
//! OpenCode, Cursor, …). It forwards tool calls to the running Studio over local IPC.
//!
//! Environment:
//! - `ACS_CLIENT_TOKEN`    per-client token issued by Studio (required for tool calls)
//! - `ACS_GATEWAY_ADDRESS` override the Studio gateway address (tests / development)
//!
//! stdout carries only MCP messages (one JSON object per line); diagnostics go to stderr.
use ipc::{client_hello, connect, Address, Connection, HandshakeError, RpcError, CONTRACT_VERSION};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub const NOT_RUNNING: &str = "AI Content Studio is not running. Open the app and try again.";
pub const UNREGISTERED: &str = "This client is not registered with AI Content Studio.";
const SUPPORTED_PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// (MCP tool name, gateway method, description, input schema)
fn tools() -> Vec<(&'static str, &'static str, &'static str, Value)> {
    let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
    let task_id = json!({
        "type": "object",
        "properties": {"task_id": {"type": "string", "description": "Task id from handoff_list_assigned_tasks"}},
        "required": ["task_id"],
        "additionalProperties": false
    });
    vec![
        ("project_list", "project.list", "List AI Content Studio projects this client may see.", none.clone()),
        (
            "handoff_list_assigned_tasks",
            "handoff.list_assigned_tasks",
            "List tasks AI Content Studio has handed to this client and that are waiting to be claimed.",
            none.clone(),
        ),
        ("handoff_get_task", "handoff.get_task", "Get a task's full instructions, constraints and expected output.", task_id.clone()),
        (
            "handoff_claim_task",
            "handoff.claim_task",
            "Claim a task before working on it so no other client takes it.",
            task_id,
        ),
        (
            "handoff_submit_result",
            "handoff.submit_result",
            "Submit the result of a claimed task. It must match the task's expected_output schema; \
             AI Content Studio validates it and the user reviews it.",
            json!({
                "type": "object",
                "properties": {
                    "task_id": {"type": "string"},
                    "result": {"type": "object", "description": "JSON matching expected_output.schema_ref"}
                },
                "required": ["task_id", "result"],
                "additionalProperties": false
            }),
        ),
        ("skill_list", "skill.list", "List AI Content Studio skills available to this client.", none),
    ]
}

struct Bridge {
    gateway: Address,
    token: String,
    conn: Option<Connection>,
}

enum CallError {
    NotRunning,
    Unregistered,
    Remote(String),
}

impl Bridge {
    async fn connection(&mut self) -> Result<&mut Connection, CallError> {
        if self.conn.is_none() {
            let mut c = connect(&self.gateway).await.map_err(|_| CallError::NotRunning)?;
            match client_hello(&mut c, &self.token, CONTRACT_VERSION, "mcp-bridge").await {
                Ok(()) => self.conn = Some(c),
                Err(HandshakeError::Rejected(m)) if m.contains("contract version") => return Err(CallError::Remote(m)),
                Err(_) => return Err(CallError::Unregistered),
            }
        }
        Ok(self.conn.as_mut().expect("just set"))
    }

    async fn forward(&mut self, method: &str, args: Value) -> Result<Value, CallError> {
        for attempt in 0..2 {
            let conn = self.connection().await?;
            match conn.call(method, args.clone()).await {
                Ok(v) => return Ok(v),
                Err(RpcError::Remote { message, .. }) => return Err(CallError::Remote(message)),
                Err(_) if attempt == 0 => self.conn = None, // Studio restarted: reconnect once
                Err(_) => return Err(CallError::NotRunning),
            }
        }
        Err(CallError::NotRunning)
    }

    async fn call_tool(&mut self, params: &Value) -> Value {
        let name = params.get("name").and_then(Value::as_str).unwrap_or("");
        let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
        let text_result = |text: String, is_error: bool| json!({"content": [{"type": "text", "text": text}], "isError": is_error});
        let Some((_, method, _, _)) = tools().into_iter().find(|t| t.0 == name) else {
            return text_result(format!("Unknown tool: {name}"), true);
        };
        match self.forward(method, args).await {
            Ok(v) => text_result(serde_json::to_string_pretty(&v).unwrap_or_default(), false),
            Err(CallError::NotRunning) => text_result(NOT_RUNNING.into(), true),
            Err(CallError::Unregistered) => text_result(UNREGISTERED.into(), true),
            Err(CallError::Remote(m)) => text_result(m, true),
        }
    }

    async fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned()?; // notifications get no reply
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let result = match msg.get("method").and_then(Value::as_str).unwrap_or("") {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = if SUPPORTED_PROTOCOLS.contains(&asked) { asked } else { SUPPORTED_PROTOCOLS[0] };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "ai-content-studio", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": "Tools for receiving tasks from AI Content Studio: list your assigned tasks, \
                                     claim one, do the work, then submit a result that matches the task's expected_output schema."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools().into_iter().map(|(name, _, description, schema)| json!({
                "name": name, "description": description, "inputSchema": schema
            })).collect::<Vec<_>>()})),
            "tools/call" => Ok(self.call_tool(&params).await),
            other => Err(json!({"code": -32601, "message": format!("Method not found: {other}")})),
        };
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": e}),
        })
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let gateway = std::env::var("ACS_GATEWAY_ADDRESS")
        .map(|p| Address::from_client_path(&p))
        .unwrap_or_else(|_| Address::well_known("acs-gateway"));
    let token = std::env::var("ACS_CLIENT_TOKEN").unwrap_or_default();
    let mut bridge = Bridge { gateway, token, conn: None };

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut stdout = tokio::io::stdout();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => bridge.handle(&msg).await,
            Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("Parse error: {e}")}})),
        };
        if let Some(r) = reply {
            if stdout.write_all(format!("{r}\n").as_bytes()).await.is_err() || stdout.flush().await.is_err() {
                break;
            }
        }
    }
}
