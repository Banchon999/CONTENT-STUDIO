use std::path::{Path, PathBuf};

use project::{ProjectPackage, StoredAsset};
use serde::{Deserialize, Serialize};

use crate::{probe, AssetError, MediaInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    /// Copy into the project's `assets/` folder (travels with Pack).
    Copy,
    /// Keep the file where it is and reference it.
    Link,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub file_name: String,
    pub storage: String,
    pub path: PathBuf,
    pub media: MediaInfo,
    pub size: u64,
}

fn record(s: StoredAsset, media: MediaInfo) -> AssetRecord {
    AssetRecord { id: s.id, file_name: s.file_name, storage: s.storage, path: s.path, media, size: s.size }
}

/// Probe then import each file; one bad file does not stop the others. Results keep input order.
pub fn import_files(
    pkg: &mut ProjectPackage,
    ffprobe: &Path,
    files: &[PathBuf],
    mode: ImportMode,
) -> Vec<(PathBuf, Result<AssetRecord, AssetError>)> {
    files
        .iter()
        .map(|f| {
            let res = (|| {
                let media = probe(ffprobe, f)?;
                let json = serde_json::to_string(&media).expect("MediaInfo serializes");
                let stored = pkg.import_asset(f, mode == ImportMode::Copy, &json, "user")?;
                Ok(record(stored, media))
            })();
            (f.clone(), res)
        })
        .collect()
}

/// Assets that have media metadata (imported through [`import_files`]).
pub fn list_assets(pkg: &ProjectPackage) -> Result<Vec<AssetRecord>, AssetError> {
    Ok(pkg
        .stored_assets()?
        .into_iter()
        .filter_map(|s| {
            let media = serde_json::from_str::<MediaInfo>(s.info_json.as_deref()?).ok()?;
            Some(record(s, media))
        })
        .collect())
}
