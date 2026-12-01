//! A slow import (or pack) in one project must not block the rest of the app (review finding 2).
#![cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_app::app::AppCore;
use core_app::paths::AppPaths;

fn clip(dir: &Path) -> std::path::PathBuf {
    let p = dir.join("v.mp4");
    let st = Command::new(render::locate_ffmpeg().unwrap())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=1", "-pix_fmt", "yuv420p"])
        .arg(&p)
        .status()
        .unwrap();
    assert!(st.success());
    p
}

#[test]
fn slow_import_does_not_block_other_commands() {
    let t = tempfile::tempdir().unwrap();
    let real = render::locate_ffprobe().unwrap();
    let wrapper = t.path().join("slow-ffprobe");
    std::fs::write(&wrapper, format!("#!/bin/sh\nsleep 2\nexec \"{}\" \"$@\"\n", real.display())).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("ACS_FFPROBE", &wrapper);

    let core = Arc::new(AppCore::start(AppPaths::under(&t.path().join("app"))).unwrap());
    let a = core.project_create("A", None).unwrap();
    let b = core.project_create("B", None).unwrap();
    let src = clip(t.path());
    let importer = {
        let (core, id) = (core.clone(), a.id.clone());
        std::thread::spawn(move || core.asset_import(&id, &[src], "copy").unwrap())
    };
    std::thread::sleep(Duration::from_millis(300)); // the import is now inside its slow probe
    let started = Instant::now();
    assert_eq!(core.projects_open().len(), 2);
    core.set_language("en").unwrap();
    assert!(core.assets_list(&b.id).unwrap().is_empty());
    assert!(core.assets_list(&a.id).unwrap().is_empty());
    let _ = core.projects_recent();
    assert!(started.elapsed() < Duration::from_millis(500), "commands waited for the import: {:?}", started.elapsed());
    let res = importer.join().unwrap();
    assert!(res[0].asset.is_some(), "{:?}", res[0].error);
    assert_eq!(core.assets_list(&a.id).unwrap().len(), 1);
    core.shutdown();
}
