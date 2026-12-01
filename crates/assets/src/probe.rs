use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use timeline::{FrameRate, TICKS_PER_SECOND};

use crate::AssetError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub kind: MediaKind,
    pub duration_ticks: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<FrameRate>,
    pub vfr: bool,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub channels: Option<u32>,
    pub sample_rate: Option<u32>,
}

/// Single-picture formats; FFprobe reports these as `image2` or `<codec>_pipe`.
const IMAGE_CODECS: &[&str] = &["png", "mjpeg", "webp", "bmp", "tiff", "gif", "jpegls"];
/// Things FFprobe will "open" that are not media (text shown as ANSI art, subtitles, raw data).
const NOT_MEDIA_FORMATS: &[&str] = &["tty", "srt", "ass", "webvtt", "data", "lrc", "sami", "microdvd"];

fn rate(v: &Value) -> Option<FrameRate> {
    let s = v.as_str()?;
    let (n, d) = s.split_once('/')?;
    let (num, den) = (n.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
    (num > 0 && den > 0).then_some(FrameRate { num, den })
}
fn num<T: std::str::FromStr>(v: &Value) -> Option<T> {
    match v {
        Value::String(s) => s.parse().ok(),
        Value::Number(n) => n.to_string().parse().ok(),
        _ => None,
    }
}

pub fn probe(ffprobe: &Path, file: &Path) -> Result<MediaInfo, AssetError> {
    let not_media = |reason: String| AssetError::NotMedia { file: file.to_path_buf(), reason };
    let meta = std::fs::metadata(file)?;
    if meta.len() == 0 {
        return Err(not_media("file is empty".into()));
    }
    let out = crate::quiet(Command::new(ffprobe))
        .args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"])
        .arg(file)
        .output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(not_media(if msg.is_empty() { "unreadable".into() } else { msg }));
    }
    let doc: Value = serde_json::from_slice(&out.stdout).map_err(|e| not_media(e.to_string()))?;
    let format_name = doc["format"]["format_name"].as_str().unwrap_or_default().to_string();
    if format_name.split(',').any(|f| NOT_MEDIA_FORMATS.contains(&f)) {
        return Err(not_media(format!("not audio, video or a picture ({format_name})")));
    }
    let streams = doc["streams"].as_array().cloned().unwrap_or_default();
    let is_cover = |s: &Value| s["disposition"]["attached_pic"].as_i64() == Some(1);
    let video = streams.iter().find(|s| s["codec_type"] == "video" && !is_cover(s));
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let video_codec = video.and_then(|v| v["codec_name"].as_str()).map(str::to_string);
    let is_image = video.is_some()
        && audio.is_none()
        && (format_name == "image2" || format_name.ends_with("_pipe"))
        && video_codec.as_deref().is_some_and(|c| IMAGE_CODECS.contains(&c));
    let kind = match (video, audio) {
        _ if is_image => MediaKind::Image,
        (Some(_), _) => MediaKind::Video,
        (None, Some(_)) => MediaKind::Audio,
        (None, None) => return Err(not_media("no audio or video streams".into())),
    };
    let duration_ticks = if kind == MediaKind::Image {
        None
    } else {
        num::<f64>(&doc["format"]["duration"])
            .or_else(|| video.or(audio).and_then(|s| num::<f64>(&s["duration"])))
            .map(|secs| (secs * TICKS_PER_SECOND as f64).round() as i64)
    };
    let (r, avg) = video.map(|v| (rate(&v["r_frame_rate"]), rate(&v["avg_frame_rate"]))).unwrap_or((None, None));
    let fps = if kind == MediaKind::Video { avg.or(r) } else { None };
    let vfr = kind == MediaKind::Video && matches!((r, avg), (Some(a), Some(b)) if a.num as u64 * b.den as u64 != b.num as u64 * a.den as u64);
    Ok(MediaInfo {
        kind,
        duration_ticks,
        width: video.and_then(|v| num(&v["width"])),
        height: video.and_then(|v| num(&v["height"])),
        fps,
        vfr,
        video_codec,
        audio_codec: audio.and_then(|a| a["codec_name"].as_str()).map(str::to_string),
        channels: audio.and_then(|a| num(&a["channels"])),
        sample_rate: audio.and_then(|a| num(&a["sample_rate"])),
    })
}
