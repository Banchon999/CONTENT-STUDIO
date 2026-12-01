//! Media import: FFprobe metadata, atomic copy/link into a project, thumbnails in the machine cache.
mod import;
mod probe;
mod thumbs;

use std::path::PathBuf;

pub use import::{import_files, list_assets, AssetRecord, ImportMode};
pub use probe::{probe, MediaInfo, MediaKind};
pub use thumbs::thumbnail;

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("{file} is not a media file this app can read: {reason}")]
    NotMedia { file: PathBuf, reason: String },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Project(project::ProjectError),
}

impl From<project::ProjectError> for AssetError {
    fn from(e: project::ProjectError) -> Self {
        match e {
            project::ProjectError::Io(io) => AssetError::Io(io),
            other => AssetError::Project(other),
        }
    }
}
