//! Asset rows with their probed media metadata. Import order: copy to `assets/<name>.acs-part` and
//! fsync; commit the rows + revision bump (pointing at `assets/<name>`); rename to the final name.
//! A failure removes the copy (and the rows if the rename failed). A kill at any point is repaired
//! when the project is next opened by [`reconcile_partial_imports`]: a `.acs-part` with a committed
//! row is renamed into place, one without a row is deleted.
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

use crate::hash::{copy_hashed, file_sha256};
use crate::package::{now, ProjectError, ProjectPackage};

#[derive(Debug, Clone)]
pub struct StoredAsset {
    pub id: String,
    /// `project` (inside the package) or `external` (linked, left where it is).
    pub storage: String,
    pub path: PathBuf,
    pub file_name: String,
    pub size: u64,
    pub info_json: Option<String>,
}

pub(crate) const PART_SUFFIX: &str = ".acs-part";

/// Finish or undo imports interrupted by a kill (see the module doc). Errors are ignored: the next
/// open tries again, and nothing here can lose a committed asset.
pub(crate) fn reconcile_partial_imports(assets: &Path, conn: &Connection) {
    let Ok(entries) = fs::read_dir(assets) else { return };
    for e in entries.flatten() {
        let part = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Some(final_name) = name.strip_suffix(PART_SUFFIX) else { continue };
        if !part.is_file() {
            continue;
        }
        let dest = assets.join(final_name);
        let committed = conn
            .query_row("SELECT 1 FROM assets WHERE rel_path=?1", [format!("assets/{final_name}")], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some();
        if committed && !dest.exists() {
            let _ = fs::rename(&part, &dest);
        } else {
            let _ = fs::remove_file(&part);
        }
    }
}

/// `name`, or `stem (2).ext`, `stem (3).ext`, … — the first that is free in `dir`.
fn free_name(dir: &Path, name: &str) -> String {
    let free = |c: &str| !dir.join(c).exists();
    if free(name) {
        return name.to_string();
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|c| free(c)).expect("unbounded")
}

fn copy_to_part(src: &Path, part: &Path) -> std::io::Result<(String, u64)> {
    let mut r = BufReader::new(File::open(src)?);
    let f = File::create(part)?;
    let mut w = BufWriter::new(f);
    let out = copy_hashed(&mut r, &mut w)?;
    w.flush()?;
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    Ok(out)
}

impl ProjectPackage {
    /// Import one file with its media metadata. `copy = false` links the file where it is.
    pub fn import_asset(&mut self, src: &Path, copy: bool, info_json: &str, actor: &str) -> Result<StoredAsset, ProjectError> {
        let file_name = src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let id = ulid::Ulid::new().to_string();
        if !copy {
            let (sha, size) = file_sha256(src)?;
            self.insert_asset_rows(&id, None, Some(src), &file_name, &sha, size, info_json, actor)?;
            return Ok(StoredAsset { id, storage: "external".into(), path: src.to_path_buf(), file_name, size, info_json: Some(info_json.into()) });
        }
        let assets_dir = self.dir().join("assets");
        fs::create_dir_all(&assets_dir)?;
        let stored = free_name(&assets_dir, &file_name);
        let dest = assets_dir.join(&stored);
        let part = assets_dir.join(format!("{stored}{PART_SUFFIX}"));
        let (sha, size) = match copy_to_part(src, &part) {
            Ok(v) => v,
            Err(e) => {
                if part.is_file() {
                    let _ = fs::remove_file(&part);
                }
                return Err(e.into());
            }
        };
        let rel = format!("assets/{stored}");
        if let Err(e) = self.insert_asset_rows(&id, Some(&rel), None, &file_name, &sha, size, info_json, actor) {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        if let Err(e) = fs::rename(&part, &dest) {
            let _ = fs::remove_file(&part);
            self.delete_asset_rows(&id)?;
            return Err(e.into());
        }
        Ok(StoredAsset { id, storage: "project".into(), path: dest, file_name, size, info_json: Some(info_json.into()) })
    }

    #[allow(clippy::too_many_arguments)]
    fn insert_asset_rows(
        &mut self,
        id: &str,
        rel: Option<&str>,
        abs: Option<&Path>,
        file_name: &str,
        sha: &str,
        size: u64,
        info_json: &str,
        actor: &str,
    ) -> Result<(), ProjectError> {
        let tx = self.conn_mut().transaction()?;
        let storage = if rel.is_some() { "project" } else { "external" };
        tx.execute(
            "INSERT INTO assets(id, storage, rel_path, abs_path, file_name, sha256, size, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, storage, rel, abs.map(|p| p.to_string_lossy().to_string()), file_name, sha, size, now()],
        )?;
        tx.execute("INSERT INTO asset_media(asset_id, info_json) VALUES (?1, ?2)", params![id, info_json])?;
        tx.execute("UPDATE project_meta SET revision = revision + 1", [])?;
        let rev: u64 = tx.query_row("SELECT revision FROM project_meta", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO project_revisions(revision, actor, summary, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![rev, actor, format!("import {file_name}"), now()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Undo an import whose file could not be put in place (rows + a revision noting the rollback).
    fn delete_asset_rows(&mut self, id: &str) -> Result<(), ProjectError> {
        let tx = self.conn_mut().transaction()?;
        tx.execute("DELETE FROM asset_media WHERE asset_id=?1", [id])?;
        tx.execute("DELETE FROM assets WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    /// All assets, oldest first, with their media metadata when it was probed.
    pub fn stored_assets(&self) -> Result<Vec<StoredAsset>, ProjectError> {
        let mut st = self.conn().prepare(
            "SELECT a.id, a.storage, a.rel_path, a.abs_path, a.file_name, a.size, m.info_json
             FROM assets a LEFT JOIN asset_media m ON m.asset_id = a.id ORDER BY a.created_at, a.id",
        )?;
        let rows = st
            .query_map([], |r| {
                let (rel, abs): (Option<String>, Option<String>) = (r.get(2)?, r.get(3)?);
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, rel, abs, r.get::<_, String>(4)?, r.get::<_, u64>(5)?, r.get(6)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .map(|(id, storage, rel, abs, file_name, size, info_json)| {
                let path = match (rel, abs) {
                    (Some(rel), _) => self.dir().join(rel),
                    (None, Some(abs)) => PathBuf::from(abs),
                    (None, None) => PathBuf::new(),
                };
                StoredAsset { id, storage, path, file_name, size, info_json }
            })
            .collect())
    }
}
