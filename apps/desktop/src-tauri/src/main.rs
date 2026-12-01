//! Desktop shell: AppCore (projects, assets, pack/unpack) behind Tauri commands, and the AI worker,
//! which starts lazily on the first AI job.
//! Set ACS_EXIT_AFTER_READY=1 to measure startup: the worker is started eagerly and the app appends one
//! JSON line to ACS_STARTUP_LOG (or stdout) once the UI and the worker are ready, then exits.
//! ACS_DATA_DIR overrides where app data, cache, logs and the default Projects folder live.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use core_app::app::AppCore;
use core_app::paths::AppPaths;
use core_app::supervisor::{WorkerSpec, WorkerStatus};
use core_app::worker::LazyWorker;
use queue::{Queue, SystemClock};
use tauri::{AppHandle, Emitter, Manager, RunEvent};

#[derive(Default)]
struct Timings {
    ui_ready_ms: Option<u128>,
    worker_ready_ms: Option<u128>,
}

struct AppState {
    started: Instant,
    timings: Mutex<Timings>,
    status: Mutex<WorkerStatus>,
    worker: Mutex<Option<Arc<LazyWorker>>>,
    core: Mutex<Option<Arc<AppCore>>>,
    reported: AtomicBool,
}

fn status_name(s: &WorkerStatus) -> &'static str {
    match s {
        WorkerStatus::Starting => "starting",
        WorkerStatus::Ready => "ready",
        WorkerStatus::Crashed { .. } => "crashed",
        WorkerStatus::Stopped => "stopped",
    }
}

fn venv_python(venv: PathBuf) -> PathBuf {
    if cfg!(windows) { venv.join("Scripts/python.exe") } else { venv.join("bin/python") }
}

