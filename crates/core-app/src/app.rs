//! AppCore: the one object the desktop shell talks to. Every method maps to a Tauri command, takes and
//! returns plain serializable data, and reports errors as `{code, message}` with the message in the UI
//! language (Thai by default).
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use assets::{AssetError, AssetRecord, ImportMode, MediaKind};
use project::{PackError, PackOptions, ProjectError, UnpackOutcome};
use serde::Serialize;
use storage::rusqlite::{params, OptionalExtension};

use crate::logging::{init_logging, LogGuard};
use crate::paths::AppPaths;
use crate::worker::LazyWorker;
use crate::workspace::{Lang, ProjectSummary, RecentProject, Workspace, WorkspaceError};

const LANG_KEY: &str = "ui.language";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: String,
    pub language: String,
    pub projects_root: PathBuf,
    pub ffmpeg: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssetView {
    #[serde(flatten)]
    pub asset: AssetRecord,
    pub thumbnail: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub path: PathBuf,
    pub asset: Option<AssetView>,
    pub error: Option<ErrorPayload>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackResult {
    pub file: PathBuf,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnpackResult {
    /// `imported` | `replaced` | `diverged` | `up_to_date`
    pub outcome: String,
    pub path: Option<PathBuf>,
    pub backup: Option<PathBuf>,
    pub local_revision: Option<u64>,
    pub pack_revision: Option<u64>,
    /// The project that is now open, when one was imported or replaced.
    pub project: Option<ProjectSummary>,
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error(transparent)]
    Workspace(#[from] WorkspaceError),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error("FFmpeg was not found")]
    FfmpegMissing,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Storage(#[from] storage::StorageError),
    #[error(transparent)]
    Db(#[from] storage::rusqlite::Error),
}

fn file_label(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string())
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Workspace(e) => e.code(),
            CoreError::Asset(AssetError::NotMedia { .. }) => "not_media",
            CoreError::Asset(AssetError::Io(_)) | CoreError::Io(_) => "io_error",
            CoreError::Asset(AssetError::Project(_)) => "project_error",
            CoreError::Pack(PackError::Project(ProjectError::Locked)) => "close_first",
            CoreError::Pack(PackError::HashMismatch { .. } | PackError::Truncated | PackError::Incomplete | PackError::UnsafePath(_)) => {
                "pack_damaged"
            }
            CoreError::Pack(PackError::NotAProject) => "pack_invalid",
            CoreError::Pack(PackError::UnsupportedSchema { .. }) => "pack_too_new",
            CoreError::Pack(PackError::Io(_)) => "io_error",
            CoreError::Pack(PackError::Project(_)) => "project_error",
            CoreError::FfmpegMissing => "ffmpeg_missing",
            CoreError::InvalidInput(_) => "invalid_input",
            CoreError::Storage(_) | CoreError::Db(_) => "storage_error",
        }
    }

    pub fn message(&self, lang: Lang) -> String {
        use Lang::*;
        match (self, lang) {
            (CoreError::Workspace(e), l) => e.message(l),
            (CoreError::Asset(AssetError::NotMedia { file, .. }), Th) => {
                format!("\"{}\" ไม่ใช่ไฟล์วิดีโอ เสียง หรือรูปภาพที่เปิดได้", file_label(file))
            }
            (CoreError::Asset(AssetError::NotMedia { file, .. }), En) => {
                format!("\"{}\" is not a video, audio or picture file that can be opened.", file_label(file))
            }
            (CoreError::FfmpegMissing, Th) => "ไม่พบ FFmpeg — ติดตั้ง FFmpeg แล้วเปิดแอปใหม่".into(),
            (CoreError::FfmpegMissing, En) => "FFmpeg was not found. Install FFmpeg and restart the app.".into(),
            (e, Th) if e.code() == "close_first" => "โปรเจกต์นี้เปิดอยู่ ปิดแท็บของโปรเจกต์ก่อนแล้วนำเข้าอีกครั้ง".into(),
            (e, En) if e.code() == "close_first" => "This project is open. Close its tab and import again.".into(),
            (e, Th) if e.code() == "pack_damaged" => "ไฟล์แพ็กเสียหายหรือดาวน์โหลดไม่ครบ ดาวน์โหลดใหม่แล้วลองอีกครั้ง".into(),
            (e, En) if e.code() == "pack_damaged" => "The pack file is damaged or incomplete. Download it again and retry.".into(),
            (CoreError::Pack(PackError::NotAProject), Th) => "ไฟล์นี้ไม่ใช่แพ็กโปรเจกต์ของ AI Content Studio".into(),
            (CoreError::Pack(PackError::NotAProject), En) => "This file is not an AI Content Studio project pack.".into(),
            (CoreError::Pack(PackError::UnsupportedSchema { .. }), Th) => "แพ็กนี้มาจากแอปเวอร์ชันใหม่กว่า อัปเดตแอปก่อน".into(),
            (CoreError::Pack(PackError::UnsupportedSchema { .. }), En) => "This pack comes from a newer app version. Update the app first.".into(),
            (CoreError::InvalidInput(what), Th) => format!("ข้อมูลไม่ถูกต้อง: {what}"),
            (CoreError::InvalidInput(what), En) => format!("Invalid input: {what}"),
            (e, Th) if e.code() == "io_error" => format!("อ่านหรือเขียนไฟล์ไม่สำเร็จ: {e}"),
            (e, En) if e.code() == "io_error" => format!("Could not read or write a file: {e}"),
            (e, Th) => format!("เกิดข้อผิดพลาด: {e}"),
            (e, En) => format!("Something went wrong: {e}"),
        }
    }
}

struct Inner {
    ws: Workspace,
    lang: Lang,
}

pub struct AppCore {
    inner: Mutex<Inner>,
    worker: Mutex<Option<Arc<LazyWorker>>>,
    _log: Option<LogGuard>,
}

type R<T> = Result<T, ErrorPayload>;

fn lang_str(l: Lang) -> &'static str {
    match l {
        Lang::Th => "th",
        Lang::En => "en",
    }
}

