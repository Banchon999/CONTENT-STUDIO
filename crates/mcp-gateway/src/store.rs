use std::path::Path;
use std::sync::Mutex;

use serde_json::{json, Value};
use storage::rusqlite::{params, Connection, OptionalExtension};

use crate::Contracts;

#[derive(Debug, thiserror::Error)]
pub enum HandoffError {
    #[error("task not found")]
    NotFound,
    #[error("task already claimed")]
    AlreadyClaimed,
    #[error("task cannot be claimed in status {0}")]
    NotClaimable(String),
    #[error("task is not claimed by this client")]
    NotClaimed,
    #[error("a different result was already submitted for this task")]
    AlreadySubmitted,
    #[error("result does not match schema {schema}: {details}")]
    InvalidResult { schema: String, details: String },
    #[error("invalid task: {0}")]
    InvalidTask(String),
    #[error(transparent)]
    Sqlite(#[from] storage::rusqlite::Error),
    #[error(transparent)]
    Storage(#[from] storage::StorageError),
}

/// Handoff tasks of one project (rows in its project.db).
pub struct HandoffStore {
    conn: Mutex<Connection>,
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

impl HandoffStore {
    pub fn open(project_db: &Path) -> Result<Self, HandoffError> {
        Ok(Self { conn: Mutex::new(storage::open_project_db(project_db)?) })
    }

    pub fn insert_task(&self, task: &Value) -> Result<(), HandoffError> {
        Contracts::global().validate("HandoffTask", task).map_err(|e| HandoffError::InvalidTask(e.join("; ")))?;
        let db = self.conn.lock().unwrap();
        db.execute(
            "INSERT INTO handoff_tasks(id, status, to_client, task_json, updated_at) VALUES (?1,?2,?3,?4,?5)",
            params![task["task_id"].as_str(), task["status"].as_str(), task["to"]["id"].as_str(), task.to_string(), now()],
        )?;
        Self::event(&db, task["task_id"].as_str().unwrap_or(""), "created", "studio", None)?;
        Ok(())
    }

    fn event(db: &Connection, task_id: &str, event: &str, actor: &str, data: Option<&Value>) -> Result<(), HandoffError> {
        db.execute(
            "INSERT INTO handoff_events(task_id, event, actor, data, at) VALUES (?1,?2,?3,?4,?5)",
            params![task_id, event, actor, data.map(|d| d.to_string()), now()],
        )?;
        Ok(())
    }

    pub fn status(&self, task_id: &str) -> Result<String, HandoffError> {
        self.conn
            .lock()
            .unwrap()
            .query_row("SELECT status FROM handoff_tasks WHERE id=?1", [task_id], |r| r.get(0))
            .optional()?
            .ok_or(HandoffError::NotFound)
    }

    pub fn contains(&self, task_id: &str) -> bool {
        self.status(task_id).is_ok()
    }

    pub fn list_assigned(&self, client: &str) -> Result<Vec<Value>, HandoffError> {
        let db = self.conn.lock().unwrap();
        let mut st = db.prepare(
            "SELECT task_json, status FROM handoff_tasks WHERE to_client=?1 AND status='ready_for_handoff' ORDER BY id",
        )?;
        let rows = st.query_map([client], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (json, status) = row?;
            let t: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
            out.push(json!({
                "task_id": t["task_id"], "task_type": t["task_type"], "objective": t["objective"],
                "status": status, "expires_at": t["expires_at"],
            }));
        }
        Ok(out)
    }

    /// Full task for its assigned client, with the live status.
    pub fn get(&self, task_id: &str, client: &str) -> Result<Value, HandoffError> {
        let row: Option<(String, String, String)> = self
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT task_json, status, to_client FROM handoff_tasks WHERE id=?1", [task_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        match row {
            Some((json, status, to)) if to == client => {
                let mut t: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
                t["status"] = Value::String(status);
                Ok(t)
            }
            _ => Err(HandoffError::NotFound),
        }
    }

    pub fn claim(&self, task_id: &str, client: &str) -> Result<(), HandoffError> {
        self.get(task_id, client)?;
        let mut db = self.conn.lock().unwrap();
        let tx = db.transaction()?;
        let (status, claimed_by): (String, Option<String>) =
            tx.query_row("SELECT status, claimed_by FROM handoff_tasks WHERE id=?1", [task_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        match status.as_str() {
            "ready_for_handoff" => {}
            // A retried claim (e.g. the reply was lost) by the same client is a success, not an error.
            "claimed" if claimed_by.as_deref() == Some(client) => return Ok(()),
            "claimed" => return Err(HandoffError::AlreadyClaimed),
            other => return Err(HandoffError::NotClaimable(other.to_string())),
        }
        tx.execute(
            "UPDATE handoff_tasks SET status='claimed', claimed_by=?2, updated_at=?3 WHERE id=?1",
            params![task_id, client, now()],
        )?;
        Self::event(&tx, task_id, "claimed", client, None)?;
        tx.commit()?;
        Ok(())
    }

    /// Accept a result only from the claiming client and only if it matches the task's expected schema.
    pub fn submit_result(&self, task_id: &str, client: &str, result: &Value) -> Result<(), HandoffError> {
        let task = self.get(task_id, client)?;
        let mut db = self.conn.lock().unwrap();
        let (status, claimed_by, previous): (String, Option<String>, Option<String>) = db.query_row(
            "SELECT status, claimed_by, result_json FROM handoff_tasks WHERE id=?1",
            [task_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        if status == "submitted" && claimed_by.as_deref() == Some(client) {
            // Retrying the same submit is fine; a different result needs a new task.
            let same = previous.and_then(|p| serde_json::from_str::<Value>(&p).ok()).is_some_and(|p| p == *result);
            return if same { Ok(()) } else { Err(HandoffError::AlreadySubmitted) };
        }
        if status != "claimed" || claimed_by.as_deref() != Some(client) {
            return Err(HandoffError::NotClaimed);
        }
        let schema = task["expected_output"]["schema_ref"].as_str().unwrap_or("").to_string();
        if let Err(errs) = Contracts::global().validate(&schema, result) {
            Self::event(&db, task_id, "result_rejected", client, Some(&json!({"errors": errs})))?;
            return Err(HandoffError::InvalidResult { schema, details: errs.join("; ") });
        }
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE handoff_tasks SET status='submitted', result_json=?2, updated_at=?3 WHERE id=?1",
            params![task_id, result.to_string(), now()],
        )?;
        Self::event(&tx, task_id, "submitted", client, None)?;
        tx.commit()?;
        Ok(())
    }
}
