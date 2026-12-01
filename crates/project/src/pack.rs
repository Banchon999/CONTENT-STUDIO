use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use rusqlite::params;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::hash::copy_hashed;
use crate::package::{now, read_manifest, safe_name, ProjectError, ProjectPackage, EXTENSION};

pub const PACK_FORMAT_VERSION: u32 = 1;
const MANIFEST: &str = "manifest.json";
const STORED_EXT: &[&str] = &[
    "mp4", "mov", "mkv", "webm", "wav", "mp3", "m4a", "aac", "flac", "ogg", "opus", "png", "jpg", "jpeg", "webp", "zip",
];

#[derive(Debug, Clone)]
pub struct PackOptions {
    /// Copy linked external files into the pack.
    pub collect_external: bool,
    pub include_snapshots: bool,
    /// Global-library assets are referenced by hash only (relinked on the other machine).
    pub exclude_global_assets: bool,
    /// Short machine label used in the pack file name (e.g. "G", "C").
    pub machine_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalAsset {
    pub asset_id: String,
    pub pack_path: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackManifest {
    pub format_version: u32,
    pub project_id: String,
    pub name: String,
    pub revision: u64,
    pub sync_id: String,
    /// All sync ids of the packed project, oldest first (includes `sync_id`).
    pub lineage: Vec<String>,
    pub machine: String,
    pub created_at: String,
    pub app_version: String,
    pub entries: Vec<ManifestEntry>,
    pub external_assets: Vec<ExternalAsset>,
    /// File name of the pack as written (not stored inside the archive).
    #[serde(skip)]
    pub file_name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UnpackOutcome {
    Imported { path: PathBuf },
    Replaced { path: PathBuf, backup: PathBuf },
    /// Both machines edited since the last common sync. Nothing was changed.
    Diverged { local_revision: u64, pack_revision: u64 },
    /// The local project already contains this pack's state (same or older pack). Nothing was changed.
    UpToDate { path: PathBuf },
}

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("file {path} is corrupted")]
    HashMismatch { path: String },
    #[error("pack file is truncated or damaged")]
    Truncated,
    #[error("pack file was not finished writing")]
    Incomplete,
    #[error("file not found: {path}")]
    MissingFile { path: PathBuf },
    #[error("pack contains an unsafe path: {0}")]
    UnsafePath(String),
    #[error("pack does not contain this project (project.json missing or wrong id)")]
    NotAProject,
    #[error("pack format {found} is newer than this app supports")]
    UnsupportedSchema { found: u32 },
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl From<rusqlite::Error> for PackError {
    fn from(e: rusqlite::Error) -> Self {
        PackError::Project(e.into())
    }
}

fn excluded(rel: &str, opts: &PackOptions) -> bool {
    rel == "project.lock"
        || rel.starts_with("cache/")
        || rel.ends_with("-wal")
        || rel.ends_with("-shm")
        || rel.ends_with("-journal")
        || rel.ends_with(".partial")
        || rel.ends_with(crate::asset_store::PART_SUFFIX)
        || (!opts.include_snapshots && rel.starts_with("snapshots/"))
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        if e.file_type()?.is_dir() {
            walk(root, &p, out)?;
        } else {
            let rel = p.strip_prefix(root).expect("walk stays under root");
            out.push(rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"));
        }
    }
    Ok(())
}

fn method_for(path: &str) -> CompressionMethod {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if STORED_EXT.contains(&ext.as_str()) { CompressionMethod::Stored } else { CompressionMethod::Deflated }
}

fn add_file<W: Write + io::Seek>(zip: &mut ZipWriter<W>, name: &str, src: &Path) -> Result<ManifestEntry, PackError> {
    let o = SimpleFileOptions::default().compression_method(method_for(name)).large_file(true);
    zip.start_file(name, o).map_err(io::Error::other)?;
    let mut f = File::open(src).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            PackError::MissingFile { path: src.to_path_buf() }
        } else {
            e.into()
        }
    })?;
    let (sha256, size) = copy_hashed(&mut f, zip)?;
    Ok(ManifestEntry { path: name.to_string(), sha256, size })
}

