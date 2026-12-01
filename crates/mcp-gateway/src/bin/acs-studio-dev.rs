//! Development stand-in for the Studio gateway, used for the M0 client capability probe.
//!
//!   acs-studio-dev setup  [--data DIR] [--bridge PATH]   register probe clients, write MCP configs, queue tasks
//!   acs-studio-dev serve  [--data DIR]                   run the gateway until Ctrl-C
//!   acs-studio-dev status [--data DIR]                   show task status per client
//!
//! WARNING: setup writes client tokens into DIR/mcp-configs/*.txt in plain text. Dev/probe use only.
use std::path::{Path, PathBuf};

use ipc::Address;
use mcp_gateway::{ClientRegistry, Gateway, GatewayConfig, HandoffStore, ProjectEntry};
use serde_json::Value;

const PROBE_CLIENTS: &[(&str, &str, &str, Option<&str>)] = &[
    ("claude_code", "Claude Code", "claude_code", None),
    ("claude_desktop", "Claude Desktop", "claude_desktop", None),
    ("opencode", "OpenCode", "opencode", Some("deepseek")),
    ("cursor", "Cursor", "cursor", None),
    ("antigravity", "Antigravity", "antigravity", None),
];
const SAMPLE_TASK: &str = include_str!("../../../../spikes/mcp-probe/sample_task.json");
const PROJECT_ID: &str = "01JDQ8Z3K4M5N6P7Q8R9S0T1V3";

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn default_data_dir() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("AIContentStudio-dev")
}

fn config_text(client: &str, bridge: &str, token: &str) -> String {
    let json_cfg = serde_json::json!({
        "mcpServers": {"ai-content-studio": {"command": bridge, "args": [], "env": {"ACS_CLIENT_TOKEN": token}}}
    });
    match client {
        "claude_code" => format!(
            "# Run in a terminal:\nclaude mcp add ai-content-studio --scope user --env ACS_CLIENT_TOKEN={token} -- \"{bridge}\"\n"
        ),
        "opencode" => format!(
            "# Add to opencode.json (project or ~/.config/opencode/opencode.json):\n{}\n",
            serde_json::to_string_pretty(&serde_json::json!({
                "$schema": "https://opencode.ai/config.json",
                "mcp": {"ai-content-studio": {
                    "type": "local", "command": [bridge], "enabled": true,
                    "environment": {"ACS_CLIENT_TOKEN": token}
                }}
            }))
            .unwrap()
        ),
        _ => format!(
            "# Merge into the client's MCP config file (Claude Desktop: claude_desktop_config.json; Cursor: ~/.cursor/mcp.json; Antigravity: mcp_config.json):\n{}\n",
            serde_json::to_string_pretty(&json_cfg).unwrap()
        ),
    }
}

fn setup(data: &Path, bridge: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    std::fs::create_dir_all(data.join("mcp-configs"))?;
    let registry = ClientRegistry::open(&data.join("app.db"))?;
    let policy = policy::Policy::open(&data.join("app.db"))?;
    let store = HandoffStore::open(&data.join("project.db"))?;
    let template: Value = serde_json::from_str(SAMPLE_TASK)?;
    for (id, name, harness, model) in PROBE_CLIENTS {
        let token = registry.register(id, name, harness, *model)?;
        let who = policy::Principal::Client(id.to_string());
        policy.grant(&who, &format!("project:{PROJECT_ID}:read"))?;
        policy.grant(&who, &format!("project:{PROJECT_ID}:handoff"))?;
        std::fs::write(data.join("mcp-configs").join(format!("{id}.txt")), config_text(id, bridge, &token))?;
        let mut task = template.clone();
        task["task_id"] = Value::String(ulid::Ulid::new().to_string());
        task["to"]["id"] = Value::String(id.to_string());
        task["idempotency_key"] = Value::String(format!("probe-{id}-{}", ulid::Ulid::new()));
        store.insert_task(&task)?;
    }
    println!("setup: {} clients registered; configs in {}", PROBE_CLIENTS.len(), data.join("mcp-configs").display());
    Ok(())
}

fn status(data: &Path) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let conn = storage::open_project_db(&data.join("project.db"))?;
    let mut st = conn.prepare("SELECT to_client, id, status, coalesce(result_json, '') FROM handoff_tasks ORDER BY to_client, id")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
    println!("{:<16} {:<28} {:<18} result", "client", "task_id", "status");
    for row in rows {
        let (client, id, status, result) = row?;
        let preview: String = result.chars().take(60).collect();
        println!("{client:<16} {id:<28} {status:<18} {preview}");
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let data = arg(&args, "--data").map(PathBuf::from).unwrap_or_else(default_data_dir);
    match args.get(1).map(String::as_str) {
        Some("setup") => {
            let default_bridge = std::env::current_exe()?.with_file_name(if cfg!(windows) { "acs-mcp.exe" } else { "acs-mcp" });
            let bridge = arg(&args, "--bridge").unwrap_or_else(|| default_bridge.to_string_lossy().to_string());
            setup(&data, &bridge)
        }
        Some("status") => status(&data),
        Some("serve") => {
            let address = Address::well_known("acs-gateway");
            let gw = Gateway::start(GatewayConfig {
                address: address.clone(),
                registry_db: data.join("app.db"),
                projects: vec![ProjectEntry { id: PROJECT_ID.into(), name: "M0 probe".into(), db_path: data.join("project.db") }],
            })
            .await?;
            println!("gateway listening at {} — Ctrl-C to stop", address.client_path());
            tokio::signal::ctrl_c().await?;
            gw.shutdown().await;
            Ok(())
        }
        _ => {
            eprintln!("usage: acs-studio-dev <setup|serve|status> [--data DIR] [--bridge PATH]");
            std::process::exit(2);
        }
    }
}