fn machine_label() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "PC".into())
}

impl AppCore {
    /// Create folders, start logging, open app.db and reopen the projects open last time.
    pub fn start(paths: AppPaths) -> Result<AppCore, CoreError> {
        paths.ensure()?;
        let log = init_logging(&paths.logs_dir).ok();
        let db = storage::open_app_db(&paths.app_db())?;
        let lang = db
            .query_row("SELECT value FROM settings WHERE key=?1", [LANG_KEY], |r| r.get::<_, String>(0))
            .optional()?
            .map(|v| if v == "en" { Lang::En } else { Lang::Th })
            .unwrap_or(Lang::Th);
        let mut ws = Workspace::new(db, paths);
        for (dir, r) in ws.restore_session() {
            if let Err(e) = r {
                tracing::warn!(dir = %dir.display(), error = %e, "could not reopen project from last session");
            }
        }
        tracing::info!(version = env!("CARGO_PKG_VERSION"), "app core started");
        Ok(AppCore { inner: Mutex::new(Inner { ws, lang }), worker: Mutex::new(None), _log: log })
    }

    pub fn set_worker(&self, w: Arc<LazyWorker>) {
        *self.worker.lock().unwrap() = Some(w);
    }

    fn err(&self, e: impl Into<CoreError>) -> ErrorPayload {
        let e = e.into();
        let lang = self.inner.lock().map(|i| i.lang).unwrap_or(Lang::Th);
        tracing::warn!(code = e.code(), error = %e, "command failed");
        ErrorPayload { code: e.code().into(), message: e.message(lang) }
    }

    fn with<T>(&self, f: impl FnOnce(&mut Inner) -> Result<T, CoreError>) -> R<T> {
        let res = {
            let mut g = self.inner.lock().unwrap();
            f(&mut g)
        };
        res.map_err(|e| self.err(e))
    }

    pub fn app_info(&self) -> AppInfo {
        let g = self.inner.lock().unwrap();
        AppInfo {
            version: env!("CARGO_PKG_VERSION").into(),
            language: lang_str(g.lang).into(),
            projects_root: g.ws.paths().projects_root.clone(),
            ffmpeg: render::locate_ffmpeg().is_some() && render::locate_ffprobe().is_some(),
        }
    }

