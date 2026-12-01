//! Where the app keeps its per-machine files. Project packages live wherever the user puts them;
//! `projects_root` is only the default location for new ones.
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub projects_root: PathBuf,
}

impl AppPaths {
    /// Layout under one root (tests, portable mode): data/, cache/, logs/, Projects/.
    pub fn under(root: &Path) -> AppPaths {
        AppPaths {
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            logs_dir: root.join("logs"),
            projects_root: root.join("Projects"),
        }
    }

    /// The installed app's layout. `cache_base` may be the same folder as `data_local` (it is on
    /// Windows), so the cache always gets its own `cache/` subfolder: the WebView may read the cache
    /// (thumbnails) but must never reach app.db or the logs.
    pub fn platform(data_local: &Path, cache_base: &Path, documents: &Path) -> AppPaths {
        AppPaths {
            data_dir: data_local.join("data"),
            cache_dir: cache_base.join("cache"),
            logs_dir: data_local.join("logs"),
            projects_root: documents.join("AI Content Studio"),
        }
    }

    pub fn ensure(&self) -> io::Result<()> {
        for d in [&self.data_dir, &self.cache_dir, &self.logs_dir, &self.projects_root] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }

    pub fn app_db(&self) -> PathBuf {
        self.data_dir.join("app.db")
    }

    /// Per-machine cache for one project (thumbnails, proxies, waveforms) — never synced or packed.
    pub fn project_cache(&self, project_id: &str) -> PathBuf {
        self.cache_dir.join(project_id)
    }
}