/// Pack a closed project into `<out_dir>/<name>_rev<N>_<machine>_<date>.acspack`.
pub fn pack(project_dir: &Path, out_dir: &Path, opts: &PackOptions) -> Result<PackManifest, PackError> {
    fs::create_dir_all(out_dir)?;
    let mut pkg = ProjectPackage::open(project_dir)?;
    let manifest = pkg.manifest()?;
    let revision = pkg.revision()?;
    let previous_sync = pkg.last_sync_revision()?;
    let sync_id = ulid::Ulid::new().to_string();

    // Record the sync point inside the db that travels with the pack.
    pkg.conn().execute(
        "INSERT INTO sync_points(sync_id, revision, machine, at) VALUES (?1, ?2, ?3, ?4)",
        params![sync_id, revision, opts.machine_label, now()],
    )?;
    pkg.conn().execute("UPDATE project_meta SET last_sync_revision = ?1", [revision])?;
    let result = write_pack(&mut pkg, &manifest, revision, &sync_id, out_dir, opts);
    if result.is_err() {
        // Roll back the sync point so lineage only names packs that exist.
        let _ = pkg.conn().execute("DELETE FROM sync_points WHERE sync_id = ?1", [&sync_id]);
        let _ = pkg.conn().execute("UPDATE project_meta SET last_sync_revision = ?1", [previous_sync]);
    }
    pkg.close()?;
    result
}

fn write_pack(
    pkg: &mut ProjectPackage,
    manifest: &crate::ProjectManifest,
    revision: u64,
    sync_id: &str,
    out_dir: &Path,
    opts: &PackOptions,
) -> Result<PackManifest, PackError> {
    let lineage = pkg.lineage()?;
    let externals: Vec<(String, String, String)> = if opts.collect_external {
        let mut st = pkg.conn().prepare("SELECT id, abs_path, file_name FROM assets WHERE storage='external'")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        rows
    } else {
        Vec::new()
    };
    pkg.checkpoint()?;

    let dir = pkg.dir().to_path_buf();
    let mut files = Vec::new();
    walk(&dir, &dir, &mut files)?;
    files.retain(|f| !excluded(f, opts));
    files.sort();

    let date = chrono::Utc::now().format("%Y-%m-%d");
    let file_name =
        format!("{}_rev{}_{}_{}.acspack", safe_name(&manifest.name), revision, safe_name(&opts.machine_label), date);
    // Never replace an existing pack (it may be another project with the same name and revision).
    let mut file_name = file_name;
    if out_dir.join(&file_name).exists() {
        let stem = file_name.trim_end_matches(".acspack").to_string();
        file_name = (2..).map(|n| format!("{stem} ({n}).acspack")).find(|c| !out_dir.join(c).exists()).expect("unbounded");
    }
    let final_path = out_dir.join(&file_name);
    let partial = out_dir.join(format!("{file_name}.partial"));

    let write = || -> Result<PackManifest, PackError> {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(&partial)?));
        let mut entries = Vec::new();
        for f in &files {
            entries.push(add_file(&mut zip, f, &dir.join(f))?);
        }
        let mut external_assets = Vec::new();
        for (id, abs, name) in &externals {
            let pack_path = format!("external/{id}/{name}");
            entries.push(add_file(&mut zip, &pack_path, Path::new(abs))?);
            external_assets.push(ExternalAsset { asset_id: id.clone(), pack_path, file_name: name.clone() });
        }
        let m = PackManifest {
            format_version: PACK_FORMAT_VERSION,
            project_id: manifest.id.clone(),
            name: manifest.name.clone(),
            revision,
            sync_id: sync_id.to_string(),
            lineage,
            machine: opts.machine_label.clone(),
            created_at: now(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            entries,
            external_assets,
            file_name: file_name.clone(),
        };
        zip.start_file(MANIFEST, SimpleFileOptions::default()).map_err(io::Error::other)?;
        zip.write_all(&serde_json::to_vec_pretty(&m).map_err(io::Error::other)?)?;
        let w = zip.finish().map_err(io::Error::other)?;
        w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        fs::rename(&partial, &final_path)?;
        Ok(m)
    };
    let r = write();
    if r.is_err() {
        let _ = fs::remove_file(&partial);
    }
    r
}

fn read_pack_manifest(zip: &mut ZipArchive<File>) -> Result<PackManifest, PackError> {
    let mut s = String::new();
    zip.by_name(MANIFEST).map_err(|_| PackError::Truncated)?.read_to_string(&mut s).map_err(|_| PackError::Truncated)?;
    let probe: serde_json::Value = serde_json::from_str(&s).map_err(|_| PackError::Truncated)?;
    let found = probe.get("format_version").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    if found > PACK_FORMAT_VERSION {
        return Err(PackError::UnsupportedSchema { found });
    }
    serde_json::from_value(probe).map_err(|_| PackError::Truncated)
}

/// A manifest path must stay inside the staging folder: relative, '/'-separated, no `..`, `.`, `\\`, `:` or empty parts.
fn check_rel(p: &str) -> Result<(), PackError> {
    let bad = p.is_empty()
        || p.starts_with('/')
        || p.contains('\\')
        || p.contains(':')
        || p.split('/').any(|c| c.is_empty() || c == "." || c == "..");
    if bad { Err(PackError::UnsafePath(p.to_string())) } else { Ok(()) }
}

