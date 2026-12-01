use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use render::{escape_filter_path, locate_ffmpeg, select_encoder, transcode_args, Codec, EncoderChoice, FfmpegCaps, HwEncoder};

fn caps(hw: Vec<HwEncoder>) -> FfmpegCaps {
    FfmpegCaps { version: "ffmpeg version test".into(), encoders: BTreeSet::new(), filters: BTreeSet::new(), hw }
}

#[test]
fn prefers_nvenc_then_qsv_then_amf_then_software() {
    assert_eq!(select_encoder(&caps(vec![HwEncoder::Qsv, HwEncoder::Nvenc]), Codec::H264), EncoderChoice::Nvenc);
    assert_eq!(select_encoder(&caps(vec![HwEncoder::Amf, HwEncoder::Qsv]), Codec::H264), EncoderChoice::Qsv);
    assert_eq!(select_encoder(&caps(vec![HwEncoder::Amf]), Codec::H264), EncoderChoice::Amf);
    assert_eq!(select_encoder(&caps(vec![]), Codec::H264), EncoderChoice::Software);
}

#[test]
fn encoder_names_per_codec() {
    assert_eq!(EncoderChoice::Qsv.ffmpeg_name(Codec::H264), "h264_qsv");
    assert_eq!(EncoderChoice::Nvenc.ffmpeg_name(Codec::Hevc), "hevc_nvenc");
    assert_eq!(EncoderChoice::Software.ffmpeg_name(Codec::H264), "libx264");
    assert_eq!(EncoderChoice::Software.ffmpeg_name(Codec::Hevc), "libx265");
}

#[test]
fn thai_windows_path_stays_one_argument() {
    let input = Path::new(r"C:\งาน\ฉากที่ 1 เสียงพากย์.wav");
    let args = transcode_args(input, Path::new(r"C:\งาน\out put.mp4"), EncoderChoice::Qsv, Codec::H264);
    assert!(args.iter().any(|a| a == input.as_os_str()), "{args:?}");
    assert!(args.iter().any(|a| a == "h264_qsv"));
}

#[test]
fn filter_paths_are_escaped_for_filtergraphs() {
    assert_eq!(escape_filter_path(r"C:\งาน\sub ไทย.ass"), r"'C\:/งาน/sub ไทย.ass'");
    assert_eq!(escape_filter_path("/tmp/it's.ass"), r"'/tmp/it\'\''s.ass'");
}

#[test]
fn escaped_subtitle_path_with_colon_quote_and_thai_renders_in_real_ffmpeg() {
    let ffmpeg = locate_ffmpeg().expect("ffmpeg");
    let dir = tempfile::tempdir().unwrap();
    // ':' is illegal in Windows names; there the drive letter (C:\) exercises the colon escape instead.
    let sub_dir = dir.path().join(if cfg!(windows) { "ฉาก's ทดสอบ" } else { "a:b ฉาก's" });
    std::fs::create_dir_all(&sub_dir).unwrap();
    let ass = sub_dir.join("ซับ.ass");
    std::fs::write(&ass, "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, Alignment\nStyle: Default,Sans,24,&H00FFFFFF,2\n\n[Events]\nFormat: Layer, Start, End, Style, Text\nDialogue: 0,0:00:00.00,0:00:01.00,Default,สวัสดี\n").unwrap();
    let filter = format!("subtitles={}", escape_filter_path(&ass.to_string_lossy()));
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=320x240:d=1", "-vf"])
        .arg(&filter)
        .args(["-frames:v", "1", "-f", "null", "-"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{filter}\n{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn filter_path_escapes_equals_sign() {
    assert_eq!(escape_filter_path("/tmp/a=b.ass"), r"'/tmp/a\=b.ass'");
    let Some(ffmpeg) = locate_ffmpeg() else { return };
    let t = tempfile::tempdir().unwrap();
    let sub = t.path().join("a=b, [x];y.ass");
    std::fs::write(&sub, "[Script Info]\nScriptType: v4.00+\nPlayResX: 320\nPlayResY: 240\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Sans,40,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,HELLO\n").unwrap();
    let out = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=320x240:d=0.5"])
        .args(["-vf", &format!("subtitles={}", escape_filter_path(&sub.to_string_lossy())), "-frames:v", "1", "-f", "null", "-"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}
