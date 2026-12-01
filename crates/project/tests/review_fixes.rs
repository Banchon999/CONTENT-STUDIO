//! Final-review findings (M1): each test reproduces one finding.
mod common;
use std::fs;

use project::{pack, pack_info, unpack, unpack_as_copy, unpack_into, PackError, ProjectPackage, UnpackOutcome};

#[test]
fn create_with_an_existing_name_never_touches_the_existing_project() {
    let t = tempfile::tempdir().unwrap();
    let a = ProjectPackage::create(t.path(), "Test").unwrap();
    let (a_dir, a_id) = (a.dir().to_path_buf(), a.manifest().unwrap().id);
    // Still open: creating "Test" again must not rewrite the open project's project.json.
    let b = ProjectPackage::create(t.path(), "Test").unwrap();
    assert_ne!(b.dir(), a_dir);
    assert_eq!(b.dir().file_name().unwrap().to_string_lossy(), "Test (2).acsproj");
    assert_eq!(a.manifest().unwrap().id, a_id);
    a.close().unwrap();
    // Closed, and a name that maps to the same folder ("Test." → "Test"): still a new folder.
    let c = ProjectPackage::create(t.path(), "Test.").unwrap();
    assert_eq!(c.dir().file_name().unwrap().to_string_lossy(), "Test (3).acsproj");
    assert_eq!(project::read_manifest(&a_dir).unwrap().id, a_id);
    b.close().unwrap();
    c.close().unwrap();
}

#[test]
fn interrupted_import_is_finished_or_removed_on_open_and_real_part_files_are_kept() {
    let t = tempfile::tempdir().unwrap();
    let mut p = ProjectPackage::create(t.path(), "p").unwrap();
    let src = t.path().join("clip.mp4");
    fs::write(&src, b"media").unwrap();
    let rec = p.import_asset(&src, true, "{}", "user").unwrap();
    let legit = t.path().join("video.part");
    fs::write(&legit, b"a real file named .part").unwrap();
    let kept = p.import_asset(&legit, true, "{}", "user").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    // Killed after the row was committed but before the final rename.
    fs::rename(&rec.path, dir.join("assets/clip.mp4.acs-part")).unwrap();
    // Killed mid-copy of another file: no row.
    fs::write(dir.join("assets/other.mov.acs-part"), b"half").unwrap();
    let p = ProjectPackage::open(&dir).unwrap();
    assert!(dir.join("assets/clip.mp4").is_file(), "committed import is completed");
    assert!(!dir.join("assets/other.mov.acs-part").exists(), "uncommitted copy is removed");
    assert!(kept.path.is_file(), "an imported file named *.part is not swept");
    assert!(p.stored_assets().unwrap().iter().all(|a| a.path.is_file()), "no row without its file");
    p.close().unwrap();
}

#[test]
fn pack_names_the_linked_file_that_is_missing() {
    let t = tempfile::tempdir().unwrap();
    let mut p = ProjectPackage::create(t.path(), "p").unwrap();
    let linked = t.path().join("ภาพ ลิงก์.png");
    fs::write(&linked, b"x").unwrap();
    p.import_asset(&linked, false, "{}", "user").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    fs::remove_file(&linked).unwrap();
    let mut o = common::opts("G");
    o.collect_external = true;
    match pack(&dir, &t.path().join("drive"), &o) {
        Err(PackError::MissingFile { path }) => assert_eq!(path, linked),
        other => panic!("expected MissingFile, got {other:?}"),
    }
    let left: Vec<_> = fs::read_dir(t.path().join("drive")).map(|d| d.count()).into_iter().collect();
    assert!(left.is_empty() || left == vec![0], "no partial pack left behind");
}

#[test]
fn keep_both_copy_gets_its_own_name_and_packs_never_overwrite_each_other() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("root");
    fs::create_dir_all(&root).unwrap();
    let g = common::make_project(&root, "คลิป", "a.wav", b"a");
    let drive = t.path().join("drive");
    let m = pack(&g, &drive, &common::opts("G")).unwrap();
    let UnpackOutcome::Imported { path: copy } = unpack_as_copy(&drive.join(&m.file_name), &root).unwrap() else { panic!() };
    let c = ProjectPackage::open(&copy).unwrap();
    assert_eq!(c.manifest().unwrap().name, "คลิป (2)");
    c.close().unwrap();
    let meta: String = storage::open_project_db(&copy.join("project.db")).unwrap()
        .query_row("SELECT name FROM project_meta", [], |r| r.get(0)).unwrap();
    assert_eq!(meta, "คลิป (2)");
    // Two different projects with the same name, same revision, same day → two pack files.
    let other_parent = t.path().join("elsewhere");
    fs::create_dir_all(&other_parent).unwrap();
    let h = common::make_project(&other_parent, "คลิป", "b.wav", b"b");
    let m1 = pack(&g, &drive, &common::opts("G")).unwrap();
    let m2 = pack(&h, &drive, &common::opts("G")).unwrap();
    assert_ne!(m1.file_name, m2.file_name);
    assert_eq!(pack_info(&drive.join(&m1.file_name)).unwrap().project_id, project::read_manifest(&g).unwrap().id);
    assert_eq!(pack_info(&drive.join(&m2.file_name)).unwrap().project_id, project::read_manifest(&h).unwrap().id);
}

#[test]
fn unpack_into_a_known_local_copy_outside_the_projects_root() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("Projects");
    let moved = t.path().join("D-drive");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&moved).unwrap();
    let local = common::make_project(&moved, "Clip", "a.wav", b"a");
    let drive = t.path().join("drive");
    let m = pack(&local, &drive, &common::opts("G")).unwrap();
    let file = drive.join(&m.file_name);
    let out = unpack_into(&file, &root, Some(&local)).unwrap();
    assert!(matches!(out, UnpackOutcome::UpToDate { ref path } if *path == local), "{out:?}");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0, "no same-id fork in the projects root");
    // Without the hint the old behaviour (search the root) still works.
    assert!(matches!(unpack(&file, &root).unwrap(), UnpackOutcome::Imported { .. }));
}