fn check_manifest_paths(m: &PackManifest) -> Result<(), PackError> {
    for e in &m.entries {
        check_rel(&e.path)?;
    }
    for x in &m.external_assets {
        check_rel(&x.pack_path)?;
        check_rel(&x.file_name)?;
        if x.file_name.contains('/') {
            return Err(PackError::UnsafePath(x.file_name.clone()));
        }
        let ulid_like = x.asset_id.len() == 26 && x.asset_id.chars().all(|c| c.is_ascii_alphanumeric());
        if !ulid_like {
            return Err(PackError::UnsafePath(x.asset_id.clone()));
        }
        if !m.entries.iter().any(|e| e.path == x.pack_path) {
            return Err(PackError::UnsafePath(x.pack_path.clone()));
        }
    }
    Ok(())
}

fn extract_verified(zip: &mut ZipArchive<File>, m: &PackManifest, into: &Path) -> Result<(), PackError> {
    for e in &m.entries {
        let mut entry = zip.by_name(&e.path).map_err(|_| PackError::Truncated)?;
        let dest = into.join(&e.path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&dest)?;
        let (sha, size) =
            copy_hashed(&mut entry, &mut out).map_err(|_| PackError::HashMismatch { path: e.path.clone() })?;
        if sha != e.sha256 || size != e.size {
            return Err(PackError::HashMismatch { path: e.path.clone() });
        }
    }
    Ok(())
}

/// Move collected external files into the package and repoint their asset rows.
fn adopt_externals(dir: &Path, m: &PackManifest) -> Result<(), PackError> {
    if m.external_assets.is_empty() {
        return Ok(());
    }
    let conn = storage::open_project_db(&dir.join("project.db")).map_err(ProjectError::from)?;
    for x in &m.external_assets {
        let rel = format!("assets/external/{}/{}", x.asset_id, x.file_name);
        let dest = dir.join(&rel);
        fs::create_dir_all(dest.parent().expect("has parent"))?;
        fs::rename(dir.join(&x.pack_path), &dest)?;
        conn.execute(
            "UPDATE assets SET storage='project', rel_path=?1, abs_path=NULL WHERE id=?2",
            params![rel, x.asset_id],
        )?;
    }
    storage::checkpoint_and_close(conn).map_err(ProjectError::from)?;
    let _ = fs::remove_dir_all(dir.join("external"));
    Ok(())
}

/// Find where this pack's project lives (or should live): the known local copy if given and it is this
/// project, else by name under `root`.
fn target_dir(root: &Path, m: &PackManifest, local: Option<&Path>) -> (PathBuf, bool) {
    if let Some(l) = local {
        if read_manifest(l).is_ok_and(|pj| pj.id == m.project_id) {
            return (l.to_path_buf(), true);
        }
    }
    let base = safe_name(&m.name);
    for i in 1.. {
        let name = if i == 1 { format!("{base}.{EXTENSION}") } else { format!("{base} ({i}).{EXTENSION}") };
        let p = root.join(name);
        match read_manifest(&p) {
            Ok(existing) if existing.id == m.project_id => return (p, true),
            Ok(_) => continue,
            Err(_) if p.exists() => continue,
            Err(_) => return (p, false),
        }
    }
    unreachable!()
}

/// Read a pack's manifest (project id, name, revision, lineage) without extracting anything.
pub fn pack_info(pack_file: &Path) -> Result<PackManifest, PackError> {
    let mut zip = ZipArchive::new(File::open(pack_file)?).map_err(|_| PackError::Truncated)?;
    let mut m = read_pack_manifest(&mut zip)?;
    m.file_name = pack_file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(m)
}

/// Extract and verify a pack into a fresh staging folder under `projects_root`.
fn stage(pack_file: &Path, projects_root: &Path) -> Result<(PathBuf, PackManifest), PackError> {
    if pack_file.to_string_lossy().ends_with(".partial") {
        return Err(PackError::Incomplete);
    }
    let mut zip = ZipArchive::new(File::open(pack_file)?).map_err(|_| PackError::Truncated)?;
    let m = read_pack_manifest(&mut zip)?;
    check_manifest_paths(&m)?;

    let temp = projects_root.join(format!(".unpack-{}", ulid::Ulid::new()));
    fs::create_dir_all(&temp)?;
    let staged = extract_verified(&mut zip, &m, &temp)
        .and_then(|_| match read_manifest(&temp) {
            Ok(pj) if pj.id == m.project_id => Ok(()),
            _ => Err(PackError::NotAProject),
        })
        .and_then(|_| adopt_externals(&temp, &m));
    match staged {
        Ok(()) => Ok((temp, m)),
        Err(e) => {
            let _ = fs::remove_dir_all(&temp);
            Err(e)
        }
    }
}