    pub fn set_language(&self, lang: &str) -> R<()> {
        self.with(|i| {
            let l = match lang {
                "th" => Lang::Th,
                "en" => Lang::En,
                other => return Err(CoreError::InvalidInput(format!("language {other}"))),
            };
            i.ws.db().execute(
                "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![LANG_KEY, lang],
            )?;
            i.lang = l;
            Ok(())
        })
    }

    pub fn project_create(&self, name: &str, parent: Option<&Path>) -> R<ProjectSummary> {
        self.with(|i| {
            let name = name.trim();
            if name.is_empty() {
                return Err(CoreError::InvalidInput("project name".into()));
            }
            let s = i.ws.create_project(name, parent)?;
            i.ws.save_session()?;
            Ok(s)
        })
    }

    pub fn project_open(&self, dir: &Path) -> R<ProjectSummary> {
        self.with(|i| {
            let s = i.ws.open_project(dir)?;
            i.ws.save_session()?;
            Ok(s)
        })
    }

    pub fn project_close(&self, id: &str) -> R<()> {
        self.with(|i| {
            i.ws.close_project(id)?;
            i.ws.save_session()?;
            Ok(())
        })
    }

    pub fn projects_open(&self) -> Vec<ProjectSummary> {
        self.inner.lock().unwrap().ws.open_projects()
    }

    pub fn projects_recent(&self) -> Vec<RecentProject> {
        self.inner.lock().unwrap().ws.recent(20)
    }

    fn thumbs_dir(ws: &Workspace, project_id: &str) -> PathBuf {
        ws.paths().project_cache(project_id).join("thumbs")
    }

    fn view(ws: &Workspace, project_id: &str, asset: AssetRecord) -> AssetView {
        let t = Self::thumbs_dir(ws, project_id).join(format!("{}.jpg", asset.id));
        AssetView { thumbnail: t.is_file().then_some(t), asset }
    }

    pub fn asset_import(&self, project_id: &str, files: &[PathBuf], mode: &str) -> R<Vec<ImportResult>> {
        let mode = match mode {
            "copy" => ImportMode::Copy,
            "link" => ImportMode::Link,
            other => return Err(self.err(CoreError::InvalidInput(format!("import mode {other}")))),
        };
        let lang = self.inner.lock().unwrap().lang;
        self.with(|i| {
            let ffprobe = render::locate_ffprobe().ok_or(CoreError::FfmpegMissing)?;
            let ffmpeg = render::locate_ffmpeg().ok_or(CoreError::FfmpegMissing)?;
            let results = i.ws.with_project(project_id, |pkg| assets::import_files(pkg, &ffprobe, files, mode))?;
            let thumbs = Self::thumbs_dir(&i.ws, project_id);
            Ok(results
                .into_iter()
                .map(|(path, r)| match r {
                    Ok(rec) => {
                        if rec.media.kind != MediaKind::Audio {
                            if let Err(e) = assets::thumbnail(&ffmpeg, &rec, &thumbs) {
                                tracing::warn!(asset = %rec.id, error = %e, "thumbnail failed");
                            }
                        }
                        ImportResult { path, asset: Some(Self::view(&i.ws, project_id, rec)), error: None }
                    }
                    Err(e) => {
                        let e = CoreError::from(e);
                        tracing::info!(file = %path.display(), code = e.code(), "import rejected");
                        ImportResult { path, asset: None, error: Some(ErrorPayload { code: e.code().into(), message: e.message(lang) }) }
                    }
                })
                .collect())
        })
    }

    pub fn assets_list(&self, project_id: &str) -> R<Vec<AssetView>> {
        self.with(|i| {
            let list = i.ws.with_project(project_id, |pkg| assets::list_assets(pkg))??;
            Ok(list.into_iter().map(|a| Self::view(&i.ws, project_id, a)).collect())
        })
    }

    /// The asset's cached thumbnail, made now if missing.
    pub fn asset_thumbnail(&self, project_id: &str, asset_id: &str) -> R<PathBuf> {
        self.with(|i| {
            let list = i.ws.with_project(project_id, |pkg| assets::list_assets(pkg))??;
            let rec = list
                .into_iter()
                .find(|a| a.id == asset_id)
                .ok_or_else(|| CoreError::Asset(AssetError::Project(ProjectError::AssetNotFound(asset_id.into()))))?;
            let out = Self::thumbs_dir(&i.ws, project_id);
            let cached = out.join(format!("{asset_id}.jpg"));
            if cached.is_file() {
                return Ok(cached);
            }
            let ffmpeg = render::locate_ffmpeg().ok_or(CoreError::FfmpegMissing)?;
            Ok(assets::thumbnail(&ffmpeg, &rec, &out)?)
        })
    }