/// `ACS_PYTHON`, else an `ai-worker/.venv` next to (or one level above) the executable (test kit layout),
/// else the repo's dev venv.
fn python_path() -> PathBuf {
    if let Ok(p) = std::env::var("ACS_PYTHON") {
        return p.into();
    }
    if let Ok(exe) = std::env::current_exe() {
        for dir in exe.ancestors().skip(1).take(2) {
            let p = venv_python(dir.join("ai-worker").join(".venv"));
            if p.exists() {
                return p;
            }
        }
    }
    venv_python(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../python/ai-worker/.venv"))
}

/// Preview spike B (M0): which benchmark the UI should run (`ACS_SPIKE=preview-b`), if any.
#[tauri::command]
fn spike_mode() -> Option<String> {
    std::env::var("ACS_SPIKE").ok()
}

/// Preview spike B: a synthetic RGBA frame, returned as raw bytes (no JSON/base64) like a native decoder would.
#[tauri::command]
fn spike_frame(width: u32, height: u32, seq: u32) -> tauri::ipc::Response {
    let mut buf = vec![0u8; (width * height * 4) as usize];
    let shade = (seq % 255) as u8;
    for (i, px) in buf.chunks_exact_mut(4).enumerate() {
        px[0] = shade;
        px[1] = (i % 255) as u8;
        px[2] = 128;
        px[3] = 255;
    }
    tauri::ipc::Response::new(buf)
}

/// Preview spike B: write the UI's result line (to ACS_STARTUP_LOG or stdout) and exit.
#[tauri::command]
fn spike_report(app: AppHandle, line: String) {
    match std::env::var("ACS_STARTUP_LOG") {
        Ok(path) => {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("log");
            writeln!(f, "{line}").expect("write log");
        }
        Err(_) => println!("{line}"),
    }
    app.exit(0);
}

#[tauri::command]
fn ui_ready(app: AppHandle, state: tauri::State<'_, Arc<AppState>>) {
    let mut t = state.timings.lock().unwrap();
    if t.ui_ready_ms.is_none() {
        t.ui_ready_ms = Some(state.started.elapsed().as_millis());
    }
    drop(t);
    maybe_report_and_exit(&app, &state);
}

fn maybe_report_and_exit(app: &AppHandle, state: &AppState) {
    if std::env::var("ACS_EXIT_AFTER_READY").is_err() {
        return;
    }
    let t = state.timings.lock().unwrap();
    let (Some(ui), Some(worker)) = (t.ui_ready_ms, t.worker_ready_ms) else { return };
    if state.reported.swap(true, Ordering::SeqCst) {
        return;
    }
    let line = serde_json::json!({
        "os": std::env::consts::OS,
        "ui_ready_ms": ui,
        "worker_ready_ms": worker,
        "worker_status": status_name(&state.status.lock().unwrap()),
    })
    .to_string();
    match std::env::var("ACS_STARTUP_LOG") {
        Ok(path) => {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("startup log");
            writeln!(f, "{line}").expect("write startup log");
        }
        Err(_) => println!("{line}"),
    }
    app.exit(0);
}

fn app_paths(app: &tauri::App) -> Result<AppPaths, Box<dyn std::error::Error>> {
    if let Ok(root) = std::env::var("ACS_DATA_DIR") {
        return Ok(AppPaths::under(std::path::Path::new(&root)));
    }
    let data = app.path().app_local_data_dir()?;
    let docs = app.path().document_dir().unwrap_or_else(|_| data.clone());
    Ok(AppPaths {
        data_dir: data.join("data"),
        cache_dir: app.path().app_cache_dir().unwrap_or_else(|_| data.join("cache")),
        logs_dir: data.join("logs"),
        projects_root: docs.join("AI Content Studio"),
    })
}

fn main() {
    let state = Arc::new(AppState {
        started: Instant::now(),
        timings: Mutex::default(),
        status: Mutex::new(WorkerStatus::Stopped),
        worker: Mutex::new(None),
        core: Mutex::new(None),
        reported: AtomicBool::new(false),
    });

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            ui_ready,
            spike_mode,
            spike_frame,
            spike_report,
            commands::app_info,
            commands::set_language,
            commands::project_create,
            commands::project_open,
            commands::project_close,
            commands::projects_open,
            commands::projects_recent,
            commands::asset_import,
            commands::assets_list,
            commands::asset_thumbnail,
            commands::project_pack,
            commands::project_unpack,
            commands::worker_status,
            commands::e2e_config,
            commands::e2e_done,
        ])
        .setup(|app| {
            let paths = app_paths(app)?;
            let core = Arc::new(AppCore::start(paths.clone())?);
            commands::allow_dir(app.handle(), &paths.cache_dir);
            for p in core.projects_open() {
                commands::allow_dir(app.handle(), &p.dir);
            }
            let conn = storage::open_app_db(&paths.app_db())?;
            let queue = Arc::new(Queue::new(conn, Arc::new(SystemClock)));
            let spec = WorkerSpec {
                program: python_path(),
                args: vec!["-m".into(), "ai_worker".into()],
                pools: vec!["llm".into(), "tts".into()],
                lease_secs: 30,
                reap_interval: Duration::from_secs(1),
                healthy_after: Duration::from_secs(60),
            };
            let worker = Arc::new(LazyWorker::new(spec, queue));
            core.set_worker(worker.clone());
            app.manage::<commands::Core>(core.clone());
            let state: Arc<AppState> = app.state::<Arc<AppState>>().inner().clone();
            *state.worker.lock().unwrap() = Some(worker.clone());
            *state.core.lock().unwrap() = Some(core);

            // Startup measurement starts the worker right away; normal runs wait for the first AI job.
            if std::env::var("ACS_EXIT_AFTER_READY").is_ok() {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    worker.ensure_started().await;
                    let Some(mut rx) = worker.status() else { return };
                    loop {
                        let s = rx.borrow_and_update().clone();
                        *state.status.lock().unwrap() = s.clone();
                        if s == WorkerStatus::Ready {
                            let mut t = state.timings.lock().unwrap();
                            t.worker_ready_ms.get_or_insert(state.started.elapsed().as_millis());
                        }
                        let _ = handle.emit("worker-status", status_name(&s));
                        maybe_report_and_exit(&handle, &state);
                        if rx.changed().await.is_err() {
                            break;
                        }
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("build tauri app");

    app.run(move |_, event| {
        if let RunEvent::Exit = event {
            if let Some(core) = state.core.lock().unwrap().take() {
                core.shutdown();
            }
            if let Some(w) = state.worker.lock().unwrap().take() {
                tauri::async_runtime::block_on(w.shutdown());
            }
        }
    });
}
