//! Final-review C1/I1: crafted packs must not write outside the projects root; stale sync points must not block import.
mod common;
use std::fs;
use std::io::Write;
use std::path::Path;

use project::{pack, unpack, PackError, UnpackOutcome};
use sha2::{Digest, Sha256};

fn crafted(path: &Path, entries: &[(&str, &[u8])], externals: serde_json::Value, project_id: &str) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    let mut manifest_entries = Vec::new();
    for (name, data) in entries {
        z.start_file(*name, o).unwrap();
        z.write_all(data).unwrap();
        manifest_entries.push(serde_json::json!({"path": name, "sha256": hex::encode(Sha256::digest(data)), "size": data.len()}));
    }
    let m = serde_json::json!({
        "format_version": 1, "project_id": project_id, "name": "evil", "revision": 1, "sync_id": "S1",
        "lineage": ["S1"], "machine": "X", "created_at": "2026-11-30T00:00:00Z", "app_version": "0",
        "entries": manifest_entries, "external_assets": externals
    });
    z.start_file("manifest.json", o).unwrap();
    z.write_all(m.to_string().as_bytes()).unwrap();
    z.finish().unwrap();
}

const PJ: &[u8] = br#"{"id":"01JDQ8Z3K4M5N6P7Q8R9S0T1V3","name":"evil","schema_version":1,"app_version":"0"}"#;

#[test]
fn parent_dir_entry_is_rejected_and_nothing_escapes() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("projects");
    fs::create_dir(&root).unwrap();
    let p = t.path().join("evil.acspack");
    crafted(&p, &[("project.json", PJ), ("../escaped.txt", b"x")], serde_json::json!([]), "01JDQ8Z3K4M5N6P7Q8R9S0T1V3");
    assert!(matches!(unpack(&p, &root), Err(PackError::UnsafePath(_))));
    assert!(!t.path().join("escaped.txt").exists());
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
}

#[test]
fn absolute_entry_is_rejected() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("evil.acspack");
    let abs = t.path().join("abs.txt").to_string_lossy().to_string();
    crafted(&p, &[("project.json", PJ), (abs.as_str(), b"x")], serde_json::json!([]), "01JDQ8Z3K4M5N6P7Q8R9S0T1V3");
    assert!(matches!(unpack(&p, t.path()), Err(PackError::UnsafePath(_))));
    assert!(!Path::new(&abs).exists());
}

#[test]
fn external_rename_source_cannot_point_outside_the_pack() {
    let t = tempfile::tempdir().unwrap();
    let victim = t.path().join("secret.docx");
    fs::write(&victim, b"mine").unwrap();
    let root = t.path().join("projects");
    fs::create_dir(&root).unwrap();
    let p = t.path().join("evil.acspack");
    let ext = serde_json::json!([{"asset_id": "01JDQ8Z3K4M5N6P7Q8R9S0T1A1", "pack_path": "../../secret.docx", "file_name": "a.mp3"}]);
    crafted(&p, &[("project.json", PJ)], ext, "01JDQ8Z3K4M5N6P7Q8R9S0T1V3");
    assert!(matches!(unpack(&p, &root), Err(PackError::UnsafePath(_))));
    assert_eq!(fs::read(&victim).unwrap(), b"mine");
}

#[test]
fn pack_without_matching_project_json_is_rejected() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("garbage.acspack");
    crafted(&p, &[("notes.txt", b"hi")], serde_json::json!([]), "01JDQ8Z3K4M5N6P7Q8R9S0T1V3");
    assert!(matches!(unpack(&p, t.path()), Err(PackError::NotAProject)));
}

#[test]
fn packing_twice_without_edits_still_fast_forwards_on_the_other_machine() {
    let t = tempfile::tempdir().unwrap();
    for d in ["G", "C", "drive"] {
        fs::create_dir_all(t.path().join(d)).unwrap();
    }
    let drive = t.path().join("drive");
    let g = common::make_project(&t.path().join("G"), "p", "a.wav", b"a");
    let m1 = pack(&g, &drive, &common::opts("G")).unwrap();
    let UnpackOutcome::Imported { path: c } = unpack(&drive.join(m1.file_name), &t.path().join("C")).unwrap() else { panic!() };
    // G packs again without editing (or crashed after recording a sync point): G's lineage gains an extra id.
    pack(&g, &drive, &common::opts("G")).unwrap();
    common::edit(&c);
    let m3 = pack(&c, &drive, &common::opts("C")).unwrap();
    let out = unpack(&drive.join(m3.file_name), &t.path().join("G")).unwrap();
    assert!(matches!(out, UnpackOutcome::Replaced { .. }), "{out:?}");
}
