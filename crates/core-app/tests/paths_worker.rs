use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_app::paths::AppPaths;
use core_app::supervisor::{WorkerSpec, WorkerStatus};
use core_app::worker::LazyWorker;
use queue::{JobStatus, Queue, SystemClock};
use serde_json::json;

fn python() -> PathBuf {
    let venv = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../python/ai-worker/.venv");
    if cfg!(windows) { venv.join("Scripts/python.exe") } else { venv.join("bin/python") }
}

fn spec() -> WorkerSpec {
    WorkerSpec {
        program: python(),
        args: vec!["-m".into(), "ai_worker".into()],
        pools: vec!["llm".into()],
        lease_secs: 30,
        reap_interval: Duration::from_millis(200),
        healthy_after: Duration::from_secs(60),
    }
}

#[test]
fn paths_under_root_are_separate_and_created() {
    let t = tempfile::tempdir().unwrap();
    let p = AppPaths::under(t.path());
    p.ensure().unwrap();
    for d in [&p.data_dir, &p.cache_dir, &p.logs_dir, &p.projects_root] {
        assert!(d.is_dir(), "{}", d.display());
    }
    assert!(p.project_cache("X").ends_with("cache/X"));
    assert_eq!(p.app_db(), p.data_dir.join("app.db"));
}

fn app_queue(p: &AppPaths) -> Arc<Queue> {
    p.ensure().unwrap();
    Arc::new(Queue::new(storage::open_app_db(&p.app_db()).unwrap(), Arc::new(SystemClock)))
}

#[tokio::test(flavor = "multi_thread")]
async fn worker_is_not_spawned_until_needed() {
    let t = tempfile::tempdir().unwrap();
    let p = AppPaths::under(t.path());
    let q = app_queue(&p);
    let w = LazyWorker::new(spec(), q.clone());
    assert!(!w.is_started());
    assert!(w.status().is_none());
    w.ensure_started().await;
    let mut st = w.status().unwrap();
    tokio::time::timeout(Duration::from_secs(20), st.wait_for(|s| *s == WorkerStatus::Ready)).await.unwrap().unwrap();
    let id = q.enqueue("llm", json!({"kind": "echo", "text": "ok"}), 3).unwrap();
    let t0 = Instant::now();
    while q.get(&id).unwrap().status != JobStatus::Succeeded {
        assert!(t0.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    w.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ensure_started_twice_spawns_one_worker() {
    let t = tempfile::tempdir().unwrap();
    let p = AppPaths::under(t.path());
    let w = LazyWorker::new(spec(), app_queue(&p));
    w.ensure_started().await;
    let mut st = w.status().unwrap();
    tokio::time::timeout(Duration::from_secs(20), st.wait_for(|s| *s == WorkerStatus::Ready)).await.unwrap().unwrap();
    let pid = w.current_pid();
    w.ensure_started().await;
    assert_eq!(w.current_pid(), pid);
    w.shutdown().await;
}
