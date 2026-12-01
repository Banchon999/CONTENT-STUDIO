use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ipc::{authenticate_with, reply_err, reply_ok, Address, Connection, Server, ServerConfig, Token, CONTRACT_VERSION};
use serde_json::{json, Value};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use policy::{Decision, Policy, Principal};

use crate::{ClientRegistry, Contracts, HandoffError, HandoffStore};

pub const NOT_FOUND: i64 = -32021;
pub const ALREADY_CLAIMED: i64 = -32020;
pub const INVALID_RESULT: i64 = -32022;
pub const NOT_CLAIMED: i64 = -32023;
pub const PERMISSION_DENIED: i64 = -32030;

#[derive(Debug, Clone)]
pub struct ProjectEntry {
    pub id: String,
    pub name: String,
    pub db_path: PathBuf,
}

pub struct GatewayConfig {
    pub address: Address,
    pub registry_db: PathBuf,
    pub projects: Vec<ProjectEntry>,
}

struct Shared {
    registry: ClientRegistry,
    policy: Policy,
    projects: Vec<(ProjectEntry, HandoffStore)>,
}

pub struct Gateway {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

fn handoff_err(e: HandoffError) -> (i64, String) {
    let code = match e {
        HandoffError::NotFound => NOT_FOUND,
        HandoffError::AlreadyClaimed => ALREADY_CLAIMED,
        HandoffError::InvalidResult { .. } => INVALID_RESULT,
        HandoffError::NotClaimed | HandoffError::NotClaimable(_) | HandoffError::AlreadySubmitted => NOT_CLAIMED,
        _ => -32000,
    };
    (code, e.to_string())
}

impl Shared {
    /// The store holding `task_id`, after checking `project:<id>:<right>` for `client` (audited).
    fn store_for(&self, client: &str, task_id: &str, right: &str, action: &str) -> Result<&HandoffStore, (i64, String)> {
        let (entry, store) = self
            .projects
            .iter()
            .find(|(_, s)| s.contains(task_id))
            .ok_or_else(|| handoff_err(HandoffError::NotFound))?;
        let scope = format!("project:{}:{right}", entry.id);
        match self.policy.check_and_audit(&Principal::Client(client.to_string()), &scope, action) {
            Decision::Allow => Ok(store),
            _ => Err((PERMISSION_DENIED, format!("Permission denied: {scope}"))),
        }
    }

    /// Projects this client may read.
    fn readable(&self, client: &str) -> impl Iterator<Item = &(ProjectEntry, HandoffStore)> {
        let me = Principal::Client(client.to_string());
        self.projects.iter().filter(move |(e, _)| self.policy.check(&me, &format!("project:{}:read", e.id)) == Decision::Allow)
    }

    fn dispatch(&self, client: &str, method: &str, p: &Value) -> Result<Value, (i64, String)> {
        let task_id = || p.get("task_id").and_then(Value::as_str).ok_or((-32602, "missing task_id".to_string()));
        match method {
            "project.list" => {
                Ok(Value::Array(self.readable(client).map(|(e, _)| json!({"project_id": e.id, "name": e.name})).collect()))
            }
            "handoff.list_assigned_tasks" => {
                let mut all = Vec::new();
                for (_, s) in self.readable(client) {
                    all.extend(s.list_assigned(client).map_err(handoff_err)?);
                }
                Ok(Value::Array(all))
            }
            "handoff.get_task" => {
                let id = task_id()?;
                let mut task = self.store_for(client, id, "read", method)?.get(id, client).map_err(handoff_err)?;
                if let Some(schema) = task["expected_output"]["schema_ref"].as_str().and_then(|r| Contracts::global().schema_json(r)) {
                    task["expected_output_schema"] = schema;
                }
                Ok(task)
            }
            "handoff.claim_task" => {
                let id = task_id()?;
                self.store_for(client, id, "handoff", method)?.claim(id, client).map_err(handoff_err)?;
                Ok(json!({"task_id": id, "status": "claimed"}))
            }
            "handoff.submit_result" => {
                let id = task_id()?;
                let result = p.get("result").cloned().unwrap_or(Value::Null);
                self.store_for(client, id, "handoff", method)?.submit_result(id, client, &result).map_err(handoff_err)?;
                Ok(json!({"task_id": id, "status": "submitted"}))
            }
            "skill.list" => Ok(json!([])),
            other => Err((-32601, format!("no such method: {other}"))),
        }
    }
}

async fn serve(mut conn: Connection, shared: Arc<Shared>) {
    let hello = authenticate_with(&mut conn, CONTRACT_VERSION, Duration::from_secs(5), |token, _| {
        shared.registry.verify(token).ok().flatten()
    })
    .await;
    let Ok(hello) = hello else { return };
    while let Ok(Some(req)) = conn.recv().await {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        let reply = match shared.dispatch(&hello.peer_id, method, &params) {
            Ok(v) => reply_ok(&id, v),
            Err((code, msg)) => reply_err(&id, code, &msg, None),
        };
        if conn.send(&reply).await.is_err() {
            break;
        }
    }
}

impl Gateway {
    pub async fn start(cfg: GatewayConfig) -> Result<Gateway, Box<dyn std::error::Error + Send + Sync>> {
        let registry = ClientRegistry::open(&cfg.registry_db)?;
        let policy = Policy::open(&cfg.registry_db)?;
        let mut projects = Vec::new();
        for e in cfg.projects {
            let store = HandoffStore::open(&e.db_path)?;
            projects.push((e, store));
        }
        let shared = Arc::new(Shared { registry, policy, projects });
        // The token in ServerConfig is unused here: gateway peers authenticate with per-client tokens.
        let server_cfg = ServerConfig {
            address: cfg.address,
            token: Token::generate(),
            contract_version: CONTRACT_VERSION.into(),
            hello_timeout: Duration::from_secs(5),
        };
        let server = Server::bind(&server_cfg)?;
        let (stop, mut stop_rx) = watch::channel(false);
        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => break,
                    c = server.next_connection() => if let Ok(c) = c { tokio::spawn(serve(c, shared.clone())); },
                }
            }
        });
        Ok(Gateway { stop, task })
    }

    pub async fn shutdown(self) {
        let _ = self.stop.send(true);
        let _ = self.task.await;
    }
}
