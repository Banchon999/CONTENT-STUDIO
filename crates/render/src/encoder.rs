use std::ffi::OsString;
use std::path::Path;

use crate::{FfmpegCaps, HwEncoder};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Codec {
    H264,
    Hevc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum EncoderChoice {
    Nvenc,
    Qsv,
    Amf,
    Software,
}

impl EncoderChoice {
    pub fn ffmpeg_name(self, codec: Codec) -> &'static str {
        match (self, codec) {
            (EncoderChoice::Nvenc, Codec::H264) => "h264_nvenc",
            (EncoderChoice::Nvenc, Codec::Hevc) => "hevc_nvenc",
            (EncoderChoice::Qsv, Codec::H264) => "h264_qsv",
            (EncoderChoice::Qsv, Codec::Hevc) => "hevc_qsv",
            (EncoderChoice::Amf, Codec::H264) => "h264_amf",
            (EncoderChoice::Amf, Codec::Hevc) => "hevc_amf",
            (EncoderChoice::Software, Codec::H264) => "libx264",
            (EncoderChoice::Software, Codec::Hevc) => "libx265",
        }
    }
}

/// Render presets describe the target; the encoder is picked per machine: NVENC > QSV > AMF > software.
pub fn select_encoder(caps: &FfmpegCaps, _codec: Codec) -> EncoderChoice {
    let has = |h: HwEncoder| caps.hw.contains(&h);
    if has(HwEncoder::Nvenc) {
        EncoderChoice::Nvenc
    } else if has(HwEncoder::Qsv) {
        EncoderChoice::Qsv
    } else if has(HwEncoder::Amf) {
        EncoderChoice::Amf
    } else {
        EncoderChoice::Software
    }
}

/// Arguments for a simple transcode. Paths are passed as single OS arguments (no shell, no splitting).
pub fn transcode_args(input: &Path, output: &Path, encoder: EncoderChoice, codec: Codec) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["-hide_banner", "-y", "-i"].iter().map(OsString::from).collect();
    a.push(input.as_os_str().to_owned());
    a.extend(["-c:v", encoder.ffmpeg_name(codec), "-c:a", "aac"].iter().map(OsString::from));
    a.push(output.as_os_str().to_owned());
    a
}

/// Quote a file path for use as a filter option value inside a filtergraph (e.g. `subtitles=<here>`).
/// FFmpeg unescapes twice: once for the filtergraph (quotes) and once for the option value
/// (`\` escapes `'`, `:` and `\`). Windows separators become `/` so `C:\x` works.
pub fn escape_filter_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut level1 = String::with_capacity(normalized.len() + 8);
    for c in normalized.chars() {
        if matches!(c, '\'' | ':' | '\\' | '=') {
            level1.push('\\');
        }
        level1.push(c);
    }
    format!("'{}'", level1.replace('\'', r"'\''"))
}
