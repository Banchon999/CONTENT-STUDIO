mod common;
use std::fs;

use assets::{import_files, list_assets, thumbnail, AssetError, ImportMode, MediaKind};
use project::ProjectPackage;

fn project(t: &tempfile::TempDir) -> ProjectPackage {
    ProjectPackage::create(t.path(), "สื่อ").unwrap()
}

#[test]
fn copy_import_puts_file_under_assets_and_bumps_revision() {
    let t = tempfile::tempdir().unwrap();
    let src = common::video(t.path(), "v.mp4");
    let mut p = project(&t);
    let rev = p.revision().unwrap();
    let res = import_files(&mut p, &common::ffprobe(), std::slice::from_ref(&src), ImportMode::Copy);
    let rec = res[0].1.as_ref().unwrap();
    assert!(rec.path.starts_with(p.dir().join("assets")));
    assert_eq!(fs::read(&rec.path).unwrap(), fs::read(&src).unwrap());
    assert_eq!(p.revision().unwrap(), rev + 1);
    let listed = list_assets(&p).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].media.kind, MediaKind::Video);
    assert_eq!(listed[0].storage, "project");
    p.close().unwrap();
}

#[test]
fn link_import_keeps_external_path() {
    let t = tempfile::tempdir().unwrap();
    let src = common::wav(t.path());
    let mut p = project(&t);
    let res = import_files(&mut p, &common::ffprobe(), std::slice::from_ref(&src), ImportMode::Link);
    let rec = res[0].1.as_ref().unwrap();
    assert_eq!((rec.storage.as_str(), rec.path.clone()), ("external", src));
    assert!(!p.dir().join("assets").join("tone.wav").exists());
    p.close().unwrap();
}

#[test]
fn rejects_zero_byte_and_text_renamed_to_mp4_but_imports_the_rest() {
    let t = tempfile::tempdir().unwrap();
    let good = common::video(t.path(), "good.mp4");
    let empty = t.path().join("empty.mp4");
    fs::write(&empty, b"").unwrap();
    let fake = t.path().join("notes.mp4");
    fs::write(&fake, "นี่คือข้อความ ไม่ใช่วิดีโอ").unwrap();
    let mut p = project(&t);
    let res = import_files(&mut p, &common::ffprobe(), &[empty.clone(), good, fake.clone()], ImportMode::Copy);
    assert!(matches!(&res[0].1, Err(AssetError::NotMedia { file, .. }) if *file == empty));
    assert!(res[1].1.is_ok());
    assert!(matches!(&res[2].1, Err(AssetError::NotMedia { .. })));
    assert_eq!(list_assets(&p).unwrap().len(), 1);
    p.close().unwrap();
}

#[test]
fn thai_file_name_imports_and_duplicate_names_do_not_overwrite() {
    let t = tempfile::tempdir().unwrap();
    let a = common::video(t.path(), "คลิป ทดสอบ.mp4");
    let sub = t.path().join("อีกที่");
    fs::create_dir(&sub).unwrap();
    let b = common::video(&sub, "คลิป ทดสอบ.mp4");
    let mut p = project(&t);
    let res = import_files(&mut p, &common::ffprobe(), &[a, b], ImportMode::Copy);
    let (r1, r2) = (res[0].1.as_ref().unwrap(), res[1].1.as_ref().unwrap());
    assert_ne!(r1.path, r2.path);
    assert!(r1.path.exists() && r2.path.exists());
    assert_eq!(r1.file_name, "คลิป ทดสอบ.mp4");
    p.close().unwrap();
}

#[test]
fn failed_copy_leaves_no_row_and_no_file() {
    let t = tempfile::tempdir().unwrap();
    let src = common::video(t.path(), "v.mp4");
    let mut p = project(&t);
    // Block the temporary copy target so the copy fails midway through the import.
    fs::create_dir_all(p.dir().join("assets").join("v.mp4.acs-part")).unwrap();
    let res = import_files(&mut p, &common::ffprobe(), &[src], ImportMode::Copy);
    assert!(matches!(res[0].1, Err(AssetError::Io(_))), "{:?}", res[0].1);
    assert!(list_assets(&p).unwrap().is_empty());
    assert!(!p.dir().join("assets").join("v.mp4").exists());
    p.close().unwrap();
}

#[test]
fn thumbnail_is_written_to_cache_not_project() {
    let t = tempfile::tempdir().unwrap();
    let src = common::video(t.path(), "v.mp4");
    let mut p = project(&t);
    let rec = import_files(&mut p, &common::ffprobe(), &[src], ImportMode::Copy).remove(0).1.unwrap();
    let cache = t.path().join("machine-cache").join("thumbs");
    let thumb = thumbnail(&common::ffmpeg(), &rec, &cache).unwrap();
    assert_eq!(thumb, cache.join(format!("{}.jpg", rec.id)));
    assert!(fs::metadata(&thumb).unwrap().len() > 1000);
    assert!(!thumb.starts_with(p.dir()));
    p.close().unwrap();
}
