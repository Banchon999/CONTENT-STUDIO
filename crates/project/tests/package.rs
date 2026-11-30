mod common;
use project::{ProjectError, ProjectPackage};

#[test]
fn create_makes_package_layout() {
    let root = tempfile::tempdir().unwrap();
    let p = ProjectPackage::create(root.path(), "คลิปแรก").unwrap();
    let dir = p.dir().to_path_buf();
    assert!(dir.ends_with("คลิปแรก.acsproj"));
    for f in ["project.json", "project.db", "assets", "knowledge", "snapshots"] {
        assert!(dir.join(f).exists(), "missing {f}");
    }
    p.close().unwrap();
}

#[test]
fn second_open_is_locked() {
    let root = tempfile::tempdir().unwrap();
    let p = ProjectPackage::create(root.path(), "p").unwrap();
    let dir = p.dir().to_path_buf();
    assert!(matches!(ProjectPackage::open(&dir), Err(ProjectError::Locked)));
    p.close().unwrap();
    ProjectPackage::open(&dir).unwrap().close().unwrap();
}

#[test]
fn close_leaves_single_db_file() {
    let root = tempfile::tempdir().unwrap();
    let dir = common::make_project(root.path(), "p", "a.wav", b"data");
    assert!(dir.join("project.db").exists());
    assert!(!dir.join("project.db-wal").exists());
    assert!(!dir.join("project.db-shm").exists());
}

#[test]
fn revision_increments_per_commit() {
    let root = tempfile::tempdir().unwrap();
    let mut p = ProjectPackage::create(root.path(), "p").unwrap();
    assert_eq!(p.revision().unwrap(), 0);
    assert_eq!(p.commit_revision("a").unwrap(), 1);
    assert_eq!(p.commit_revision("b").unwrap(), 2);
    p.close().unwrap();
}
