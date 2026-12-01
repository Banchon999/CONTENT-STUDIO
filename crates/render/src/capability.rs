use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REQUIRED_ENCODERS: &[&str] = &["libx264"];
pub const REQUIRED_FILTERS: &[&str] = &["ass", "loudnorm", "subtitles"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum HwEncoder {
    Nvenc,
    Qsv,
    Amf,
}

impl HwEncoder {
    pub(crate) fn h264(self) -> &'static str {
        match self {
            HwEncoder::Nvenc => "h264_nvenc",
            HwEncoder::Qsv => "h264_qsv",
            HwEncoder::Amf => "h264_amf",
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FfmpegCaps {
    pub version: String,
    pub encoders: BTreeSet<String>,
    pub filters: BTreeSet<String>,
    /// Hardware encoders that actually encoded a test clip on this machine.
    pub hw: Vec<HwEncoder>,
}

#[derive(Debug, thiserror::Error)]
pub enum CapsError {
    #[error("ffmpeg is missing required features: {0:?}")]
    Missing(Vec<String>),
    #[error("could not parse `ffmpeg {listing}` output ({parsed} names); first lines: {sample:?}")]
    Unparsed { listing: String, parsed: usize, sample: Vec<String> },
    #[error("could not run ffmpeg: {0}")]
    Run(#[from] std::io::Error),
}

/// `ACS_FFMPEG`, else `ffmpeg` on PATH.
pub fn locate_ffmpeg() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ACS_FFMPEG") {
        return Some(PathBuf::from(p));
    }
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// `ACS_FFPROBE`, else the ffprobe next to the located ffmpeg, else PATH.
pub fn locate_ffprobe() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ACS_FFPROBE") {
        return Some(PathBuf::from(p));
    }
    let exe = if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" };
    if let Some(sibling) = locate_ffmpeg().and_then(|f| f.parent().map(|d| d.join(exe))) {
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// Names from `ffmpeg -encoders` / `-filters`: the token after the flags column. Listings that have a
/// `------` separator (encoders; filters since FFmpeg 9) are read below it. The flag field is 2+ chars of
/// `.` / letters (FFmpeg 9 shortened filter flags from `T..` to `TS`).
fn parse_listing(text: &str, after_dashes: bool) -> BTreeSet<String> {
    let has_dashes = text.lines().any(|l| l.trim_start().starts_with("------"));
    let mut started = !(after_dashes || has_dashes);
    let mut out = BTreeSet::new();
    for line in text.lines() {
        if (after_dashes || has_dashes) && line.trim_start().starts_with("------") {
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(flags), Some(name)) = (parts.next(), parts.next()) else { continue };
        let is_flag_field = flags.chars().all(|c| c == '.' || c.is_ascii_uppercase()) && flags.len() >= 2;
        if is_flag_field && !name.ends_with(':') && name != "=" {
            out.insert(name.to_string());
        }
    }
    out
}

pub fn parse_encoders(text: &str) -> BTreeSet<String> {
    parse_listing(text, true)
}

pub fn parse_filters(text: &str) -> BTreeSet<String> {
    parse_listing(text, false)
}

pub fn check_required(encoders: &BTreeSet<String>, filters: &BTreeSet<String>) -> Result<(), CapsError> {
    let mut missing: Vec<String> = REQUIRED_ENCODERS
        .iter()
        .filter(|e| !encoders.contains(**e))
        .chain(REQUIRED_FILTERS.iter().filter(|f| !filters.contains(**f)))
        .map(|s| s.to_string())
        .collect();
    missing.sort();
    if missing.is_empty() { Ok(()) } else { Err(CapsError::Missing(missing)) }
}

fn run(ffmpeg: &Path, args: &[&str]) -> Result<String, CapsError> {
    let out = Command::new(ffmpeg).args(args).output()?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn encodes(ffmpeg: &Path, encoder: &str) -> bool {
    Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30", "-t", "1", "-c:v", encoder, "-f", "null", "-"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn probe_capabilities(ffmpeg: &Path) -> Result<FfmpegCaps, CapsError> {
    let version = run(ffmpeg, &["-hide_banner", "-version"])?.lines().next().unwrap_or("").to_string();
    let encoders = parse_encoders(&run(ffmpeg, &["-hide_banner", "-encoders"])?);
    let filters_text = run(ffmpeg, &["-hide_banner", "-filters"])?;
    let filters = parse_filters(&filters_text);
    if filters.len() < 50 {
        return Err(CapsError::Unparsed {
            listing: "-filters".into(),
            parsed: filters.len(),
            sample: filters_text.lines().take(14).map(str::to_string).collect(),
        });
    }
    check_required(&encoders, &filters)?;
    let hw = [HwEncoder::Nvenc, HwEncoder::Qsv, HwEncoder::Amf]
        .into_iter()
        .filter(|h| encoders.contains(h.h264()) && encodes(ffmpeg, h.h264()))
        .collect();
    Ok(FfmpegCaps { version, encoders, filters, hw })
}
