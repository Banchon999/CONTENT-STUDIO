use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use queue::{Clock, JobError, JobStatus, Queue, QueueError};
use serde_json::json;

struct FakeClock(AtomicI64);
impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}
impl FakeClock {
    fn advance_secs(&self, s: i64) {
        self.0.fetch_add(s * 1000, Ordering::SeqCst);
    }
}

fn setup() -> (tempfile::TempDir, Queue, Arc<FakeClock>) {
    let dir = tempfile::tempdir().unwrap();
    let conn = storage::open_project_db(&dir.path().join("q.db")).unwrap();
    let clock = Arc::new(FakeClock(AtomicI64::new(1_000_000)));
    (dir, Queue::new(conn, clock.clone()), clock)
}

#[test]
fn lease_hands_out_a_job_once() {
    let (_d, q, _c) = setup();
    let id = q.enqueue("llm", json!({"kind": "echo", "text": "สวัสดี"}), 5).unwrap();
    let job = q.lease("llm", "w1", 30).unwrap().expect("job available");
    assert_eq!(job.id, id);
    assert_eq!(job.attempt, 1);
    assert_eq!(job.payload["text"], "สวัสดี");
    assert!(q.lease("llm", "w2", 30).unwrap().is_none());
    assert!(q.lease("tts", "w1", 30).unwrap().is_none(), "pools are separate");
}

#[test]
fn expired_lease_is_requeued_with_next_attempt() {
    let (_d, q, c) = setup();
    let id = q.enqueue("llm", json!({}), 5).unwrap();
    q.lease("llm", "w1", 30).unwrap().unwrap();
    c.advance_secs(31);
    assert_eq!(q.reap_expired().unwrap(), 1);
    let again = q.lease("llm", "w2", 30).unwrap().unwrap();
    assert_eq!((again.id.as_str(), again.attempt), (id.as_str(), 2));
    assert_eq!(q.attempts(&id).unwrap(), 2);
}

#[test]
fn heartbeat_extends_the_lease() {
    let (_d, q, c) = setup();
    let id = q.enqueue("llm", json!({}), 5).unwrap();
    q.lease("llm", "w1", 30).unwrap().unwrap();
    c.advance_secs(20);
    q.heartbeat(&id, "w1", 30).unwrap();
    c.advance_secs(20);
    assert_eq!(q.reap_expired().unwrap(), 0);
}

#[test]
fn complete_after_lease_expiry_is_refused() {
    let (_d, q, c) = setup();
    let id = q.enqueue("llm", json!({}), 5).unwrap();
    q.lease("llm", "w1", 30).unwrap().unwrap();
    c.advance_secs(31);
    assert!(matches!(q.complete(&id, "w1", json!({})), Err(QueueError::LeaseLost)));
    assert!(matches!(q.heartbeat(&id, "w1", 30), Err(QueueError::LeaseLost)));
}

#[test]
fn only_the_lease_owner_can_complete() {
    let (_d, q, _c) = setup();
    let id = q.enqueue("llm", json!({}), 5).unwrap();
    q.lease("llm", "w1", 30).unwrap().unwrap();
    assert!(matches!(q.complete(&id, "w2", json!({})), Err(QueueError::LeaseLost)));
    q.complete(&id, "w1", json!({"ok": true})).unwrap();
    let rec = q.get(&id).unwrap();
    assert_eq!(rec.status, JobStatus::Succeeded);
    assert_eq!(rec.result, Some(json!({"ok": true})));
}

#[test]
fn reaping_past_max_attempts_fails_the_job() {
    let (_d, q, c) = setup();
    let id = q.enqueue("llm", json!({}), 2).unwrap();
    for _ in 0..2 {
        q.lease("llm", "w", 30).unwrap().unwrap();
        c.advance_secs(31);
        q.reap_expired().unwrap();
    }
    assert_eq!(q.get(&id).unwrap().status, JobStatus::Failed);
    assert!(q.lease("llm", "w", 30).unwrap().is_none());
}

#[test]
fn fail_retryable_requeues_and_permanent_fails() {
    let (_d, q, _c) = setup();
    let a = q.enqueue("tts", json!({}), 5).unwrap();
    q.lease("tts", "w", 30).unwrap().unwrap();
    q.fail(&a, "w", JobError { message: "network reset".into(), retryable: true }).unwrap();
    assert_eq!(q.get(&a).unwrap().status, JobStatus::Queued);
    q.lease("tts", "w", 30).unwrap().unwrap();
    q.fail(&a, "w", JobError { message: "quota exhausted".into(), retryable: false }).unwrap();
    let rec = q.get(&a).unwrap();
    assert_eq!(rec.status, JobStatus::Failed);
    assert_eq!(rec.error.as_deref(), Some("quota exhausted"));
}
