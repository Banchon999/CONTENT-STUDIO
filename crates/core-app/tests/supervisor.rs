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
        healthy_after: Duration::from_secs(60),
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

async fn crashes_seen(sup: &Supervisor, n: usize, limit: Duration) -> Vec<u32> {
    let mut rx = sup.status();
    let mut seen = Vec::new();
    let mut was_crashed = false;
    let t = Instant::now();
    while seen.len() < n {
        assert!(t.elapsed() < limit, "only saw crashes {seen:?}");
        // Each transition into Crashed is one crash (the counter may repeat after a reset).
        match rx.borrow_and_update().clone() {
            WorkerStatus::Crashed { restarts } if !was_crashed => {
                seen.push(restarts);
                was_crashed = true;
            }
            WorkerStatus::Crashed { .. } => {}
            _ => was_crashed = false,
        }
        let _ = tokio::time::timeout(Duration::from_millis(20), rx.changed()).await;
    }
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn backoff_resets_after_a_healthy_minute() {
    // A worker that runs longer than `healthy_after` and then exits is a fresh failure, not the
    // Nth in a row, so the restart counter (and the backoff) starts over.
    let t = tempfile::tempdir().unwrap();
    let mut s = spec(30);
    s.args = vec!["-c".into(), "import time; time.sleep(0.6)".into()];
    s.healthy_after = Duration::from_millis(300);
    let sup = Supervisor::start(s, queue(&t)).await.unwrap();
    let seen = crashes_seen(&sup, 3, Duration::from_secs(20)).await;
    assert!(seen.iter().all(|&r| r == 1), "restart counter should reset each time: {seen:?}");
    sup.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn quick_crashes_still_back_off() {
    let t = tempfile::tempdir().unwrap();
    let mut s = spec(30);
    s.args = vec!["-c".into(), "raise SystemExit(3)".into()];
    s.healthy_after = Duration::from_secs(60);
    let sup = Supervisor::start(s, queue(&t)).await.unwrap();
    let seen = crashes_seen(&sup, 2, Duration::from_secs(20)).await;
    assert_eq!(seen, vec![1, 2]);
    sup.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_interrupts_spawn_failure_backoff() {
    let t = tempfile::tempdir().unwrap();
    let mut s = spec(30);
    s.program = t.path().join("no-such-python");
    let sup = Supervisor::start(s, queue(&t)).await.unwrap();
    crashes_seen(&sup, 1, Duration::from_secs(5)).await;
    let started = Instant::now();
    sup.shutdown().await;
    assert!(started.elapsed() < Duration::from_millis(500), "shutdown waited out the backoff: {:?}", started.elapsed());
}
