mod common;
use std::fs;
use std::path::{Path, PathBuf};

use project::{pack, unpack, UnpackOutcome};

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
