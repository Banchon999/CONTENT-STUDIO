use std::path::{Path, PathBuf};
use std::process::Command;

use core_app::app::AppCore;
use core_app::paths::AppPaths;

fn clip(dir: &Path) -> PathBuf {
    let p = dir.join("คลิป.mp4");
    let st = Command::new(render::locate_ffmpeg().expect("ffmpeg"))
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=2"])
        .args(["-f", "lavfi", "-i", "sine=d=2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"])
        .arg(&p)
        .status()
        .unwrap();
    assert!(st.success());
    p
}

#[test]
fn create_import_list_close_reopen_flow() {
    let t = tempfile::tempdir().unwrap();
    let paths = AppPaths::under(&t.path().join("app"));
    let src = clip(t.path());
    let core = AppCore::start(paths.clone()).unwrap();
    let p = core.project_create("ทดลอง", None).unwrap();
    assert!(p.dir.starts_with(&paths.projects_root));
    let res = core.asset_import(&p.id, &[src], "copy").unwrap();
    assert_eq!(res.len(), 1);
    let a = res[0].asset.as_ref().expect("imported");
    assert!(res[0].error.is_none());
    let thumb = a.thumbnail.as_ref().expect("thumbnail made on import");
    assert!(thumb.starts_with(paths.project_cache(&p.id)), "{}", thumb.display());
    assert!(thumb.is_file());
    let listed = core.assets_list(&p.id).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].asset.media.width, listed[0].asset.media.height), (Some(640), Some(360)));
    assert_eq!(listed[0].thumbnail.as_deref(), Some(thumb.as_path()));
    core.shutdown();
    drop(core);

    let core = AppCore::start(paths.clone()).unwrap();
    let open = core.projects_open();
    assert_eq!(open.len(), 1, "session restored");
    assert_eq!(open[0].id, p.id);
    assert_eq!(core.assets_list(&p.id).unwrap().len(), 1);
    assert_eq!(core.projects_recent()[0].id, p.id);
    core.shutdown();
}

#[test]
fn errors_carry_localized_messages() {
    let t = tempfile::tempdir().unwrap();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    assert_eq!(core.app_info().language, "th");
    let e = core.project_open(t.path()).unwrap_err();
    assert_eq!(e.code, "not_a_project");
    assert!(e.message.contains("ไม่ใช่โปรเจกต์"), "{}", e.message);
    core.set_language("en").unwrap();
    let e = core.project_open(t.path()).unwrap_err();
    assert!(e.message.contains("not an AI Content Studio project"), "{}", e.message);
    assert_eq!(core.set_language("fr").unwrap_err().code, "invalid_input");
    core.shutdown();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    assert_eq!(core.app_info().language, "en", "language is remembered");
    core.shutdown();
}

#[test]
fn bad_import_files_report_localized_errors_per_file() {
    let t = tempfile::tempdir().unwrap();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    let p = core.project_create("x", None).unwrap();
    let txt = t.path().join("notes.mp4");
    std::fs::write(&txt, "ข้อความ").unwrap();
    let res = core.asset_import(&p.id, &[txt], "copy").unwrap();
    let e = res[0].error.as_ref().unwrap();
    assert_eq!(e.code, "not_media");
    assert!(e.message.contains("notes.mp4") && e.message.contains("ไม่ใช่ไฟล์"), "{}", e.message);
    assert_eq!(core.asset_import("nope", &[], "copy").unwrap_err().code, "not_open");
    core.shutdown();
}

#[test]
fn pack_then_unpack_as_copy_opens_the_copy() {
    let t = tempfile::tempdir().unwrap();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    let p = core.project_create("แพ็ก", None).unwrap();
    let out = t.path().join("drive");
    let packed = core.project_pack(&p.id, &out).unwrap();
    assert!(packed.file.is_file());
    assert_eq!(core.projects_open().len(), 1, "project stays open after packing");
    let u = core.project_unpack(&packed.file, false).unwrap();
    assert_eq!(u.outcome, "up_to_date");
    let u = core.project_unpack(&packed.file, true).unwrap();
    assert_eq!(u.outcome, "imported");
    let open = core.projects_open();
    assert_eq!(open.len(), 2);
    assert_ne!(open[0].id, open[1].id);
    core.shutdown();
}

