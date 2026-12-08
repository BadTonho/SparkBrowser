//! Spark's own FFmpeg: a small LGPL build downloaded on demand into the data folder (`tools/`).
//! Which build to download comes from a signed manifest (`manifest.rs`), so a new build reaches
//! Spark without a new Spark release. Each installed build keeps the manifest it came from, and the
//! program is checked against its hash when installed and again before its first use in each run.
//! Without it Spark falls back to an `ffmpeg` on `PATH` (common on Linux).
//! Used to join the separate video and audio tracks of a stream, and for download previews.
pub mod install;
pub mod manifest;
pub mod mux;

use manifest::Manifest;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

static TOOLS: OnceLock<PathBuf> = OnceLock::new();
/// The program whose hash matched in this run.
static VERIFIED: crate::sync::Mutex<Option<PathBuf>> = crate::sync::Mutex::new(None);
/// The newest manifest downloaded so far, in the tools folder. Its serial is the lowest Spark accepts.
const LATEST_MANIFEST: &str = "ffmpeg-manifest.json";
/// The manifest an installed build came from, in its folder.
const BUILD_MANIFEST: &str = "manifest.json";

/// Called at start-up with the data folder.
pub fn init(data_directory: &Path) {
    if TOOLS.set(data_directory.join("tools")).is_err() {
        crate::error_log::warn("FFmpeg: the tools folder was set twice; the first one is kept");
    }
}

fn tools_folder() -> Option<&'static PathBuf> {
    TOOLS.get()
}

fn program_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

fn warn(summary: &str, details: &str) {
    crate::error_log::report(crate::error_log::Level::Warning, "ffmpeg", summary, details);
}

/// A manifest whose signature was checked, with its text as signed.
#[derive(Clone)]
pub struct Signed {
    pub manifest: Manifest,
    pub text: String,
}

fn read_signed(path: &Path) -> Option<Signed> {
    let text = fs::read_to_string(path).ok()?;
    match manifest::verify(&text) {
        Ok(manifest) => Some(Signed { manifest, text }),
        Err(error) => {
            warn(
                "FFmpeg: a saved manifest was refused",
                &format!("{}: {error}", path.display()),
            );
            None
        }
    }
}

/// The newest manifest Spark knows: the one built into it or a newer one downloaded since.
pub fn latest_known() -> Option<Signed> {
    let bundled = manifest::bundled().map(|manifest| Signed {
        manifest,
        text: manifest::BUNDLED.to_string(),
    });
    let saved = tools_folder()
        .map(|tools| tools.join(LATEST_MANIFEST))
        .filter(|path| path.is_file())
        .and_then(|path| read_signed(&path));
    match (bundled, saved) {
        (Some(bundled), Some(saved)) if saved.manifest.serial > bundled.manifest.serial => {
            Some(saved)
        }
        (Some(bundled), _) => Some(bundled),
        (None, saved) => saved,
    }
}

/// A build in the tools folder, with the signed manifest it was installed from.
pub struct Installed {
    pub manifest: Manifest,
    pub folder: PathBuf,
    pub program: PathBuf,
}

/// The newest installed build whose manifest is signed. Its program is not checked here.
pub fn installed() -> Option<Installed> {
    let entries = fs::read_dir(tools_folder()?).ok()?;
    let mut newest: Option<Installed> = None;
    for entry in entries.flatten() {
        let folder = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("ffmpeg-") || !folder.is_dir() {
            continue;
        }
        let manifest_path = folder.join(BUILD_MANIFEST);
        if !manifest_path.is_file() {
            continue;
        }
        let Some(signed) = read_signed(&manifest_path) else {
            continue;
        };
        if signed.manifest.folder_name() != name {
            warn(
                "FFmpeg: a build is in a folder that does not match its manifest",
                &name,
            );
            continue;
        }
        if newest
            .as_ref()
            .is_none_or(|newest| signed.manifest.serial > newest.manifest.serial)
        {
            newest = Some(Installed {
                program: folder.join(program_name()),
                manifest: signed.manifest,
                folder,
            });
        }
    }
    newest
}

/// Spark's own FFmpeg, when it is installed and unchanged. Reads the whole program the first time
/// in a run, so call it off the interface thread.
pub fn program() -> Option<PathBuf> {
    let installed = installed()?;
    let asset = installed.manifest.asset()?;
    let path = installed.program;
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
            warn(
                "Spark's FFmpeg was changed on disk and is not used; it can be downloaded again",
                &path.to_string_lossy(),
            );
            None
        }
        Err(error) => {
            warn("Spark's FFmpeg could not be read to check it", &error);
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
    /// The installed version, otherwise the one that would be downloaded.
    pub version: String,
    /// Size of the download, in bytes.
    pub download_bytes: u64,
}

/// Reads the program like `program`: call it off the interface thread.
pub fn status() -> Status {
    let latest = latest_known();
    let asset = latest.as_ref().and_then(|latest| latest.manifest.asset());
    let installed = program().is_some();
    let installed_version = installed
        .then(|| self::installed().map(|build| build.manifest.version))
        .flatten();
    let system = !installed && super::system::find("ffmpeg", &std::env::temp_dir()).is_some();
    Status {
        available: asset.is_some(),
        installed,
        system,
        ready: installed || system,
        installing: install::busy(),
        version: installed_version
            .or_else(|| {
                latest
                    .as_ref()
                    .map(|latest| latest.manifest.version.clone())
            })
            .unwrap_or_default(),
        download_bytes: asset.map_or(0, |asset| asset.bytes),
    }
}
