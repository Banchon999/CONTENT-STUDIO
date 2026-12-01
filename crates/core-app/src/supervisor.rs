//! Spawns the Python worker, hands it the token over stdin, and restarts it with backoff when it dies.
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ipc::{Address, Server, ServerConfig, Token, CONTRACT_VERSION};
use queue::Queue;
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::rpc_server::serve_worker;

#[derive(Debug, Clone)]
pub struct WorkerSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub pools: Vec<String>,
    pub lease_secs: u32,
    pub reap_interval: Duration,
    /// A worker that ran at least this long before exiting counts as healthy: the restart counter
    /// (and so the backoff) starts over. 60 s in the app.
    pub healthy_after: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerStatus {
    Starting,
    Ready,
    Crashed { restarts: u32 },
    Stopped,
}

/// Restart delay after `restarts` consecutive crashes: 1, 2, 4, 8, 16, then 30 s.
pub fn backoff(restarts: u32) -> Duration {
    Duration::from_secs((1u64 << restarts.min(5)).min(30))
}

pub struct Supervisor {
    status: watch::Receiver<WorkerStatus>,
    pid: Arc<Mutex<Option<u32>>>,
    token: Token,
    shutdown: watch::Sender<bool>,
    tasks: Vec<JoinHandle<()>>,
}

impl Supervisor {
    pub async fn start(spec: WorkerSpec, queue: Arc<Queue>) -> std::io::Result<Supervisor> {
        let token = Token::generate();
        let cfg = ServerConfig {
            address: Address::unique("acs-core"),
            token: token.clone(),
            contract_version: CONTRACT_VERSION.to_string(),
            hello_timeout: Duration::from_secs(5),
        };
        let server = Arc::new(Server::bind(&cfg)?);
        let (status_tx, status) = watch::channel(WorkerStatus::Starting);
        let status_tx = Arc::new(status_tx);
        let (shutdown, shutdown_rx) = watch::channel(false);
        let pid = Arc::new(Mutex::new(None));
        let current_worker = Arc::new(Mutex::new(String::new()));

        let accept = {
            let (server, cfg, queue, status_tx, current) =
                (server.clone(), cfg.clone(), queue.clone(), status_tx.clone(), current_worker.clone());
            let mut stop = shutdown_rx.clone();
            tokio::spawn(async move {
                loop {
                    let conn = tokio::select! {
                        _ = stop.changed() => break,
                        c = server.next_connection() => match c { Ok(c) => c, Err(_) => continue },
                    };
                    let (cfg, queue, status_tx, current) = (cfg.clone(), queue.clone(), status_tx.clone(), current.clone());
                    tokio::spawn(async move {
                        let mut conn = conn;
                        let Ok(hello) = cfg.authenticate(&mut conn).await else { return };
                        if *current.lock().unwrap() == hello.peer_id {
                            status_tx.send_replace(WorkerStatus::Ready);
                        }
                        serve_worker(conn, hello.peer_id, queue).await;
                    });
                }
            })
        };

        let reaper = {
            let queue = queue.clone();
            let mut stop = shutdown_rx.clone();
            let every = spec.reap_interval;
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = stop.changed() => break,
                        _ = tokio::time::sleep(every) => { let _ = queue.reap_expired(); }
                    }
                }
            })
        };

        let runner = {
            let (pid, status_tx, current) = (pid.clone(), status_tx.clone(), current_worker.clone());
            let (token, address) = (token.clone(), cfg.address.client_path());
            let mut stop = shutdown_rx.clone();
            tokio::spawn(async move {
                let mut restarts = 0u32;
                for generation in 1u64.. {
                    let worker_id = format!("worker-{generation}");
                    *current.lock().unwrap() = worker_id.clone();
                    status_tx.send_replace(WorkerStatus::Starting);
                    let mut child = match spawn_worker(&spec, &token, &address, &worker_id).await {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::warn!(error = %e, program = %spec.program.display(), "could not start the AI worker");
                            restarts += 1;
                            status_tx.send_replace(WorkerStatus::Crashed { restarts });
                            tokio::select! {
                                _ = stop.changed() => { status_tx.send_replace(WorkerStatus::Stopped); break; }
                                _ = tokio::time::sleep(backoff(restarts - 1)) => {}
                            }
                            continue;
                        }
                    };
                    let spawned_at = Instant::now();
                    *pid.lock().unwrap() = child.id();
                    let stopped = tokio::select! {
                        _ = stop.changed() => true,
                        _ = child.wait() => false,
                    };
                    if stopped {
                        let _ = child.kill().await;
                        *pid.lock().unwrap() = None;
                        status_tx.send_replace(WorkerStatus::Stopped);
                        break;
                    }
                    *pid.lock().unwrap() = None;
                    if spawned_at.elapsed() >= spec.healthy_after {
                        restarts = 0;
                    }
                    restarts += 1;
                    tracing::warn!(restarts, "AI worker exited; restarting");
                    status_tx.send_replace(WorkerStatus::Crashed { restarts });
                    tokio::select! {
                        _ = stop.changed() => { status_tx.send_replace(WorkerStatus::Stopped); break; }
                        _ = tokio::time::sleep(backoff(restarts - 1)) => {}
                    }
                }
            })
        };

        Ok(Supervisor { status, pid, token, shutdown, tasks: vec![accept, reaper, runner] })
    }

    pub fn status(&self) -> watch::Receiver<WorkerStatus> {
        self.status.clone()
    }

    pub fn current_pid(&self) -> Option<u32> {
        *self.pid.lock().unwrap()
    }

    /// A cheap handle that reports the current worker pid (for owners that keep the supervisor elsewhere).
    pub fn pid_probe(&self) -> std::sync::Arc<dyn Fn() -> Option<u32> + Send + Sync> {
        let pid = self.pid.clone();
        std::sync::Arc::new(move || *pid.lock().unwrap())
    }

    #[doc(hidden)]
    pub fn token_for_test(&self) -> &str {
        self.token.as_str()
    }

    pub async fn shutdown(self) {
        let _ = self.shutdown.send(true);
        for t in self.tasks {
            let _ = t.await;
        }
    }
}

async fn spawn_worker(
    spec: &WorkerSpec,
    token: &Token,
    address: &str,
    worker_id: &str,
) -> std::io::Result<tokio::process::Child> {
    let mut cmd = tokio::process::Command::new(&spec.program);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash from the GUI app
    let mut child = cmd
        .args(&spec.args)
        .env("ACS_IPC_ADDRESS", address)
        .env("ACS_WORKER_ID", worker_id)
        .env("ACS_POOLS", spec.pools.join(","))
        .env("ACS_LEASE_SECS", spec.lease_secs.to_string())
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    stdin.write_all(format!("{}\n", token.as_str()).as_bytes()).await?;
    drop(stdin);
    Ok(child)
}
