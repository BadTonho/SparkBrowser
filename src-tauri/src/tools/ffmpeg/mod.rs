//! Spark's own FFmpeg: a small LGPL build downloaded on demand into the data folder (`tools/`),
//! checked against the hash in `release.rs` when installed and again before its first use in each
//! run. Without it Spark falls back to an `ffmpeg` on `PATH` (common on Linux).
//! Used to join the separate video and audio tracks of a stream, and for download previews.
pub mod install;
pub mod mux;
pub mod release;

use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

static TOOLS: OnceLock<PathBuf> = OnceLock::new();
/// The program whose hash matched in this run.
static VERIFIED: crate::sync::Mutex<Option<PathBuf>> = crate::sync::Mutex::new(None);

/// Called at start-up with the data folder.
pub fn init(data_directory: &Path) {
    if TOOLS.set(data_directory.join("tools")).is_err() {
        crate::error_log::warn("FFmpeg: the tools folder was set twice; the first one is kept");
    }
}

fn tools_folder() -> Option<&'static PathBuf> {
    TOOLS.get()
}

/// The folder of the current build, named after it so an update never mixes two builds.
fn folder() -> Option<PathBuf> {
    tools_folder()
        .map(|tools| tools.join(format!("ffmpeg-{}-{}", release::VERSION, release::BUILD)))
}

fn program_path() -> Option<PathBuf> {
    folder().map(|folder| {
        folder.join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        })
    })
}

/// Spark's own FFmpeg, when it is installed and unchanged. Reads the whole program the first time
/// in a run, so call it off the interface thread.
pub fn program() -> Option<PathBuf> {
    let asset = release::asset()?;
    let path = program_path()?;
    let mut verified = crate::error_log::lock(&VERIFIED);
    if !path.is_file() {
        *verified = None;
        return None;
    }
    if verified.as_ref() == Some(&path) {
        return Some(path);
    }
    match install::file_sha256(&path) {
        Ok(hash) if hash == asset.program_sha256 => {
            *verified = Some(path.clone());
            Some(path)
        }
        Ok(_) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "ffmpeg",
                "Spark's FFmpeg was changed on disk and is not used; it can be downloaded again",
                &path.to_string_lossy(),
            );
            None
        }
        Err(error) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "ffmpeg",
                "Spark's FFmpeg could not be read to check it",
                &error,
            );
            None
        }
    }
}

/// The FFmpeg to run: Spark's own, otherwise one on `PATH` outside `downloads` (where pages save files).
pub fn find(downloads: &Path) -> Option<PathBuf> {
    program().or_else(|| super::system::find("ffmpeg", downloads))
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// A build exists for this system and can be downloaded.
    pub available: bool,
    /// Spark's own copy is installed and unchanged.
    pub installed: bool,
    /// An `ffmpeg` on `PATH` can be used instead.
    pub system: bool,
    /// Something can join tracks now: `installed || system`.
    pub ready: bool,
    pub installing: bool,
    pub version: &'static str,
    /// Size of the download, in bytes.
    pub download_bytes: u64,
}

/// Reads the program like `program`: call it off the interface thread.
pub fn status() -> Status {
    let asset = release::asset();
    let installed = program().is_some();
    let system = !installed && super::system::find("ffmpeg", &std::env::temp_dir()).is_some();
    Status {
        available: asset.is_some(),
        installed,
        system,
        ready: installed || system,
        installing: install::busy(),
        version: release::VERSION,
        download_bytes: asset.map_or(0, |asset| asset.compressed_bytes),
    }
}
