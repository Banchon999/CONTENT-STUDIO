//! JSON-RPC methods a Python worker may call after a successful handshake.
use std::sync::Arc;

use ipc::{reply_err, reply_ok, Connection};
use queue::{JobError, Queue, QueueError};
use serde_json::{json, Value};

pub const LEASE_LOST: i64 = -32010;
pub const BAD_PARAMS: i64 = -32602;
pub const NO_METHOD: i64 = -32601;
pub const INTERNAL: i64 = -32000;

fn s<'a>(p: &'a Value, k: &str) -> Result<&'a str, String> {
    p.get(k).and_then(Value::as_str).ok_or_else(|| format!("missing string param {k}"))
}

fn u(p: &Value, k: &str) -> Result<u32, String> {
    p.get(k).and_then(Value::as_u64).map(|v| v as u32).ok_or_else(|| format!("missing integer param {k}"))
}

/// Handle one request. `worker_id` comes from the authenticated hello, never from params.
pub fn dispatch(queue: &Queue, worker_id: &str, method: &str, p: &Value) -> Result<Value, (i64, String)> {
    let bad = |e: String| (BAD_PARAMS, e);
    let q = |e: QueueError| match e {
        QueueError::LeaseLost => (LEASE_LOST, "lease lost".to_string()),
        other => (INTERNAL, other.to_string()),
    };
    match method {
        "job.lease" => {
            let job = queue.lease(s(p, "pool").map_err(bad)?, worker_id, u(p, "lease_secs").map_err(bad)?).map_err(q)?;
            Ok(job.map_or(Value::Null, |j| json!({"id": j.id, "pool": j.pool, "attempt": j.attempt, "payload": j.payload})))
        }
        "job.heartbeat" => {
            queue.heartbeat(s(p, "job_id").map_err(bad)?, worker_id, u(p, "lease_secs").map_err(bad)?).map_err(q)?;
            Ok(json!({"ok": true}))
        }
        "job.complete" => {
            let result = p.get("result").cloned().unwrap_or(Value::Null);
            queue.complete(s(p, "job_id").map_err(bad)?, worker_id, result).map_err(q)?;
            Ok(json!({"ok": true}))
        }
        "job.fail" => {
            let err = JobError {
                message: s(p, "message").map_err(bad)?.to_string(),
                retryable: p.get("retryable").and_then(Value::as_bool).unwrap_or(false),
            };
            queue.fail(s(p, "job_id").map_err(bad)?, worker_id, err).map_err(q)?;
            Ok(json!({"ok": true}))
        }
        other => Err((NO_METHOD, format!("no such method: {other}"))),
    }
}

/// Serve requests until the peer disconnects.
pub async fn serve_worker(mut conn: Connection, worker_id: String, queue: Arc<Queue>) {
    while let Ok(Some(req)) = conn.recv().await {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(Value::Null);
        let reply = match dispatch(&queue, &worker_id, method, &params) {
            Ok(v) => reply_ok(&id, v),
            Err((code, msg)) => reply_err(&id, code, &msg, None),
        };
        if conn.send(&reply).await.is_err() {
            break;
        }
    }
}
