//! Project package (`*.acsproj/`) and single-file transfer between machines (Pack / Unpack).
mod hash;
pub mod pack;
pub mod package;
pub mod timeline_store;

pub use pack::{pack, unpack, ManifestEntry, PackError, PackManifest, PackOptions, UnpackOutcome};
pub use package::{read_manifest, ProjectError, ProjectManifest, ProjectPackage};