#[cfg(feature = "test-hooks")]
fn fail_swap_hook(projects_root: &Path, temp: &Path) {
    if std::env::var_os("PACK_TEST_FAIL_SWAP").is_some_and(|v| Path::new(&v) == projects_root) {
        let _ = fs::remove_dir_all(temp);
    }
}
#[cfg(not(feature = "test-hooks"))]
fn fail_swap_hook(_: &Path, _: &Path) {}

pub fn unpack(pack_file: &Path, projects_root: &Path) -> Result<UnpackOutcome, PackError> {
    unpack_into(pack_file, projects_root, None)
}

/// [`unpack`], comparing with (and replacing) `local` when it is this project's copy on this machine —
/// e.g. a project the user keeps outside `projects_root`. New projects still go under `projects_root`.
pub fn unpack_into(pack_file: &Path, projects_root: &Path, local: Option<&Path>) -> Result<UnpackOutcome, PackError> {
    let (temp, m) = stage(pack_file, projects_root)?;
    let (target, exists) = target_dir(projects_root, &m, local);
    if !exists {
        if let Err(e) = fs::rename(&temp, &target) {
            let _ = fs::remove_dir_all(&temp);
            return Err(e.into());
        }
        return Ok(UnpackOutcome::Imported { path: target });
    }

    let decision = (|| -> Result<UnpackOutcome, PackError> {
        // The project stays locked (open) for the whole lineage check. It is closed right before the
        // swap because Windows cannot rename a folder that has an open file inside; for the same reason
        // the first rename fails (and nothing changes) if anyone opens the project in that instant.
        let local = ProjectPackage::open(&target)?;
        let points = local.sync_points()?;
        let (rev, synced) = (local.revision()?, local.last_sync_revision()?);
        let up_to_date = points.iter().any(|(id, _)| *id == m.sync_id);
        // Fast-forward when nothing changed locally since a sync point that the pack also contains.
        // (Any such point, not only the last: an unedited re-pack or a crash mid-pack adds extra local points.)
        let clean = rev == synced;
        let descends = points.iter().any(|(id, r)| *r == rev && m.lineage.contains(id));
        local.close()?;
        if up_to_date {
            return Ok(UnpackOutcome::UpToDate { path: target.clone() });
        }
        if !(clean && descends) {
            return Ok(UnpackOutcome::Diverged { local_revision: rev, pack_revision: m.revision });
        }
        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S%.3f");
        let backup = target.with_file_name(format!(
            "{}.backup-{stamp}",
            target.file_name().expect("has name").to_string_lossy()
        ));
        fs::rename(&target, &backup)?;
        fail_swap_hook(projects_root, &temp);
        if let Err(e) = fs::rename(&temp, &target) {
            let restored = fs::rename(&backup, &target);
            return Err(match restored {
                Ok(()) => e.into(),
                Err(r) => io::Error::other(format!(
                    "{e}; and restoring the previous copy failed ({r}) — it is at {}",
                    backup.display()
                ))
                .into(),
            });
        }
        Ok(UnpackOutcome::Replaced { path: target.clone(), backup })
    })();
    if temp.exists() {
        let _ = fs::remove_dir_all(&temp);
    }
    decision
}

/// Import a pack as a separate project (new id) next to the existing one — the "keep both" answer
/// to [`UnpackOutcome::Diverged`].
pub fn unpack_as_copy(pack_file: &Path, projects_root: &Path) -> Result<UnpackOutcome, PackError> {
    let (temp, mut m) = stage(pack_file, projects_root)?;
    let res = (|| -> Result<PathBuf, PackError> {
        m.project_id = ulid::Ulid::new().to_string();
        let (target, exists) = target_dir(projects_root, &m, None);
        debug_assert!(!exists, "a fresh id never matches an existing project");
        // The copy is told apart by name too: its folder is "<name> (N).acsproj", so it is named "<name> (N)".
        let folder = target.file_name().expect("has name").to_string_lossy().to_string();
        let suffix = folder.trim_end_matches(&format!(".{EXTENSION}")).strip_prefix(safe_name(&m.name).as_str()).unwrap_or("").trim();
        let mut pj = read_manifest(&temp)?;
        pj.id = m.project_id.clone();
        if !suffix.is_empty() {
            pj.name = format!("{} {suffix}", pj.name);
        }
        fs::write(temp.join("project.json"), serde_json::to_vec_pretty(&pj).map_err(ProjectError::from)?)?;
        let conn = storage::open_project_db(&temp.join("project.db")).map_err(ProjectError::from)?;
        conn.execute("UPDATE project_meta SET id=?1, name=?2", params![pj.id, pj.name])?;
        storage::checkpoint_and_close(conn).map_err(ProjectError::from)?;
        fs::rename(&temp, &target)?;
        Ok(target)
    })();
    if temp.exists() {
        let _ = fs::remove_dir_all(&temp);
    }
    Ok(UnpackOutcome::Imported { path: res? })
}
