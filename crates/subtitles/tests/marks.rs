//! Automated guard for the libass bug found in M0: some Thai fonts lose stacked tone marks.
use std::path::Path;

use subtitles::check_thai_marks;

fn ffmpeg() -> std::path::PathBuf {
    render::locate_ffmpeg().expect("ffmpeg")
}

#[test]
fn a_font_that_renders_marks_passes_the_check() {
    // Loma (TLWG) is known to render correctly with libass; skip where it is not installed.
    let Ok(out) = std::process::Command::new("fc-match").args(["-f", "%{family}", "Loma"]).output() else { return };
    if !String::from_utf8_lossy(&out.stdout).contains("Loma") {
        return;
    }
    let r = check_thai_marks(&ffmpeg(), "Loma", None).unwrap();
    assert!(r.ok, "{r:?}");
}

#[test]
fn check_reports_numbers_for_bundled_font() {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let r = check_thai_marks(&ffmpeg(), "Sarabun", Some(&fonts)).unwrap();
    assert_eq!(r.cases.len(), 5, "{r:?}");
    eprintln!("Sarabun mark check on this machine: {r:?}");
}
