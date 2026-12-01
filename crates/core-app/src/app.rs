//! AppCore: the one object the desktop shell talks to. Every method maps to a Tauri command, takes and
//! returns plain serializable data, and reports errors as `{code, message}` with the message in the UI
//! language (Thai by default).
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use assets::{AssetError, AssetRecord, MediaKind};
use project::{PackError, PackOptions, ProjectError, UnpackOutcome};
use serde::Serialize;
use storage::rusqlite::{params, OptionalExtension};

use crate::logging::{init_logging, LogGuard};
use crate::paths::AppPaths;
use crate::worker::LazyWorker;
use crate::workspace::{Lang, ProjectHandle, ProjectSummary, RecentProject, Workspace, WorkspaceError};
use project::ProjectPackage;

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
            CoreError::Pack(PackError::MissingFile { .. }) => "missing_file",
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
            (CoreError::Pack(PackError::MissingFile { path }), Th) => format!(
                "ไม่พบไฟล์ \"{}\" ที่ลิงก์ไว้กับโปรเจกต์ (เดิมอยู่ที่ {}) — ย้ายไฟล์กลับไปไว้ที่เดิมแล้วแพ็กอีกครั้ง",
                file_label(path),
                path.display()
            ),
            (CoreError::Pack(PackError::MissingFile { path }), En) => format!(
                "The linked file \"{}\" was not found (it was at {}). Put it back there and pack again.",
                file_label(path),
                path.display()
            ),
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
        let h = self.with(|i| {
            let h = i.ws.detach_project(id)?;
            i.ws.save_session()?;
            Ok(h)
        })?;
        // Closing waits for work in progress on this project only, without holding the workspace.
        let pkg = h.lock().unwrap().take();
        if let Some(pkg) = pkg {
            pkg.close().map_err(|e| self.err(WorkspaceError::from(e)))?;
        }
        Ok(())
    }

    pub fn projects_open(&self) -> Vec<ProjectSummary> {
        self.inner.lock().unwrap().ws.open_projects()
    }

    pub fn projects_recent(&self) -> Vec<RecentProject> {
        self.inner.lock().unwrap().ws.recent(20)
    }

    fn thumbs_dir(&self, project_id: &str) -> PathBuf {
        self.inner.lock().unwrap().ws.paths().project_cache(project_id).join("thumbs")
    }

    fn view(thumbs: &Path, asset: AssetRecord) -> AssetView {
        let t = thumbs.join(format!("{}.jpg", asset.id));
        AssetView { thumbnail: t.is_file().then_some(t), asset }
    }

    fn handle(&self, project_id: &str) -> Result<ProjectHandle, CoreError> {
        Ok(self.inner.lock().unwrap().ws.handle(project_id)?)
    }

    /// Run `f` on an open project while holding only that project's lock.
    fn on_project<T>(h: &ProjectHandle, id: &str, f: impl FnOnce(&mut ProjectPackage) -> Result<T, CoreError>) -> Result<T, CoreError> {
        let mut g = h.lock().unwrap();
        let pkg = g.as_mut().ok_or_else(|| WorkspaceError::NotOpen(id.into()))?;
        f(pkg)
    }

    /// Import files one by one. Probing and thumbnails run without any lock; only the copy + row
    /// insert holds this project's lock, so the rest of the app keeps working.
    pub fn asset_import(&self, project_id: &str, files: &[PathBuf], mode: &str) -> R<Vec<ImportResult>> {
        let copy = match mode {
            "copy" => true,
            "link" => false,
            other => return Err(self.err(CoreError::InvalidInput(format!("import mode {other}")))),
        };
        let lang = self.inner.lock().unwrap().lang;
        let h = self.handle(project_id).map_err(|e| self.err(e))?;
        let ffprobe = render::locate_ffprobe().ok_or(CoreError::FfmpegMissing).map_err(|e| self.err(e))?;
        let ffmpeg = render::locate_ffmpeg().ok_or(CoreError::FfmpegMissing).map_err(|e| self.err(e))?;
        let thumbs = self.thumbs_dir(project_id);
        let mut out = Vec::new();
        for path in files {
            let res = (|| -> Result<AssetRecord, CoreError> {
                let media = assets::probe(&ffprobe, path)?;
                let json = serde_json::to_string(&media).expect("MediaInfo serializes");
                let s = Self::on_project(&h, project_id, |pkg| Ok(pkg.import_asset(path, copy, &json, "user").map_err(AssetError::from)?))?;
                Ok(AssetRecord { id: s.id, file_name: s.file_name, storage: s.storage, path: s.path, media, size: s.size })
            })();
            out.push(match res {
                Ok(rec) => {
                    if rec.media.kind != MediaKind::Audio {
                        if let Err(e) = assets::thumbnail(&ffmpeg, &rec, &thumbs) {
                            tracing::warn!(asset = %rec.id, error = %e, "thumbnail failed");
                        }
                    }
                    ImportResult { path: path.clone(), asset: Some(Self::view(&thumbs, rec)), error: None }
                }
                Err(e) => {
                    tracing::info!(file = %path.display(), code = e.code(), error = %e, "import rejected");
                    let mut message = e.message(lang);
                    if !matches!(e, CoreError::Asset(AssetError::NotMedia { .. })) {
                        message = format!("\"{}\": {message}", file_label(path));
                    }
                    ImportResult { path: path.clone(), asset: None, error: Some(ErrorPayload { code: e.code().into(), message }) }
                }
            });
        }
        Ok(out)
    }

    pub fn assets_list(&self, project_id: &str) -> R<Vec<AssetView>> {
        (|| {
            let h = self.handle(project_id)?;
            let thumbs = self.thumbs_dir(project_id);
            let list = Self::on_project(&h, project_id, |pkg| Ok(assets::list_assets(pkg)?))?;
            Ok(list.into_iter().map(|a| Self::view(&thumbs, a)).collect())
        })()
        .map_err(|e: CoreError| self.err(e))
    }

    /// The asset's cached thumbnail, made now if missing (e.g. the project came from the other PC).
    pub fn asset_thumbnail(&self, project_id: &str, asset_id: &str) -> R<PathBuf> {
        (|| {
            let h = self.handle(project_id)?;
            let list = Self::on_project(&h, project_id, |pkg| Ok(assets::list_assets(pkg)?))?;
            let rec = list
                .into_iter()
                .find(|a| a.id == asset_id)
                .ok_or_else(|| CoreError::Asset(AssetError::Project(ProjectError::AssetNotFound(asset_id.into()))))?;
            let out = self.thumbs_dir(project_id);
            let cached = out.join(format!("{asset_id}.jpg"));
            if cached.is_file() {
                return Ok(cached);
            }
            let ffmpeg = render::locate_ffmpeg().ok_or(CoreError::FfmpegMissing)?;
            Ok(assets::thumbnail(&ffmpeg, &rec, &out)?)
        })()
        .map_err(|e: CoreError| self.err(e))
    }

    /// Pack an open project into `out_dir`. Packing needs the project closed: it is closed and reopened
    /// inside its own lock, so its tab stays where it is and other projects keep working.
    pub fn project_pack(&self, project_id: &str, out_dir: &Path) -> R<PackResult> {
        (|| {
            let h = self.handle(project_id)?;
            let mut g = h.lock().unwrap();
            let pkg = g.take().ok_or_else(|| WorkspaceError::NotOpen(project_id.into()))?;
            let dir = pkg.dir().to_path_buf();
            let closed = pkg.close();
            let opts = PackOptions {
                collect_external: true,
                include_snapshots: false,
                exclude_global_assets: true,
                machine_label: machine_label(),
            };
            let packed = closed.map_err(PackError::from).and_then(|_| project::pack(&dir, out_dir, &opts));
            *g = Some(ProjectPackage::open(&dir).map_err(WorkspaceError::from)?);
            let m = packed?;
            Ok(PackResult { file: out_dir.join(&m.file_name), revision: m.revision })
        })()
        .map_err(|e: CoreError| self.err(e))
    }

    /// Import a pack. `keep_copy` imports it as a separate project (the answer to "diverged").
    /// The local copy is found wherever it lives (open tab, or Recent); imported projects are opened.
    pub fn project_unpack(&self, file: &Path, keep_copy: bool) -> R<UnpackResult> {
        (|| {
            let root = self.inner.lock().unwrap().ws.paths().projects_root.clone();
            let mut r = UnpackResult {
                outcome: String::new(),
                path: None,
                backup: None,
                local_revision: None,
                pack_revision: None,
                project: None,
            };
            let outcome = if keep_copy {
                project::unpack_as_copy(file, &root)?
            } else {
                let info = project::pack_info(file)?;
                let (open_local, known_dir) = {
                    let i = self.inner.lock().unwrap();
                    match i.ws.summary(&info.project_id) {
                        Some(s) => (Some((i.ws.handle(&s.id)?, s.dir.clone())), Some(s.dir)),
                        None => (None, i.ws.recent_dir(&info.project_id)),
                    }
                };
                match open_local {
                    // Comparing with (or replacing) the open local copy needs it closed; reopen it after.
                    Some((h, dir)) => {
                        let mut g = h.lock().unwrap();
                        if let Some(pkg) = g.take() {
                            pkg.close().map_err(WorkspaceError::from)?;
                        }
                        let res = project::unpack_into(file, &root, Some(&dir));
                        *g = Some(ProjectPackage::open(&dir).map_err(WorkspaceError::from)?);
                        res?
                    }
                    None => project::unpack_into(file, &root, known_dir.as_deref())?,
                }
            };
            let mut i = self.inner.lock().unwrap();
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
        })()
        .map_err(|e: CoreError| self.err(e))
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
