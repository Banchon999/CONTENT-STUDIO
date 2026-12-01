//! Project package (`*.acsproj/`) and single-file transfer between machines (Pack / Unpack).
pub mod asset_store;
mod hash;
pub mod pack;
pub mod package;
pub mod timeline_store;

pub use pack::{pack, unpack, ManifestEntry, PackError, PackManifest, PackOptions, UnpackOutcome};
pub use asset_store::StoredAsset;
pub use package::{read_manifest, ProjectError, ProjectManifest, ProjectPackage};
