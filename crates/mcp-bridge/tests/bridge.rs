//! Drives the real `acs-mcp` binary over STDIO like an MCP client would.
use std::process::Stdio;
use std::time::Duration;

use ipc::Address;
use mcp_gateway::{ClientRegistry, Gateway, GatewayConfig, HandoffStore, ProjectEntry};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

const NOT_RUNNING: &str = "AI Content Studio is not running. Open the app and try again.";
const UNREGISTERED: &str = "This client is not registered with AI Content Studio.";
const TASK_ID: &str = "01JDQ8Z3K4M5N6P7Q8R9S0T1V2";

struct McpClient {
    _child: Child,
    stdin: ChildStdin,
    stdout: tokio::io::Lines<BufReader<ChildStdout>>,
    next_id: i64,
}

impl McpClient {
    fn spawn(gateway: &Address, token: &str) -> McpClient {
        let mut child = Command::new(env!("CARGO_BIN_EXE_acs-mcp"))
            .env("ACS_GATEWAY_ADDRESS", gateway.client_path())
            .env("ACS_CLIENT_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        McpClient {
            stdin: child.stdin.take().unwrap(),
            stdout: BufReader::new(child.stdout.take().unwrap()).lines(),
            _child: child,
            next_id: 1,
        }
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.stdin.write_all(format!("{msg}\n").as_bytes()).await.unwrap();
        let line = tokio::time::timeout(Duration::from_secs(10), self.stdout.next_line()).await.unwrap().unwrap().unwrap();
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id, "reply must echo the request id: {reply}");
        reply
    }

    async fn notify(&mut self, method: &str) {
        let msg = json!({"jsonrpc": "2.0", "method": method});
        self.stdin.write_all(format!("{msg}\n").as_bytes()).await.unwrap();
    }

    async fn init(&mut self) -> Value {
        let r = self
            .request(
                "initialize",
                json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
            )
            .await;
        self.notify("notifications/initialized").await;
        r
    }

    /// Returns (is_error, text).
    async fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args})).await;
        let res = &r["result"];
        (res["isError"].as_bool().unwrap_or(false), res["content"][0]["text"].as_str().unwrap_or("").to_string())
    }
}

struct Studio {
    _dir: tempfile::TempDir,
    address: Address,
    token: String,
    store: HandoffStore,
    gateway: Gateway,
}

const PROJECT: &str = "01JDQ8Z3K4M5N6P7Q8R9S0T1V3";

async fn studio() -> Studio {
    studio_with(true).await
}

