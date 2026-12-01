use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use timeline::TICKS_PER_SECOND;

use crate::{AssetError, AssetRecord, MediaKind};

/// A 320 px wide JPEG of the frame at 10 % of the clip (or the picture itself) at
/// `out_dir/<asset_id>.jpg`. Thumbnails live in the machine cache, never in the project.
pub fn thumbnail(ffmpeg: &Path, asset: &AssetRecord, out_dir: &Path) -> Result<PathBuf, AssetError> {
    if asset.media.kind == MediaKind::Audio {
        return Err(AssetError::NotMedia { file: asset.path.clone(), reason: "audio has no picture".into() });
    }
    fs::create_dir_all(out_dir)?;
    let out = out_dir.join(format!("{}.jpg", asset.id));
    let tmp = out_dir.join(format!("{}.tmp.jpg", asset.id));
    let mut cmd = crate::quiet(Command::new(ffmpeg));
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    if let Some(d) = asset.media.duration_ticks {
        cmd.args(["-ss", &format!("{:.3}", d as f64 * 0.1 / TICKS_PER_SECOND as f64)]);
    }
    let st = cmd
        .arg("-i")
        .arg(&asset.path)
        .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "4", "-f", "image2"])
        .arg(&tmp)
        .output()?;
    if !st.status.success() || !tmp.is_file() {
        let _ = fs::remove_file(&tmp);
        return Err(AssetError::NotMedia { file: asset.path.clone(), reason: String::from_utf8_lossy(&st.stderr).trim().to_string() });
    }
    fs::rename(&tmp, &out)?;
    Ok(out)
}