#[test]
fn platform_cache_dir_is_separate_from_app_data_even_when_the_os_uses_one_folder() {
    // On Windows the OS cache dir and local-data dir are the same folder (%LOCALAPPDATA%\<app>).
    let base = PathBuf::from("C:/Users/u/AppData/Local/studio.ai-content.desktop");
    let p = AppPaths::platform(&base, &base, Path::new("C:/Users/u/Documents"));
    for private in [&p.data_dir, &p.logs_dir] {
        assert!(!private.starts_with(&p.cache_dir), "{} is inside the WebView-readable cache", private.display());
    }
    assert!(!p.cache_dir.starts_with(&p.data_dir));
    assert_eq!(p.projects_root, PathBuf::from("C:/Users/u/Documents/AI Content Studio"));
}

#[test]
fn creating_a_project_twice_with_the_same_name_opens_two_projects() {
    let t = tempfile::tempdir().unwrap();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    let a = core.project_create("ซ้ำ", None).unwrap();
    let b = core.project_create("ซ้ำ", None).unwrap();
    assert_ne!(a.id, b.id);
    assert_ne!(a.dir, b.dir);
    assert_eq!(core.projects_open().len(), 2);
    core.shutdown();
}

#[test]
fn pack_with_a_missing_linked_file_names_it() {
    let t = tempfile::tempdir().unwrap();
    let core = AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap();
    let p = core.project_create("ลิงก์", None).unwrap();
    let src = clip(t.path());
    assert!(core.asset_import(&p.id, std::slice::from_ref(&src), "link").unwrap()[0].asset.is_some());
    std::fs::remove_file(&src).unwrap();
    let e = core.project_pack(&p.id, &t.path().join("drive")).unwrap_err();
    assert_eq!(e.code, "missing_file");
    assert!(e.message.contains("คลิป.mp4"), "{}", e.message);
    assert_eq!(core.projects_open().len(), 1, "the project stays open after a failed pack");
    core.shutdown();
}

#[test]
fn unpack_updates_a_project_kept_outside_the_projects_root() {
    let t = tempfile::tempdir().unwrap();
    let paths = AppPaths::under(&t.path().join("app"));
    let core = AppCore::start(paths.clone()).unwrap();
    let elsewhere = t.path().join("D-drive");
    let p = core.project_create("Clip", Some(&elsewhere)).unwrap();
    let packed = core.project_pack(&p.id, &t.path().join("drive")).unwrap();
    let u = core.project_unpack(&packed.file, false).unwrap();
    assert_eq!(u.outcome, "up_to_date");
    core.project_close(&p.id).unwrap();
    let u = core.project_unpack(&packed.file, false).unwrap();
    assert_eq!(u.outcome, "up_to_date", "found through Recent while closed");
    let in_root = std::fs::read_dir(&paths.projects_root).map(|d| d.count()).unwrap_or(0);
    assert_eq!(in_root, 0, "no same-id copy in the projects root");
    core.shutdown();
}

#[test]
fn missing_thumbnails_are_made_on_request() {
    let t = tempfile::tempdir().unwrap();
    let paths = AppPaths::under(&t.path().join("app"));
    let core = AppCore::start(paths.clone()).unwrap();
    let p = core.project_create("ภาพ", None).unwrap();
    let a = core.asset_import(&p.id, &[clip(t.path())], "copy").unwrap().remove(0).asset.unwrap();
    std::fs::remove_dir_all(paths.project_cache(&p.id)).unwrap(); // e.g. the project came from the other PC
    assert!(core.assets_list(&p.id).unwrap()[0].thumbnail.is_none());
    let thumb = core.asset_thumbnail(&p.id, &a.asset.id).unwrap();
    assert!(thumb.is_file());
    assert_eq!(core.assets_list(&p.id).unwrap()[0].thumbnail.as_deref(), Some(thumb.as_path()));
    core.shutdown();
}
