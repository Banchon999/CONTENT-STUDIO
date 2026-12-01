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

#[test]
fn leftover_partial_imports_are_removed_when_the_project_opens() {
    let t = tempfile::tempdir().unwrap();
    let p = ProjectPackage::create(t.path(), "p").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    // The app was killed while copying an import: the .part file has no asset row.
    std::fs::write(dir.join("assets").join("คลิป.mp4.acs-part"), b"half a file").unwrap();
    std::fs::write(dir.join("assets").join("keep.mp4"), b"x").unwrap();
    let p = ProjectPackage::open(&dir).unwrap();
    assert!(!dir.join("assets").join("คลิป.mp4.acs-part").exists());
    assert!(dir.join("assets").join("keep.mp4").exists(), "only uncommitted .acs-part copies are removed");
    p.close().unwrap();
}
