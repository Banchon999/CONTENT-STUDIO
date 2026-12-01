use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::hash::file_sha256;

pub const PROJECT_SCHEMA_VERSION: u32 = 1;
pub const EXTENSION: &str = "acsproj";

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("project is open somewhere else")]
    Locked,
    #[error("not a project package: {0}")]
    NotAProject(PathBuf),
    #[error("asset {0} not found")]
    AssetNotFound(String),
    #[error("timeline {0} not found")]
    TimelineNotFound(String),
    #[error(transparent)]
    Edit(#[from] timeline::EditError),
    #[error("project data is damaged: {0}")]
    Corrupt(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Storage(#[from] storage::StorageError),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectManifest {
    pub id: String,
    pub name: String,
    pub schema_version: u32,
    pub app_version: String,
}

/// An open project. Holds an OS file lock on `project.lock` until closed or dropped.
pub struct ProjectPackage {
    dir: PathBuf,
    conn: Option<Connection>,
    _lock: File,
    /// Timelines loaded for editing (kept in sync with the journal).
    pub(crate) timelines: std::collections::HashMap<String, timeline::Timeline>,
}

pub(crate) fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Names Windows reserves for devices, with or without an extension (`aux.txt` is reserved too).
const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file or folder name that is valid on Windows, macOS and Linux. Keeps Thai and other letters;
/// replaces `<>:"/\|?*` and control characters, drops trailing dots and spaces, and appends `_` to
/// Windows device names.
pub fn safe_name(name: &str) -> String {
    let mapped: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let mut out = mapped.trim_end_matches(['.', ' ']).to_string();
    if out.trim().is_empty() {
        return "project".into();
    }
    let stem = out.split('.').next().unwrap_or_default().trim_end();
    if WINDOWS_RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        out.push('_');
    }
    out
}

pub(crate) fn lock(dir: &Path) -> Result<File, ProjectError> {
    let f = File::options().create(true).truncate(false).write(true).open(dir.join("project.lock"))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(TryLockError::WouldBlock) => Err(ProjectError::Locked),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

pub fn read_manifest(dir: &Path) -> Result<ProjectManifest, ProjectError> {
    let p = dir.join("project.json");
    if !p.exists() {
        return Err(ProjectError::NotAProject(dir.to_path_buf()));
    }
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}

impl ProjectPackage {
    pub fn create(parent: &Path, name: &str) -> Result<Self, ProjectError> {
        // Never reuse an existing folder (another project, or one that maps to the same safe name / differs
        // only by case on Windows): take the first free "<name> (N).acsproj". create_dir fails if it exists.
        fs::create_dir_all(parent)?;
        let base = safe_name(name);
        let mut dir = parent.join(format!("{base}.{EXTENSION}"));
        for n in 2.. {
            match fs::create_dir(&dir) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    dir = parent.join(format!("{base} ({n}).{EXTENSION}"));
                }
                Err(e) => return Err(e.into()),
            }
        }
        for sub in ["assets", "knowledge", "snapshots"] {
            fs::create_dir_all(dir.join(sub))?;
        }
        let manifest = ProjectManifest {
            id: ulid::Ulid::new().to_string(),
            name: name.to_string(),
            schema_version: PROJECT_SCHEMA_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
        };
        fs::write(dir.join("project.json"), serde_json::to_vec_pretty(&manifest)?)?;
        let pkg = Self::open(&dir)?;
        pkg.conn().execute(
            "INSERT INTO project_meta(id, name, schema_version, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![manifest.id, manifest.name, PROJECT_SCHEMA_VERSION, now()],
        )?;
        Ok(pkg)
    }

    pub fn open(dir: &Path) -> Result<Self, ProjectError> {
        read_manifest(dir)?;
        let lock = lock(dir)?;
        let conn = storage::open_project_db(&dir.join("project.db"))?;
        crate::asset_store::reconcile_partial_imports(&dir.join("assets"), &conn);
        Ok(Self { dir: dir.to_path_buf(), conn: Some(conn), _lock: lock, timelines: Default::default() })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn manifest(&self) -> Result<ProjectManifest, ProjectError> {
        read_manifest(&self.dir)
    }

    pub(crate) fn conn(&self) -> &Connection {
        self.conn.as_ref().expect("connection open while package is alive")
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        self.conn.as_mut().expect("connection open while package is alive")
    }

    pub fn revision(&self) -> Result<u64, ProjectError> {
        Ok(self.conn().query_row("SELECT revision FROM project_meta", [], |r| r.get(0))?)
    }

    pub fn last_sync_revision(&self) -> Result<u64, ProjectError> {
        Ok(self.conn().query_row("SELECT last_sync_revision FROM project_meta", [], |r| r.get(0))?)
    }

    /// Ordered sync ids (oldest first).
    pub fn lineage(&self) -> Result<Vec<String>, ProjectError> {
        let mut st = self.conn().prepare("SELECT sync_id FROM sync_points ORDER BY seq")?;
        let ids = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
        Ok(ids)
    }

    /// Ordered (sync id, revision at that sync), oldest first.
    pub fn sync_points(&self) -> Result<Vec<(String, u64)>, ProjectError> {
        let mut st = self.conn().prepare("SELECT sync_id, revision FROM sync_points ORDER BY seq")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn commit_revision(&mut self, summary: &str) -> Result<u64, ProjectError> {
        let tx = self.conn_mut().transaction()?;
        tx.execute("UPDATE project_meta SET revision = revision + 1", [])?;
        let rev: u64 = tx.query_row("SELECT revision FROM project_meta", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO project_revisions(revision, actor, summary, created_at) VALUES (?1, 'user', ?2, ?3)",
            params![rev, summary, now()],
        )?;
        tx.commit()?;
        Ok(rev)
    }

    /// Copy `src` into `assets/<rel_name>` (rel_name may contain sub folders, '/' separated).
    pub fn import_asset_copy(&mut self, src: &Path, rel_name: &str) -> Result<String, ProjectError> {
        let rel = format!("assets/{}", rel_name.trim_start_matches('/'));
        let dest = self.dir.join(&rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, &dest)?;
        let (sha, size) = file_sha256(&dest)?;
        let id = ulid::Ulid::new().to_string();
        let file_name = dest.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.conn().execute(
            "INSERT INTO assets(id, storage, rel_path, file_name, sha256, size, created_at) VALUES (?1,'project',?2,?3,?4,?5,?6)",
            params![id, rel, file_name, sha, size, now()],
        )?;
        Ok(id)
    }

    /// Reference a file outside the package without copying it.
    pub fn link_external_asset(&mut self, path: &Path) -> Result<String, ProjectError> {
        let (sha, size) = file_sha256(path)?;
        let id = ulid::Ulid::new().to_string();
        let file_name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.conn().execute(
            "INSERT INTO assets(id, storage, abs_path, file_name, sha256, size, created_at) VALUES (?1,'external',?2,?3,?4,?5,?6)",
            params![id, path.to_string_lossy(), file_name, sha, size, now()],
        )?;
        Ok(id)
    }

    pub fn asset_path(&self, id: &str) -> Result<PathBuf, ProjectError> {
        let row: Option<(String, Option<String>, Option<String>)> = self
            .conn()
            .query_row("SELECT storage, rel_path, abs_path FROM assets WHERE id=?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        match row {
            Some((s, Some(rel), _)) if s == "project" => Ok(self.dir.join(rel)),
            Some((_, _, Some(abs))) => Ok(PathBuf::from(abs)),
            _ => Err(ProjectError::AssetNotFound(id.to_string())),
        }
    }

    /// Fold the WAL into project.db so the folder holds a single consistent db file. Keeps the lock.
    pub(crate) fn checkpoint(&mut self) -> Result<(), ProjectError> {
        if let Some(conn) = self.conn.take() {
            storage::checkpoint_and_close(conn)?;
        }
        self.conn = Some(storage::open_project_db(&self.dir.join("project.db"))?);
        self.conn().pragma_update(None, "journal_mode", "DELETE")?;
        Ok(())
    }

    pub fn close(mut self) -> Result<(), ProjectError> {
        if let Some(conn) = self.conn.take() {
            storage::checkpoint_and_close(conn)?;
        }
        Ok(())
    }
}
