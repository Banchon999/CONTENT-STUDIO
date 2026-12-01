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
