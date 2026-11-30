//! Task 6 benchmark: render a 60 s 1080×1920 30 fps clip (3 picture layers, 2 audio tracks mixed +
//! loudness-normalised, Thai ASS subtitles) with the encoder this machine selects. Prints one JSON line.
//!
//!   cargo run --release -p render --bin render-bench -- --machine G [--seconds 60] [--force-software]
use std::time::Instant;

use render::{escape_filter_path, locate_ffmpeg, probe_capabilities, select_encoder, Codec, EncoderChoice};

const ASS: &str = "[Script Info]
ScriptType: v4.00+
PlayResX: 1080
PlayResY: 1920

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BorderStyle, Outline, Alignment, MarginV
Style: Default,Leelawadee UI,72,&H00FFFFFF,&H00000000,1,4,2,320

[Events]
Format: Layer, Start, End, Style, Text
";

fn arg(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let machine = arg(&args, "--machine").unwrap_or_else(|| "unknown".into());
    let seconds: u32 = arg(&args, "--seconds").and_then(|s| s.parse().ok()).unwrap_or(60);
    let ffmpeg = locate_ffmpeg().expect("ffmpeg not found (set ACS_FFMPEG)");
    let caps = probe_capabilities(&ffmpeg).expect("ffmpeg capabilities");
    let choice = if args.iter().any(|a| a == "--force-software") { EncoderChoice::Software } else { select_encoder(&caps, Codec::H264) };

    let work = std::env::temp_dir().join(format!("acs-render-bench-งาน-{}", std::process::id()));
    std::fs::create_dir_all(&work).unwrap();
    let mut ass = ASS.to_string();
    let lines = ["รู้ไหมว่า… ปู่ที่น้ำตกญี่ปุ่น", "ฤๅษีก็ได้ 60 นาที", "เด็กๆ ชอบมาก ราคา 1,250 บาท"];
    for i in 0..seconds / 2 {
        let (s, e) = (i * 2, i * 2 + 2);
        ass += &format!("Dialogue: 0,0:{:02}:{:02}.00,0:{:02}:{:02}.00,Default,{}\n", s / 60, s % 60, e / 60, e % 60, lines[i as usize % 3]);
    }
    let ass_path = work.join("ซับไทย.ass");
    std::fs::write(&ass_path, ass).unwrap();
    let out = work.join("ผลลัพธ์ 9x16.mp4");

    let d = seconds.to_string();
    let filter = format!(
        "[1:v]scale=900:900[l1];[2:v]scale=600:600[l2];[0:v][l1]overlay=90:300[a];[a][l2]overlay=240:1150[b];\
         [b]subtitles={}[v];[3:a][4:a]amix=inputs=2,loudnorm=I=-14:TP=-1.5:LRA=11[aout]",
        escape_filter_path(&ass_path.to_string_lossy())
    );
    let mut cmd = std::process::Command::new(&ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "lavfi", "-i", &format!("color=c=0x203040:s=1080x1920:r=30:d={d}")])
        .args(["-f", "lavfi", "-i", &format!("testsrc2=s=720x720:r=30:d={d}")])
        .args(["-f", "lavfi", "-i", &format!("smptehdbars=s=480x480:r=30:d={d}")])
        .args(["-f", "lavfi", "-i", &format!("sine=f=440:d={d}")])
        .args(["-f", "lavfi", "-i", &format!("sine=f=220:d={d}")])
        .args(["-filter_complex", &filter, "-map", "[v]", "-map", "[aout]"])
        .args(["-c:v", choice.ffmpeg_name(Codec::H264), "-b:v", "8M", "-pix_fmt", "yuv420p"])
        .args(["-c:a", "aac", "-b:a", "192k", "-t", &d])
        .arg(&out);
    let t = Instant::now();
    let status = cmd.status().expect("run ffmpeg");
    let secs = t.elapsed().as_secs_f64();
    let limit = match choice {
        EncoderChoice::Nvenc => Some(45.0),
        EncoderChoice::Qsv => Some(90.0),
        _ => None,
    };
    let line = serde_json::json!({
        "machine": machine, "os": std::env::consts::OS, "ffmpeg": caps.version,
        "verified_hw": caps.hw, "encoder": choice.ffmpeg_name(Codec::H264),
        "clip_seconds": seconds, "render_seconds": (secs * 10.0).round() / 10.0,
        "ok": status.success(), "limit_seconds": limit,
        "pass": status.success() && limit.is_none_or(|l| secs <= l),
        "output_bytes": std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0),
    });
    println!("{line}");
    let _ = std::fs::remove_dir_all(&work);
    if !status.success() {
        std::process::exit(1);
    }
}
