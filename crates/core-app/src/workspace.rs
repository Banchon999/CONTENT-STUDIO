//! Open projects (tabs), recent projects and session restore. One `ProjectPackage` (and its OS lock)
//! per open project; app.db records where projects were and which were open.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use project::{read_manifest, ProjectError, ProjectPackage};
use serde::Serialize;
use storage::rusqlite::{params, Connection, OptionalExtension};

use crate::paths::AppPaths;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Th,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentProject {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
    pub opened_at: String,
    pub missing: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum WorkspaceError {
    #[error("another copy of project {0} is already open")]
    AlreadyOpen(String),
    #[error("project at {0} is open elsewhere")]
    LockedElsewhere(PathBuf),
    #[error("{0} is not a project")]
    NotAProject(PathBuf),
    #[error("project {0} is not open")]
    NotOpen(String),
    #[error(transparent)]
    Project(ProjectError),
    #[error(transparent)]
    Db(#[from] storage::rusqlite::Error),
}

impl WorkspaceError {
    pub fn code(&self) -> &'static str {
        match self {
            WorkspaceError::AlreadyOpen(_) => "already_open",
            WorkspaceError::LockedElsewhere(_) => "locked_elsewhere",
            WorkspaceError::NotAProject(_) => "not_a_project",
            WorkspaceError::NotOpen(_) => "not_open",
            WorkspaceError::Project(_) => "project_error",
            WorkspaceError::Db(_) => "storage_error",
        }
    }

    /// Message for the user in their language.
    pub fn message(&self, lang: Lang) -> String {
        match (self, lang) {
            (WorkspaceError::AlreadyOpen(n), Lang::Th) => format!("มีโปรเจกต์ \"{n}\" อีกชุดเปิดอยู่แล้ว ปิดชุดนั้นก่อน"),
            (WorkspaceError::AlreadyOpen(n), Lang::En) => format!("Another copy of \"{n}\" is already open. Close it first."),
            (WorkspaceError::LockedElsewhere(_), Lang::Th) => "โปรเจกต์นี้เปิดอยู่ในหน้าต่างหรือโปรแกรมอื่น ปิดที่นั่นก่อนแล้วลองใหม่".into(),
            (WorkspaceError::LockedElsewhere(_), Lang::En) => "This project is open in another window or program. Close it there and try again.".into(),
            (WorkspaceError::NotAProject(_), Lang::Th) => "โฟลเดอร์นี้ไม่ใช่โปรเจกต์ของ AI Content Studio หรือถูกย้ายไปแล้ว".into(),
            (WorkspaceError::NotAProject(_), Lang::En) => "This folder is not an AI Content Studio project, or it was moved.".into(),
            (WorkspaceError::NotOpen(_), Lang::Th) => "โปรเจกต์นี้ไม่ได้เปิดอยู่".into(),
            (WorkspaceError::NotOpen(_), Lang::En) => "This project is not open.".into(),
            (e, Lang::Th) => format!("เกิดข้อผิดพลาด: {e}"),
            (e, Lang::En) => format!("Something went wrong: {e}"),
        }
    }
}

impl From<ProjectError> for WorkspaceError {
    fn from(e: ProjectError) -> Self {
        WorkspaceError::Project(e)
    }
}

const SESSION_KEY: &str = "session.open_projects";

/// One open project. `None` while it is briefly closed (pack/unpack); long work on one project locks
/// only its handle, never the whole workspace.
pub type ProjectHandle = Arc<Mutex<Option<ProjectPackage>>>;

pub struct Workspace {
    db: Connection,
    paths: AppPaths,
    open: Vec<(ProjectSummary, ProjectHandle)>,
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

impl Workspace {
    pub fn new(db: Connection, paths: AppPaths) -> Workspace {
        Workspace { db, paths, open: Vec::new() }
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn db(&self) -> &Connection {
        &self.db
    }

    fn summarize(dir: &Path, pkg: &ProjectPackage) -> Result<ProjectSummary, WorkspaceError> {
        let m = pkg.manifest()?;
        Ok(ProjectSummary { id: m.id, name: m.name, dir: dir.to_path_buf(), revision: pkg.revision()? })
    }

    fn remember(&self, s: &ProjectSummary) -> Result<(), WorkspaceError> {
        self.db.execute(
            "INSERT INTO recent_projects(project_id, path, opened_at) VALUES (?1,?2,?3)
             ON CONFLICT(project_id) DO UPDATE SET path=excluded.path, opened_at=excluded.opened_at",
            params![s.id, s.dir.to_string_lossy(), now()],
        )?;
        Ok(())
    }

    pub fn create_project(&mut self, name: &str, parent: Option<&Path>) -> Result<ProjectSummary, WorkspaceError> {
        let parent = parent.unwrap_or(&self.paths.projects_root).to_path_buf();
        std::fs::create_dir_all(&parent).map_err(|e| WorkspaceError::Project(e.into()))?;
        let pkg = ProjectPackage::create(&parent, name)?;
        let dir = pkg.dir().to_path_buf();
        let s = Self::summarize(&dir, &pkg)?;
        self.remember(&s)?;
        self.open.push((s.clone(), Arc::new(Mutex::new(Some(pkg)))));
        Ok(s)
    }

    /// Open (or return the already-open) project at `dir`.
    pub fn open_project(&mut self, dir: &Path) -> Result<ProjectSummary, WorkspaceError> {
        if let Some((s, _)) = self.open.iter().find(|(s, _)| same_dir(&s.dir, dir)) {
            return Ok(s.clone());
        }
        let manifest = read_manifest(dir).map_err(|_| WorkspaceError::NotAProject(dir.to_path_buf()))?;
        if let Some((s, _)) = self.open.iter().find(|(s, _)| s.id == manifest.id) {
            return Err(WorkspaceError::AlreadyOpen(s.name.clone()));
        }
        let pkg = match ProjectPackage::open(dir) {
            Ok(p) => p,
            Err(ProjectError::Locked) => return Err(WorkspaceError::LockedElsewhere(dir.to_path_buf())),
            Err(ProjectError::NotAProject(_)) => return Err(WorkspaceError::NotAProject(dir.to_path_buf())),
            Err(e) => return Err(e.into()),
        };
        let s = Self::summarize(dir, &pkg)?;
        self.remember(&s)?;
        self.open.push((s.clone(), Arc::new(Mutex::new(Some(pkg)))));
        Ok(s)
    }

    pub fn close_project(&mut self, id: &str) -> Result<(), WorkspaceError> {
        let h = self.detach_project(id)?;
        let pkg = h.lock().unwrap().take();
        if let Some(pkg) = pkg {
            pkg.close()?;
        }
        Ok(())
    }

    /// Remove a project from the open list and hand back its handle (the caller closes it, typically
    /// without holding the workspace).
    pub fn detach_project(&mut self, id: &str) -> Result<ProjectHandle, WorkspaceError> {
        let i = self.open.iter().position(|(s, _)| s.id == id).ok_or_else(|| WorkspaceError::NotOpen(id.to_string()))?;
        Ok(self.open.remove(i).1)
    }

    pub fn handle(&self, id: &str) -> Result<ProjectHandle, WorkspaceError> {
        self.open
            .iter()
            .find(|(s, _)| s.id == id)
            .map(|(_, h)| h.clone())
            .ok_or_else(|| WorkspaceError::NotOpen(id.to_string()))
    }

    pub fn summary(&self, id: &str) -> Option<ProjectSummary> {
        self.open_projects().into_iter().find(|s| s.id == id)
    }

    /// Where this project was last opened on this machine, if that folder still holds it.
    pub fn recent_dir(&self, id: &str) -> Option<PathBuf> {
        let dir: String =
            self.db.query_row("SELECT path FROM recent_projects WHERE project_id=?1", [id], |r| r.get(0)).optional().ok().flatten()?;
        let dir = PathBuf::from(dir);
        read_manifest(&dir).is_ok_and(|m| m.id == id).then_some(dir)
    }

    /// Close every open project (each releases its lock). Errors are logged, not returned.
    pub fn close_all(&mut self) {
        for (s, h) in self.open.drain(..) {
            let Some(pkg) = h.lock().unwrap().take() else { continue };
            if let Err(e) = pkg.close() {
                tracing::warn!(project = %s.id, error = %e, "closing project failed");
            }
        }
    }

    /// Open projects in tab order, with fresh revisions (the last known one while a project is busy).
    pub fn open_projects(&self) -> Vec<ProjectSummary> {
        self.open
            .iter()
            .map(|(s, h)| {
                let rev = h.try_lock().ok().and_then(|g| g.as_ref().and_then(|p| p.revision().ok()));
                ProjectSummary { revision: rev.unwrap_or(s.revision), ..s.clone() }
            })
            .collect()
    }

    pub fn with_project<T>(&mut self, id: &str, f: impl FnOnce(&mut ProjectPackage) -> T) -> Result<T, WorkspaceError> {
        let h = self.handle(id)?;
        let mut g = h.lock().unwrap();
        let pkg = g.as_mut().ok_or_else(|| WorkspaceError::NotOpen(id.to_string()))?;
        Ok(f(pkg))
    }

    pub fn recent(&self, limit: usize) -> Vec<RecentProject> {
        let Ok(mut st) = self.db.prepare("SELECT project_id, path, opened_at FROM recent_projects ORDER BY opened_at DESC LIMIT ?1")
        else {
            return Vec::new();
        };
        let rows = st.query_map([limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)));
        let Ok(rows) = rows else { return Vec::new() };
        rows.flatten()
            .map(|(id, path, opened_at)| {
                let dir = PathBuf::from(path);
                let manifest = read_manifest(&dir).ok();
                let missing = manifest.as_ref().is_none_or(|m| m.id != id);
                let name = manifest.map(|m| m.name).unwrap_or_else(|| {
                    dir.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
                });
                RecentProject { id, name, dir, opened_at, missing }
            })
            .collect()
    }

    pub fn save_session(&self) -> Result<(), WorkspaceError> {
        let dirs: Vec<String> = self.open.iter().map(|(s, _)| s.dir.to_string_lossy().to_string()).collect();
        self.db.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![SESSION_KEY, serde_json::to_string(&dirs).unwrap_or_else(|_| "[]".into())],
        )?;
        Ok(())
    }

    /// Reopen the projects that were open last time; problems are reported per project, never fatal.
    pub fn restore_session(&mut self) -> Vec<(PathBuf, Result<ProjectSummary, WorkspaceError>)> {
        let saved: Option<String> =
            self.db.query_row("SELECT value FROM settings WHERE key=?1", [SESSION_KEY], |r| r.get(0)).optional().ok().flatten();
        let dirs: Vec<String> = saved.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        dirs.into_iter()
            .map(|d| {
                let dir = PathBuf::from(d);
                let r = self.open_project(&dir);
                (dir, r)
            })
            .collect()
    }
}
