//! Tauri commands: thin wrappers over `AppCore`. Slow work runs off the UI thread. Every folder the UI
//! may show media from is added to the asset protocol scope at runtime (open projects, linked files,
//! the thumbnail cache) — nothing else is reachable.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use core_app::app::{AppCore, AppInfo, AssetView, ErrorPayload, ImportResult, PackResult, UnpackResult};
use core_app::workspace::{ProjectSummary, RecentProject};
use tauri::{AppHandle, Manager, State};

pub type Core = Arc<AppCore>;
type R<T> = Result<T, ErrorPayload>;

fn internal(e: impl std::fmt::Display) -> ErrorPayload {
    ErrorPayload { code: "internal".into(), message: e.to_string() }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> R<T> + Send + 'static) -> R<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(internal)?
}

pub fn allow_dir(app: &AppHandle, dir: &Path) {
    if let Err(e) = app.asset_protocol_scope().allow_directory(dir, true) {
        tracing::warn!(dir = %dir.display(), error = %e, "asset scope");
    }
}

fn allow_assets(app: &AppHandle, list: &[AssetView]) {
    for a in list {
        if a.asset.storage == "external" {
            let _ = app.asset_protocol_scope().allow_file(&a.asset.path);
        }
    }
}

#[tauri::command]
pub fn app_info(core: State<'_, Core>) -> AppInfo {
    core.app_info()
}

#[tauri::command]
pub fn set_language(core: State<'_, Core>, lang: String) -> R<()> {
    core.set_language(&lang)
}

#[tauri::command]
pub fn project_create(app: AppHandle, core: State<'_, Core>, name: String, parent: Option<PathBuf>) -> R<ProjectSummary> {
    let s = core.project_create(&name, parent.as_deref())?;
    allow_dir(&app, &s.dir);
    Ok(s)
}

#[tauri::command]
pub fn project_open(app: AppHandle, core: State<'_, Core>, dir: PathBuf) -> R<ProjectSummary> {
    let s = core.project_open(&dir)?;
    allow_dir(&app, &s.dir);
    Ok(s)
}

#[tauri::command]
pub fn project_close(core: State<'_, Core>, id: String) -> R<()> {
    core.project_close(&id)
}

#[tauri::command]
pub fn projects_open(core: State<'_, Core>) -> Vec<ProjectSummary> {
    core.projects_open()
}

#[tauri::command]
pub fn projects_recent(core: State<'_, Core>) -> Vec<RecentProject> {
    core.projects_recent()
}

#[tauri::command]
pub async fn asset_import(
    app: AppHandle,
    core: State<'_, Core>,
    project_id: String,
    paths: Vec<PathBuf>,
    mode: String,
) -> R<Vec<ImportResult>> {
    let core = core.inner().clone();
    let res = blocking(move || core.asset_import(&project_id, &paths, &mode)).await?;
    let views: Vec<AssetView> = res.iter().filter_map(|r| r.asset.clone()).collect();
    allow_assets(&app, &views);
    Ok(res)
}

#[tauri::command]
pub fn assets_list(app: AppHandle, core: State<'_, Core>, project_id: String) -> R<Vec<AssetView>> {
    let list = core.assets_list(&project_id)?;
    allow_assets(&app, &list);
    Ok(list)
}

#[tauri::command]
pub async fn asset_thumbnail(core: State<'_, Core>, project_id: String, asset_id: String) -> R<PathBuf> {
    let core = core.inner().clone();
    blocking(move || core.asset_thumbnail(&project_id, &asset_id)).await
}

#[tauri::command]
pub async fn project_pack(core: State<'_, Core>, project_id: String, out_dir: PathBuf) -> R<PackResult> {
    let core = core.inner().clone();
    blocking(move || core.project_pack(&project_id, &out_dir)).await
}

#[tauri::command]
pub async fn project_unpack(app: AppHandle, core: State<'_, Core>, file: PathBuf, keep_copy: bool) -> R<UnpackResult> {
    let core = core.inner().clone();
    let r = blocking(move || core.project_unpack(&file, keep_copy)).await?;
    if let Some(p) = &r.project {
        allow_dir(&app, &p.dir);
    }
    Ok(r)
}

#[tauri::command]
pub fn worker_status(core: State<'_, Core>) -> String {
    core.worker_status()
}

/// Scripted UI check (`ACS_E2E_SCRIPT=1`): the clip to import and where to report.
#[tauri::command]
pub fn e2e_config() -> Option<serde_json::Value> {
    if std::env::var("ACS_E2E_SCRIPT").ok().as_deref() != Some("1") {
        return None;
    }
    Some(serde_json::json!({
        "clip": std::env::var("ACS_E2E_CLIP").ok(),
        "project_name": std::env::var("ACS_E2E_PROJECT").unwrap_or_else(|_| "ทดสอบ E2E".into()),
    }))
}

/// The scripted flow finished: write its report line where the test harness waits for it.
#[tauri::command]
pub fn e2e_done(report: serde_json::Value) {
    let line = report.to_string();
    match std::env::var("ACS_E2E_REPORT") {
        Ok(p) => {
            if let Err(e) = std::fs::write(&p, format!("{line}\n")) {
                eprintln!("e2e report: {e}");
            }
        }
        Err(_) => println!("{line}"),
    }
}
