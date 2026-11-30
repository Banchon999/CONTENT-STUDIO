//! Which Thai fonts render stacked tone marks correctly with this machine's FFmpeg/libass?
//!   cargo run --release -p subtitles --example font_check -- [OUT_DIR]
//! Prints one JSON line per font and writes <OUT_DIR>/<font>.png samples for a visual check.
use std::path::{Path, PathBuf};

use subtitles::{build_ass, check_thai_marks, Cue, SubtitleStyle, Variant, WordTiming};
use timeline::{Ticks, TICKS_PER_SECOND};

const CANDIDATES: &[&str] = &["Sarabun", "Noto Sans Thai", "Leelawadee UI", "Tahoma", "Loma", "Garuda"];
const SAMPLE: &str = "รู้ไหมว่าปู่ที่น้ำตกญี่ปุ่นชอบฤๅษี";

/// Is `family` really available to libass (bundled, installed, or a Windows system font)?
fn available(family: &str, bundled: &Path) -> bool {
    let compact: String = family.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let bundled_hit = std::fs::read_dir(bundled).into_iter().flatten().flatten().any(|e| {
        e.file_name().to_string_lossy().to_lowercase().replace([' ', '-', '_'], "").starts_with(&compact)
    });
    if bundled_hit {
        return true;
    }
    if cfg!(windows) {
        let file = match family {
            "Leelawadee UI" => "LeelawUI.ttf",
            "Tahoma" => "tahoma.ttf",
            _ => return false,
        };
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
        return Path::new(&windir).join("Fonts").join(file).exists();
    }
    std::process::Command::new("fc-match")
        .args(["-f", "%{family}", family])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).split(',').any(|f| f.trim() == family))
        .unwrap_or(false)
}

fn main() {
    let ffmpeg = render::locate_ffmpeg().expect("ffmpeg");
    // Test kit layout: a `fonts` folder next to (or above) the exe; dev layout: the repo's assets/fonts.
    let exe = std::env::current_exe().unwrap();
    let fonts = exe
        .ancestors()
        .skip(1)
        .take(2)
        .map(|d| d.join("fonts"))
        .find(|d| d.is_dir())
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"));
    let out: PathBuf = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("acs-font-check"));
    std::fs::create_dir_all(&out).unwrap();
    for font in CANDIDATES {
        if !available(font, &fonts) {
            println!("{}", serde_json::json!({"font": font, "available": false}));
            continue;
        }
        let check = check_thai_marks(&ffmpeg, font, Some(&fonts));
        let png = out.join(format!("{}.png", font.replace(' ', "_")));
        let style = SubtitleStyle { font_name: font.to_string(), ..SubtitleStyle::default() };
        let cue = Cue {
            start: Ticks(0),
            end: Ticks(2 * TICKS_PER_SECOND),
            words: vec![WordTiming { text: SAMPLE.into(), start: Ticks(0), end: Ticks(TICKS_PER_SECOND / 2) }],
        };
        let ass = out.join("sample.ass");
        std::fs::write(&ass, build_ass(&[cue], &style, Variant::Horizontal16x9)).unwrap();
        let filter = format!(
            "subtitles={}:fontsdir={}",
            render::escape_filter_path(&ass.to_string_lossy()),
            render::escape_filter_path(&fonts.to_string_lossy())
        );
        let rendered = std::process::Command::new(&ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=c=0x203040:s=1920x1080:d=2", "-ss", "1"])
            .args(["-vf", &filter, "-frames:v", "1"])
            .arg(&png)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let line = match check {
            Ok(c) => serde_json::json!({"font": font, "available": true, "marks_ok": c.ok, "failed_cases": c.failed, "sample_png": png, "rendered": rendered}),
            Err(e) => serde_json::json!({"font": font, "error": e.to_string()}),
        };
        println!("{line}");
    }
}
