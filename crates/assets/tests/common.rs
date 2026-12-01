#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn ffmpeg() -> PathBuf {
    render::locate_ffmpeg().expect("ffmpeg")
}
pub fn ffprobe() -> PathBuf {
    render::locate_ffprobe().expect("ffprobe")
}

fn run(args: &[&str], out: &Path) {
    let st = Command::new(ffmpeg()).args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).arg(out).status().unwrap();
    assert!(st.success(), "ffmpeg failed for {}", out.display());
}

/// 2 s, 640×360, 30 fps H.264 + stereo AAC.
pub fn video(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    run(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=2", "-f", "lavfi", "-i", "sine=f=440:d=2",
          "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "2", "-shortest"], &p);
    p
}
pub fn wav(dir: &Path) -> PathBuf {
    let p = dir.join("tone.wav");
    run(&["-f", "lavfi", "-i", "sine=f=440:d=1:sample_rate=48000"], &p);
    p
}
pub fn png(dir: &Path) -> PathBuf {
    let p = dir.join("still.png");
    run(&["-f", "lavfi", "-i", "testsrc2=s=800x600", "-frames:v", "1"], &p);
    p
}
