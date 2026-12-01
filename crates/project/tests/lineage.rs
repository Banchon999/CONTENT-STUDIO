mod common;
use std::fs;
use std::path::{Path, PathBuf};

use project::{pack, unpack, ProjectPackage, UnpackOutcome};

/// Machine G creates a project and packs it; machine C imports it.
fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("G")).unwrap();
    fs::create_dir_all(t.path().join("C")).unwrap();
    fs::create_dir_all(t.path().join("drive")).unwrap();
    let g = common::make_project(&t.path().join("G"), "p", "a.wav", b"a");
    let m = pack(&g, &t.path().join("drive"), &common::opts("G")).unwrap();
    let UnpackOutcome::Imported { path: c } = unpack(&t.path().join("drive").join(m.file_name), &t.path().join("C")).unwrap()
    else { panic!() };
    (t, g, c)
}

fn send(from: &Path, machine: &str, to_root: &Path, drive: &Path) -> UnpackOutcome {
    let m = pack(from, drive, &common::opts(machine)).unwrap();
    unpack(&drive.join(m.file_name), to_root).unwrap()
}

#[test]
fn unchanged_local_copy_is_replaced_with_backup() {
    let (t, g, c) = setup();
    common::edit(&c);
    match send(&c, "C", &t.path().join("G"), &t.path().join("drive")) {
        UnpackOutcome::Replaced { path, backup } => {
            assert_eq!(path, g);
            assert!(backup.exists());
        }
        other => panic!("expected Replaced, got {other:?}"),
    }
}

#[test]
fn edits_on_both_machines_are_reported_as_diverged() {
    let (t, g, c) = setup();
    common::edit(&c);
    common::edit(&g);
    match send(&c, "C", &t.path().join("G"), &t.path().join("drive")) {
        UnpackOutcome::Diverged { local_revision, pack_revision } => {
            assert_eq!(local_revision, 2);
            assert_eq!(pack_revision, 2);
        }
        other => panic!("expected Diverged, got {other:?}"),
    }
    assert!(g.join("project.db").exists(), "local copy must be untouched");
}

#[test]
fn two_packs_in_a_row_still_fast_forward() {
    let (t, g, c) = setup();
    common::edit(&c);
    pack(&c, &t.path().join("drive"), &common::opts("C")).unwrap();
    common::edit(&c);
    assert!(matches!(send(&c, "C", &t.path().join("G"), &t.path().join("drive")), UnpackOutcome::Replaced { .. }));
    let _ = g;
}

#[test]
fn importing_an_older_pack_is_up_to_date_not_a_downgrade() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    fs::create_dir_all(root.join("drive")).unwrap();
    let g = common::make_project(root, "p", "a.wav", b"a");
    let old = pack(&g, &root.join("drive"), &common::opts("G")).unwrap();
    common::edit(&g);
    pack(&g, &root.join("drive"), &common::opts("G")).unwrap();
    let outcome = unpack(&root.join("drive").join(old.file_name), root).unwrap();
    assert!(matches!(outcome, UnpackOutcome::UpToDate { .. }), "{outcome:?}");
}

#[test]
fn diverged_pack_can_be_kept_as_a_copy() {
    let (t, g, c) = setup();
    common::edit(&c);
    common::edit(&g);
    let m = pack(&c, &t.path().join("drive"), &common::opts("C")).unwrap();
    let file = t.path().join("drive").join(&m.file_name);
    assert!(matches!(unpack(&file, &t.path().join("G")).unwrap(), UnpackOutcome::Diverged { .. }));
    let UnpackOutcome::Imported { path: copy } = project::unpack_as_copy(&file, &t.path().join("G")).unwrap() else {
        panic!("expected Imported")
    };
    assert_ne!(copy, g);
    assert_eq!(copy.file_name().unwrap().to_string_lossy(), "p (2).acsproj");
    let (a, b) = (ProjectPackage::open(&g).unwrap(), ProjectPackage::open(&copy).unwrap());
    let (ma, mb) = (a.manifest().unwrap(), b.manifest().unwrap());
    assert_ne!(ma.id, mb.id, "the copy is a separate project");
    let meta_id: String = {
        let conn = storage::open_project_db(&copy.join("project.db")).unwrap();
        conn.query_row("SELECT id FROM project_meta", [], |r| r.get(0)).unwrap()
    };
    assert_eq!(meta_id, mb.id, "project.json and project_meta agree");
    assert_eq!(b.revision().unwrap(), 2);
    a.close().unwrap();
    b.close().unwrap();
}

#[test]
fn replace_restores_backup_when_second_rename_fails() {
    let (t, g, c) = setup();
    common::edit(&c);
    let m = pack(&c, &t.path().join("drive"), &common::opts("C")).unwrap();
    let root = t.path().join("G");
    std::env::set_var("PACK_TEST_FAIL_SWAP", &root);
    let res = unpack(&t.path().join("drive").join(&m.file_name), &root);
    std::env::remove_var("PACK_TEST_FAIL_SWAP");
    assert!(res.is_err(), "{res:?}");
    let p = ProjectPackage::open(&g).expect("local project is back in place");
    assert_eq!(p.revision().unwrap(), 1, "still the local state");
    p.close().unwrap();
    let leftovers: Vec<_> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    assert_eq!(leftovers.iter().filter(|n| n.contains("backup") || n.starts_with(".unpack")).count(), 0, "{leftovers:?}");
}

#[test]
fn reserved_windows_names_are_made_safe() {
    assert_eq!(project::safe_name("CON"), "CON_");
    assert_eq!(project::safe_name("aux.txt"), "aux.txt_");
    assert_eq!(project::safe_name("lpt9"), "lpt9_");
    assert_eq!(project::safe_name("ชื่อ."), "ชื่อ");
    assert_eq!(project::safe_name("คลิป  . "), "คลิป");
    assert_eq!(project::safe_name("a:b"), "a_b");
    assert_eq!(project::safe_name("CONSOLE"), "CONSOLE");
    assert_eq!(project::safe_name("COM10"), "COM10");
    assert_eq!(project::safe_name(" . "), "project");
    let t = tempfile::tempdir().unwrap();
    let p = ProjectPackage::create(t.path(), "nul").unwrap();
    assert_eq!(p.dir().file_name().unwrap().to_string_lossy(), "nul_.acsproj");
    assert_eq!(p.manifest().unwrap().name, "nul", "display name is unchanged");
    p.close().unwrap();
}
