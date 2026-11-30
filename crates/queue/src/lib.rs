//! Durable job queue on SQLite with leases and heartbeats. Owned by Rust Core.
use std::sync::{Arc, Mutex};

use serde_json::Value;
use storage::rusqlite::{params, Connection, OptionalExtension};

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
}

pub struct SystemClock;
impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        chrono::Utc::now().timestamp_millis()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub id: String,
    pub pool: String,
    pub payload: Value,
    pub attempt: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Leased,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    fn parse(s: &str) -> JobStatus {
        match s {
            "queued" => JobStatus::Queued,
            "leased" => JobStatus::Leased,
            "succeeded" => JobStatus::Succeeded,
            "failed" => JobStatus::Failed,
            _ => JobStatus::Cancelled,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JobRecord {
    pub id: String,
    pub status: JobStatus,
    pub attempt: u32,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JobError {
    pub message: String,
    /// Transient failures are retried; permanent ones (e.g. quota exhausted) are not.
    pub retryable: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error("lease lost (expired or held by another worker)")]
    LeaseLost,
    #[error("job {0} not found")]
    NotFound(String),
    #[error(transparent)]
    Sqlite(#[from] storage::rusqlite::Error),
}

pub struct Queue {
    conn: Mutex<Connection>,
    clock: Arc<dyn Clock>,
}

fn now_text() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

impl Queue {
    pub fn new(conn: Connection, clock: Arc<dyn Clock>) -> Queue {
        Queue { conn: Mutex::new(conn), clock }
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn enqueue(&self, pool: &str, payload: Value, max_attempts: u32) -> Result<String, QueueError> {
        let id = ulid::Ulid::new().to_string();
        let t = now_text();
        self.db().execute(
            "INSERT INTO jobs(id, pool, status, payload, max_attempts, created_at, updated_at) VALUES (?1,?2,'queued',?3,?4,?5,?5)",
            params![id, pool, payload.to_string(), max_attempts, t],
        )?;
        Ok(id)
    }

    pub fn lease(&self, pool: &str, worker_id: &str, lease_secs: u32) -> Result<Option<Job>, QueueError> {
        let now = self.clock.now_ms();
        let mut db = self.db();
        let tx = db.transaction()?;
        let row: Option<(String, String, u32)> = tx
            .query_row(
                "UPDATE jobs SET status='leased', lease_owner=?2, lease_expires_at=?3, attempt=attempt+1, updated_at=?4
                 WHERE id = (SELECT id FROM jobs WHERE pool=?1 AND status='queued' ORDER BY created_at, id LIMIT 1)
                 RETURNING id, payload, attempt",
                params![pool, worker_id, now + lease_secs as i64 * 1000, now_text()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((id, payload, attempt)) = row else { return Ok(None) };
        tx.execute(
            "INSERT INTO job_attempts(job_id, attempt, worker_id, started_at) VALUES (?1,?2,?3,?4)",
            params![id, attempt, worker_id, now_text()],
        )?;
        tx.commit()?;
        Ok(Some(Job {
            id,
            pool: pool.to_string(),
            payload: serde_json::from_str(&payload).unwrap_or(Value::Null),
            attempt,
        }))
    }

    /// Fails with `LeaseLost` unless `worker_id` holds an unexpired lease on the job.
    fn owned(&self, db: &Connection, job_id: &str, worker_id: &str) -> Result<u32, QueueError> {
        let row: Option<(String, Option<String>, Option<i64>, u32)> = db
            .query_row("SELECT status, lease_owner, lease_expires_at, attempt FROM jobs WHERE id=?1", [job_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?;
        let (status, owner, expires, attempt) = row.ok_or_else(|| QueueError::NotFound(job_id.to_string()))?;
        let live = status == "leased" && owner.as_deref() == Some(worker_id) && expires.unwrap_or(0) >= self.clock.now_ms();
        if live { Ok(attempt) } else { Err(QueueError::LeaseLost) }
    }

    fn end_attempt(db: &Connection, job_id: &str, attempt: u32, outcome: &str) -> Result<(), QueueError> {
        db.execute(
            "UPDATE job_attempts SET ended_at=?3, outcome=?4 WHERE job_id=?1 AND attempt=?2",
            params![job_id, attempt, now_text(), outcome],
        )?;
        Ok(())
    }

    pub fn heartbeat(&self, job_id: &str, worker_id: &str, lease_secs: u32) -> Result<(), QueueError> {
        let db = self.db();
        self.owned(&db, job_id, worker_id)?;
        db.execute(
            "UPDATE jobs SET lease_expires_at=?2, updated_at=?3 WHERE id=?1",
            params![job_id, self.clock.now_ms() + lease_secs as i64 * 1000, now_text()],
        )?;
        Ok(())
    }

    pub fn complete(&self, job_id: &str, worker_id: &str, result: Value) -> Result<(), QueueError> {
        let db = self.db();
        let attempt = self.owned(&db, job_id, worker_id)?;
        db.execute(
            "UPDATE jobs SET status='succeeded', result=?2, lease_owner=NULL, lease_expires_at=NULL, updated_at=?3 WHERE id=?1",
            params![job_id, result.to_string(), now_text()],
        )?;
        Self::end_attempt(&db, job_id, attempt, "succeeded")
    }

    pub fn fail(&self, job_id: &str, worker_id: &str, error: JobError) -> Result<(), QueueError> {
        let db = self.db();
        let attempt = self.owned(&db, job_id, worker_id)?;
        let max: u32 = db.query_row("SELECT max_attempts FROM jobs WHERE id=?1", [job_id], |r| r.get(0))?;
        let next = if error.retryable && attempt < max { "queued" } else { "failed" };
        db.execute(
            "UPDATE jobs SET status=?2, error=?3, lease_owner=NULL, lease_expires_at=NULL, updated_at=?4 WHERE id=?1",
            params![job_id, next, error.message, now_text()],
        )?;
        Self::end_attempt(&db, job_id, attempt, if error.retryable { "error_retryable" } else { "error_permanent" })
    }

    /// Return jobs whose lease expired to the queue (or fail them after `max_attempts`). Returns how many.
    pub fn reap_expired(&self) -> Result<u32, QueueError> {
        let db = self.db();
        let now = self.clock.now_ms();
        db.execute(
            "UPDATE job_attempts SET ended_at=?2, outcome='lease_expired'
             WHERE ended_at IS NULL AND job_id IN (SELECT id FROM jobs WHERE status='leased' AND lease_expires_at < ?1)",
            params![now, now_text()],
        )?;
        let n = db.execute(
            "UPDATE jobs SET status = CASE WHEN attempt >= max_attempts THEN 'failed' ELSE 'queued' END,
                    error = CASE WHEN attempt >= max_attempts THEN 'lease expired too many times' ELSE error END,
                    lease_owner=NULL, lease_expires_at=NULL, updated_at=?2
             WHERE status='leased' AND lease_expires_at < ?1",
            params![now, now_text()],
        )?;
        Ok(n as u32)
    }

    pub fn get(&self, job_id: &str) -> Result<JobRecord, QueueError> {
        self.db()
            .query_row("SELECT status, attempt, result, error FROM jobs WHERE id=?1", [job_id], |r| {
                let status: String = r.get(0)?;
                let result: Option<String> = r.get(2)?;
                Ok(JobRecord {
                    id: job_id.to_string(),
                    status: JobStatus::parse(&status),
                    attempt: r.get(1)?,
                    result: result.and_then(|s| serde_json::from_str(&s).ok()),
                    error: r.get(3)?,
                })
            })
            .optional()?
            .ok_or_else(|| QueueError::NotFound(job_id.to_string()))
    }

    /// Number of attempts recorded for the job.
    pub fn attempts(&self, job_id: &str) -> Result<u32, QueueError> {
        Ok(self.db().query_row("SELECT count(*) FROM job_attempts WHERE job_id=?1", [job_id], |r| r.get(0))?)
    }
}