async fn studio_with(granted: bool) -> Studio {
    let dir = tempfile::tempdir().unwrap();
    let registry = ClientRegistry::open(&dir.path().join("app.db")).unwrap();
    let token = registry.register("claude_code", "Claude Code", "claude_code", None).unwrap();
    if granted {
        let policy = policy::Policy::open(&dir.path().join("app.db")).unwrap();
        let me = policy::Principal::Client("claude_code".into());
        policy.grant(&me, &format!("project:{PROJECT}:read")).unwrap();
        policy.grant(&me, &format!("project:{PROJECT}:handoff")).unwrap();
    }
    let project_db = dir.path().join("project.db");
    let store = HandoffStore::open(&project_db).unwrap();
    let task: Value =
        serde_json::from_str(include_str!("../../../packages/contracts/fixtures/handoff_task.valid.json")).unwrap();
    store.insert_task(&task).unwrap();
    let address = Address::unique("acs-gw-test");
    let gateway = Gateway::start(GatewayConfig {
        address: address.clone(),
        registry_db: dir.path().join("app.db"),
        projects: vec![ProjectEntry { id: PROJECT.into(), name: "คลิปทดสอบ".into(), db_path: project_db }],
    })
    .await
    .unwrap();
    Studio { _dir: dir, address, token, store, gateway }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_studio_tools_are_listed_but_calls_explain_it_is_not_running() {
    let mut c = McpClient::spawn(&Address::unique("acs-nobody"), "whatever");
    let init = c.init().await;
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "ai-content-studio");
    let tools = c.request("tools/list", json!({})).await;
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        vec![
            "project_list",
            "handoff_list_assigned_tasks",
            "handoff_get_task",
            "handoff_claim_task",
            "handoff_submit_result",
            "skill_list"
        ]
    );
    for n in &names {
        assert!(n.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'), "{n}");
        assert!(!n.contains("complete"), "clients must not be able to complete tasks");
    }
    assert_eq!(c.call("project_list", json!({})).await, (true, NOT_RUNNING.to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn unregistered_token_gets_a_clear_message() {
    let s = studio().await;
    let mut c = McpClient::spawn(&s.address, "bogus-token");
    c.init().await;
    assert_eq!(c.call("project_list", json!({})).await, (true, UNREGISTERED.to_string()));
    s.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn registered_client_can_list_claim_and_submit() {
    let s = studio().await;
    let mut c = McpClient::spawn(&s.address, &s.token);
    c.init().await;

    let (err, text) = c.call("project_list", json!({})).await;
    assert!(!err, "{text}");
    assert!(text.contains("คลิปทดสอบ"));

    let (err, text) = c.call("handoff_list_assigned_tasks", json!({})).await;
    assert!(!err, "{text}");
    let tasks: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 1);
    assert_eq!(tasks[0]["task_id"], TASK_ID);

    let (err, text) = c.call("handoff_get_task", json!({"task_id": TASK_ID})).await;
    assert!(!err);
    let task: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(task["objective"], "เขียนสคริปต์คลิปสั้น 60 วินาที");
    let schema = &task["expected_output_schema"];
    assert_eq!(schema["$ref"], "#/$defs/ScriptResult", "clients need the schema itself, not just its id");
    assert!(schema["$defs"]["ScriptScene"].is_object());
    assert!(schema["$defs"].get("HandoffTask").is_none(), "only the defs the result needs");

    assert!(!c.call("handoff_claim_task", json!({"task_id": TASK_ID})).await.0);
    let (err, text) = c.call("handoff_claim_task", json!({"task_id": TASK_ID})).await;
    assert!(!err, "a retried claim by the same client is not an error: {text}");

    let bad = json!({"schema_version": "1.0", "title": "x", "hook": "y", "scenes": []});
    let (err, text) = c.call("handoff_submit_result", json!({"task_id": TASK_ID, "result": bad})).await;
    assert!(err && text.contains("does not match schema"), "{text}");
    assert_eq!(s.store.status(TASK_ID).unwrap(), "claimed");

    let good = json!({"schema_version": "1.0", "title": "ทดสอบ", "hook": "รู้ไหมว่า…", "scenes": [
        {"index": 1, "narration": "ฉากแรก", "visual": "ภาพเมือง"}
    ]});
    let (err, text) = c.call("handoff_submit_result", json!({"task_id": TASK_ID, "result": good})).await;
    assert!(!err, "{text}");
    assert_eq!(s.store.status(TASK_ID).unwrap(), "submitted");
    s.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn client_without_grant_sees_no_projects_and_cannot_claim() {
    let s = studio_with(false).await;
    let mut c = McpClient::spawn(&s.address, &s.token);
    c.init().await;
    let (err, text) = c.call("project_list", json!({})).await;
    assert!(!err, "{text}");
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!([]));
    let (err, text) = c.call("handoff_list_assigned_tasks", json!({})).await;
    assert!(!err && serde_json::from_str::<Value>(&text).unwrap() == json!([]), "{text}");
    for tool in ["handoff_get_task", "handoff_claim_task"] {
        let (err, text) = c.call(tool, json!({"task_id": TASK_ID})).await;
        assert!(err && text.contains("Permission denied"), "{tool}: {text}");
    }
    let (err, text) = c.call("handoff_submit_result", json!({"task_id": TASK_ID, "result": {}})).await;
    assert!(err && text.contains(&format!("Permission denied: project:{PROJECT}:handoff")), "{text}");
    assert_eq!(s.store.status(TASK_ID).unwrap(), "ready_for_handoff");
    s.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ping_works_and_unknown_methods_are_rejected() {
    let mut c = McpClient::spawn(&Address::unique("acs-nobody"), "t");
    c.init().await;
    assert_eq!(c.request("ping", json!({})).await["result"], json!({}));
    assert_eq!(c.request("resources/subscribe", json!({})).await["error"]["code"], -32601);
}
