use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_app::supervisor::{backoff, Supervisor, WorkerSpec, WorkerStatus};
use queue::{JobStatus, Queue, SystemClock};
use serde_json::json;

fn python() -> PathBuf {
    if let Ok(p) = std::env::var("ACS_TEST_PYTHON") {
        return p.into();
    }
    let venv = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../python/ai-worker/.venv");
    let p = if cfg!(windows) { venv.join("Scripts/python.exe") } else { venv.join("bin/python") };
    assert!(p.exists(), "run `uv sync` in python/ai-worker first ({})", p.display());
    p
}

fn spec(lease_secs: u32) -> WorkerSpec {
    WorkerSpec {
        program: python(),
        args: vec!["-m".into(), "ai_worker".into()],
        pools: vec!["llm".into()],
        lease_secs,
        reap_interval: Duration::from_millis(200),
    }
}

fn queue(dir: &tempfile::TempDir) -> Arc<Queue> {
    let conn = storage::open_project_db(&dir.path().join("jobs.db")).unwrap();
    Arc::new(Queue::new(conn, Arc::new(SystemClock)))
}

async fn wait_for(q: &Queue, id: &str, status: JobStatus, limit: Duration) {
    let t = Instant::now();
    while q.get(id).unwrap().status != status {
        assert!(t.elapsed() < limit, "job {id} did not reach {status:?}; now {:?}", q.get(id).unwrap());
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[test]
fn backoff_doubles_up_to_30_seconds() {
    let secs: Vec<u64> = (0..7).map(|n| backoff(n).as_secs()).collect();
    assert_eq!(secs, vec![1, 2, 4, 8, 16, 30, 30]);
}

#[tokio::test(flavor = "multi_thread")]
async fn python_worker_becomes_ready_and_completes_a_job() {
    let dir = tempfile::tempdir().unwrap();
    let q = queue(&dir);
    let sup = Supervisor::start(spec(30), q.clone()).await.unwrap();
    let mut status = sup.status();
    tokio::time::timeout(Duration::from_secs(20), status.wait_for(|s| *s == WorkerStatus::Ready)).await.unwrap().unwrap();
    let id = q.enqueue("llm", json!({"kind": "echo", "text": "สวัสดี"}), 3).unwrap();
    wait_for(&q, &id, JobStatus::Succeeded, Duration::from_secs(10)).await;
    assert_eq!(q.get(&id).unwrap().result, Some(json!({"text": "สวัสดี"})));
    sup.shutdown().await;
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn token_is_not_on_the_command_line_or_in_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let sup = Supervisor::start(spec(30), queue(&dir)).await.unwrap();
    let mut status = sup.status();
    tokio::time::timeout(Duration::from_secs(20), status.wait_for(|s| *s == WorkerStatus::Ready)).await.unwrap().unwrap();
    let pid = sup.current_pid().expect("worker running");
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap();
    let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap();
    let token = sup.token_for_test();
    assert!(!String::from_utf8_lossy(&cmdline).contains(token));
    assert!(!String::from_utf8_lossy(&environ).contains(token));
    sup.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn killed_worker_is_restarted_and_its_job_finishes_exactly_once() {
    let dir = tempfile::tempdir().unwrap();
    let q = queue(&dir);
    let sup = Supervisor::start(spec(1), q.clone()).await.unwrap();
    let id = q.enqueue("llm", json!({"kind": "sleep", "seconds": 2}), 5).unwrap();
    wait_for(&q, &id, JobStatus::Leased, Duration::from_secs(20)).await;
    let first = sup.current_pid().unwrap();
    kill(first);
    let mut status = sup.status();
    tokio::time::timeout(Duration::from_secs(10), status.wait_for(|s| matches!(s, WorkerStatus::Crashed { .. })))
        .await
        .unwrap()
        .unwrap();
    wait_for(&q, &id, JobStatus::Succeeded, Duration::from_secs(30)).await;
    assert_ne!(sup.current_pid(), Some(first), "a new worker process must be running");
    assert_eq!(q.attempts(&id).unwrap(), 2, "one lost attempt, one successful attempt");
    sup.shutdown().await;
}

fn kill(pid: u32) {
    let status = if cfg!(windows) {
        std::process::Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).status()
    } else {
        std::process::Command::new("kill").args(["-9", &pid.to_string()]).status()
    };
    assert!(status.unwrap().success());
}
