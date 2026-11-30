#![allow(dead_code)]
use std::fs;
use std::path::{Path, PathBuf};

use project::{PackOptions, ProjectPackage};

pub fn opts(machine: &str) -> PackOptions {
    PackOptions { collect_external: false, include_snapshots: false, exclude_global_assets: true, machine_label: machine.into() }
}

/// Create a project with one asset and close it. Returns the project dir.
pub fn make_project(parent: &Path, name: &str, asset_name: &str, bytes: &[u8]) -> PathBuf {
    let mut p = ProjectPackage::create(parent, name).unwrap();
    let src = parent.join(format!("src-{asset_name}"));
    fs::write(&src, bytes).unwrap();
    p.import_asset_copy(&src, asset_name).unwrap();
    p.commit_revision("import").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    dir
}

pub fn edit(dir: &Path) {
    let mut p = ProjectPackage::open(dir).unwrap();
    p.commit_revision("edit").unwrap();
    p.close().unwrap();
}
