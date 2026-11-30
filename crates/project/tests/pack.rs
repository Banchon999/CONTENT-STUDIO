mod common;
use std::fs;

use project::{pack, unpack, PackError, ProjectError, UnpackOutcome};
use sha2::{Digest, Sha256};

#[test]
fn pack_then_unpack_into_empty_root_imports_identical_files() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let dir = common::make_project(a.path(), "p", "voice.wav", b"RIFF-voice");
    let out = a.path().join("out");
    fs::create_dir(&out).unwrap();
    let m = pack(&dir, &out, &common::opts("G")).unwrap();
    let file = out.join(&m.file_name);
    assert!(m.file_name.starts_with("p_rev1_G_") && m.file_name.ends_with(".acspack"), "{}", m.file_name);
    match unpack(&file, b.path()).unwrap() {
        UnpackOutcome::Imported { path } => {
            let got = fs::read(path.join("assets/voice.wav")).unwrap();
            assert_eq!(got, b"RIFF-voice");
            for e in &m.entries {
                let bytes = fs::read(path.join(&e.path)).unwrap();
                assert_eq!(hex::encode(Sha256::digest(&bytes)), e.sha256, "{}", e.path);
            }
        }
        other => panic!("expected Imported, got {other:?}"),
    }
}

#[test]
fn pack_excludes_cache_lock_wal_and_partial_files() {
    let a = tempfile::tempdir().unwrap();
    let dir = common::make_project(a.path(), "p", "x.wav", b"x");
    fs::create_dir_all(dir.join("cache")).unwrap();
    fs::write(dir.join("cache/proxy.mp4"), b"proxy").unwrap();
    fs::write(dir.join("project.db-wal"), b"stale").unwrap();
    fs::write(dir.join("assets/tmp.partial"), b"p").unwrap();
    let m = pack(&dir, a.path(), &common::opts("G")).unwrap();
    let names: Vec<&str> = m.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(names.contains(&"project.db") && names.contains(&"project.json") && names.contains(&"assets/x.wav"));
    for bad in ["cache/proxy.mp4", "project.db-wal", "project.lock", "assets/tmp.partial"] {
        assert!(!names.contains(&bad), "{bad} must not be packed");
    }
}

#[test]
fn pack_of_open_project_is_refused() {
    let a = tempfile::tempdir().unwrap();
    let dir = common::make_project(a.path(), "p", "x.wav", b"x");
    let p = project::ProjectPackage::open(&dir).unwrap();
    assert!(matches!(pack(&dir, a.path(), &common::opts("G")), Err(PackError::Project(ProjectError::Locked))));
    p.close().unwrap();
}

#[test]
fn corrupted_byte_is_a_hash_mismatch() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let payload = vec![b'Q'; 4096];
    let dir = common::make_project(a.path(), "p", "clip.mp4", &payload);
    let m = pack(&dir, a.path(), &common::opts("G")).unwrap();
    let file = a.path().join(&m.file_name);
    let mut bytes = fs::read(&file).unwrap();
    let at = bytes.windows(4096).position(|w| w == payload.as_slice()).expect("media stored uncompressed");
    bytes[at + 100] ^= 0xFF;
    fs::write(&file, bytes).unwrap();
    match unpack(&file, b.path()) {
        Err(PackError::HashMismatch { path }) => assert_eq!(path, "assets/clip.mp4"),
        other => panic!("expected HashMismatch, got {other:?}"),
    }
    assert_eq!(fs::read_dir(b.path()).unwrap().count(), 0, "nothing may be left behind");
}

#[test]
fn truncated_pack_is_rejected() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let dir = common::make_project(a.path(), "p", "clip.mp4", &vec![7u8; 10_000]);
    let m = pack(&dir, a.path(), &common::opts("G")).unwrap();
    let file = a.path().join(&m.file_name);
    let bytes = fs::read(&file).unwrap();
    fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
    assert!(matches!(unpack(&file, b.path()), Err(PackError::Truncated)));
}

#[test]
fn leftover_partial_file_is_rejected_and_pack_leaves_none() {
    let a = tempfile::tempdir().unwrap();
    let dir = common::make_project(a.path(), "p", "x.wav", b"x");
    let out = a.path().join("out");
    fs::create_dir(&out).unwrap();
    let m = pack(&dir, &out, &common::opts("G")).unwrap();
    let leftovers: Vec<_> = fs::read_dir(&out).unwrap().filter_map(|e| {
        let n = e.unwrap().file_name().to_string_lossy().to_string();
        n.ends_with(".partial").then_some(n)
    }).collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    let partial = out.join(format!("{}.partial", m.file_name));
    fs::copy(out.join(&m.file_name), &partial).unwrap();
    assert!(matches!(unpack(&partial, a.path()), Err(PackError::Incomplete)));
}

#[test]
fn thai_filename_and_long_path_roundtrip() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let deep = "โฟลเดอร์ยาวมาก".repeat(6);
    let mut p = project::ProjectPackage::create(a.path(), "โปรเจกต์ทดสอบ").unwrap();
    let src = a.path().join("src.wav");
    fs::write(&src, b"thai").unwrap();
    let rel = format!("{deep}/{deep}/ฉากที่ 1 เสียงพากย์.wav");
    p.import_asset_copy(&src, &rel).unwrap();
    p.commit_revision("x").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    assert!(dir.join("assets").join(&rel).to_string_lossy().len() > 260);
    let m = pack(&dir, a.path(), &common::opts("C")).unwrap();
    let UnpackOutcome::Imported { path } = unpack(&a.path().join(&m.file_name), b.path()).unwrap() else { panic!() };
    assert_eq!(fs::read(path.join("assets").join(&rel)).unwrap(), b"thai");
}

#[test]
fn collect_external_embeds_linked_files() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let ext = a.path().join("ภายนอก.mp3");
    fs::write(&ext, b"music").unwrap();
    let mut p = project::ProjectPackage::create(a.path(), "p").unwrap();
    let id = p.link_external_asset(&ext).unwrap();
    p.commit_revision("link").unwrap();
    let dir = p.dir().to_path_buf();
    p.close().unwrap();
    let mut o = common::opts("G");
    o.collect_external = true;
    let m = pack(&dir, a.path(), &o).unwrap();
    fs::remove_file(&ext).unwrap();
    let UnpackOutcome::Imported { path } = unpack(&a.path().join(&m.file_name), b.path()).unwrap() else { panic!() };
    let q = project::ProjectPackage::open(&path).unwrap();
    let local = q.asset_path(&id).unwrap();
    assert!(local.starts_with(&path));
    assert_eq!(fs::read(local).unwrap(), b"music");
    q.close().unwrap();
}