    /// Pack an open project into `out_dir`. The project is briefly closed (packing needs it closed)
    /// and reopened in the same tab position.
    pub fn project_pack(&self, project_id: &str, out_dir: &Path) -> R<PackResult> {
        self.with(|i| {
            let dir = i
                .ws
                .open_projects()
                .into_iter()
                .find(|p| p.id == project_id)
                .ok_or_else(|| WorkspaceError::NotOpen(project_id.into()))?
                .dir;
            std::fs::create_dir_all(out_dir)?;
            i.ws.close_project(project_id)?;
            let opts = PackOptions {
                collect_external: true,
                include_snapshots: false,
                exclude_global_assets: true,
                machine_label: machine_label(),
            };
            let packed = project::pack(&dir, out_dir, &opts);
            let reopened = i.ws.open_project(&dir);
            let m = packed?;
            reopened?;
            Ok(PackResult { file: out_dir.join(&m.file_name), revision: m.revision })
        })
    }

    /// Import a pack. `keep_copy` imports it as a separate project (the answer to "diverged").
    /// Imported or replaced projects are opened.
    pub fn project_unpack(&self, file: &Path, keep_copy: bool) -> R<UnpackResult> {
        self.with(|i| {
            let root = i.ws.paths().projects_root.clone();
            let outcome = if keep_copy {
                project::unpack_as_copy(file, &root)?
            } else {
                // Comparing with (or replacing) the local copy needs it closed; reopen it afterwards.
                let info = project::pack_info(file)?;
                let local = i.ws.open_projects().into_iter().find(|p| p.id == info.project_id);
                if let Some(p) = &local {
                    i.ws.close_project(&p.id)?;
                }
                let res = project::unpack(file, &root);
                if let Some(p) = &local {
                    if let Err(e) = i.ws.open_project(&p.dir) {
                        tracing::warn!(dir = %p.dir.display(), error = %e, "reopening after unpack failed");
                    }
                }
                res?
            };
            let mut r = UnpackResult {
                outcome: String::new(),
                path: None,
                backup: None,
                local_revision: None,
                pack_revision: None,
                project: None,
            };
            match outcome {
                UnpackOutcome::Imported { path } => {
                    r.outcome = "imported".into();
                    r.project = Some(i.ws.open_project(&path)?);
                    r.path = Some(path);
                }
                UnpackOutcome::Replaced { path, backup } => {
                    r.outcome = "replaced".into();
                    r.project = Some(i.ws.open_project(&path)?);
                    r.path = Some(path);
                    r.backup = Some(backup);
                }
                UnpackOutcome::Diverged { local_revision, pack_revision } => {
                    r.outcome = "diverged".into();
                    r.local_revision = Some(local_revision);
                    r.pack_revision = Some(pack_revision);
                }
                UnpackOutcome::UpToDate { path } => {
                    r.outcome = "up_to_date".into();
                    r.path = Some(path);
                }
            }
            i.ws.save_session()?;
            Ok(r)
        })
    }

    /// `not_started` until the first AI job, then `starting` | `ready` | `crashed` | `stopped`.
    pub fn worker_status(&self) -> String {
        use crate::supervisor::WorkerStatus::*;
        let w = self.worker.lock().unwrap().clone();
        match w.and_then(|w| w.status()) {
            None => "not_started".into(),
            Some(rx) => match &*rx.borrow() {
                Starting => "starting".into(),
                Ready => "ready".into(),
                Crashed { .. } => "crashed".into(),
                Stopped => "stopped".into(),
            },
        }
    }

    /// Remember which projects are open, then close them all (releasing their locks).
    pub fn shutdown(&self) {
        let mut g = self.inner.lock().unwrap();
        if let Err(e) = g.ws.save_session() {
            tracing::warn!(error = %e, "saving session failed");
        }
        g.ws.close_all();
    }
}
