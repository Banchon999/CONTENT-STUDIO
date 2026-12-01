//! Starts the Python worker only when the first AI job needs it (ADR-001, Spec §3.3 lazy start).
use std::sync::Arc;

use queue::Queue;
use tokio::sync::{watch, Mutex};

use crate::supervisor::{Supervisor, WorkerSpec, WorkerStatus};

type PidProbe = Arc<dyn Fn() -> Option<u32> + Send + Sync>;

pub struct LazyWorker {
    spec: WorkerSpec,
    queue: Arc<Queue>,
    sup: Mutex<Option<Supervisor>>,
    status: std::sync::Mutex<Option<watch::Receiver<WorkerStatus>>>,
    pid_probe: std::sync::Mutex<Option<PidProbe>>,
}

impl LazyWorker {
    pub fn new(spec: WorkerSpec, queue: Arc<Queue>) -> LazyWorker {
        LazyWorker { spec, queue, sup: Mutex::new(None), status: Default::default(), pid_probe: Default::default() }
    }

    pub fn is_started(&self) -> bool {
        self.status.lock().unwrap().is_some()
    }

    /// Start the supervisor once; later calls are no-ops. Errors are reported through the status channel.
    pub async fn ensure_started(&self) {
        let mut guard = self.sup.lock().await;
        if guard.is_some() {
            return;
        }
        match Supervisor::start(self.spec.clone(), self.queue.clone()).await {
            Ok(sup) => {
                *self.status.lock().unwrap() = Some(sup.status());
                let probe = sup.pid_probe();
                *self.pid_probe.lock().unwrap() = Some(probe);
                *guard = Some(sup);
            }
            Err(e) => tracing::error!(error = %e, "could not start the AI worker"),
        }
    }

    pub fn status(&self) -> Option<watch::Receiver<WorkerStatus>> {
        self.status.lock().unwrap().clone()
    }

    pub fn current_pid(&self) -> Option<u32> {
        self.pid_probe.lock().unwrap().as_ref().and_then(|f| f())
    }

    pub async fn shutdown(&self) {
        if let Some(sup) = self.sup.lock().await.take() {
            sup.shutdown().await;
        }
    }
}
