//! The optional Lumen engine, downloaded from its own GitHub releases into the data folder
//! (`tools/lumen-<version>`), so a new engine reaches Spark without a new Spark release.
//!
//! Each build keeps the signed file it came from, and its files are compared with it before their
//! first use in each run. The previous build stays installed, for when a new one does not start.
pub mod bundle;
pub mod install;
pub mod releases;

use bundle::{Version, FILES};
use releases::Channel;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

static TOOLS: OnceLock<PathBuf> = OnceLock::new();
/// The build whose files matched in this run.
static VERIFIED: crate::sync::Mutex<Option<PathBuf>> = crate::sync::Mutex::new(None);
const FOLDER_PREFIX: &str = "lumen-";
const SIGNED_FILE: &str = "update.lup";
/// Holds the version that could not be used, so it is not downloaded again by itself.
const REFUSED: &str = "lumen-refused.txt";

/// Called at start-up with the data folder.
pub fn init(data_directory: &Path) {
    if TOOLS.set(data_directory.join("tools")).is_err() {
        crate::error_log::warn("Lumen: the tools folder was set twice; the first one is kept");
    }
}

fn tools_folder() -> Option<&'static PathBuf> {
    TOOLS.get()
}

#[derive(Clone, Debug)]
pub struct Build {
    /// None for the folder a developer chose.
    pub version: Option<Version>,
    folder: PathBuf,
}

impl Build {
    pub fn program(&self) -> PathBuf {
        let packaged = self.folder.join(FILES[0]);
        if self.version.is_some() || packaged.is_file() {
            return packaged;
        }
        // The name Cargo gives it in Lumen's target folder.
        self.folder
            .join(format!("LumenRuntime{}", std::env::consts::EXE_SUFFIX))
    }
}

/// Development builds can run a local Lumen: `SPARK_LUMEN_RUNTIME=<lumen>/target/release`.
fn developer_build() -> Option<Build> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("SPARK_LUMEN_RUNTIME").map(|folder| Build {
        version: None,
        folder: folder.into(),
    })
}

/// Usable build folders, newest first, without the refused version. Their files are not checked here.
fn builds_in(tools: &Path) -> Vec<(Version, PathBuf)> {
    let refused = refused_in(tools);
    let mut builds = folders_in(tools);
    builds.retain(|(version, _)| Some(*version) != refused);
    builds
}

/// Every build folder, newest first.
fn folders_in(tools: &Path) -> Vec<(Version, PathBuf)> {
    let Ok(entries) = fs::read_dir(tools) else {
        return Vec::new();
    };
    let mut builds: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let version = Version::parse(name.to_str()?.strip_prefix(FOLDER_PREFIX)?)?;
            entry.path().is_dir().then(|| (version, entry.path()))
        })
        .collect();
    builds.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    builds
}

fn refused_in(tools: &Path) -> Option<Version> {
    Version::parse(fs::read_to_string(tools.join(REFUSED)).ok()?.trim())
}

/// Compares every file of a build with its signed original.
fn check(version: Version, folder: &Path) -> Result<(), String> {
    let bytes = fs::read(folder.join(SIGNED_FILE)).map_err(|e| e.to_string())?;
    let signed = bundle::open(&bytes)?;
    if signed.version != version {
        return Err(format!("it holds version {}", signed.version));
    }
    for (name, expected) in FILES.iter().zip(signed.files) {
        if fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"))? != expected {
            return Err(format!("{name} was changed on disk"));
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn check_for_test(build: &Build) -> Result<(), String> {
    check(build.version.ok_or("no version")?, &build.folder)
}

/// The newest usable build. Reads its files the first time in a run: call it off the interface thread.
pub fn current() -> Option<Build> {
    if let Some(build) = developer_build() {
        return Some(build);
    }
    let mut verified = crate::error_log::lock(&VERIFIED);
    for (version, folder) in builds_in(tools_folder()?) {
        if verified.as_ref() != Some(&folder) {
            if let Err(error) = check(version, &folder) {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "lumen",
                    "A Lumen build is not used because it does not match its signed original",
                    &format!("{version}: {error}"),
                );
                continue;
            }
            *verified = Some(folder.clone());
        }
        return Some(Build {
            version: Some(version),
            folder,
        });
    }
    None
}

/// Gives up on a build that does not start, if an earlier one can take its place.
pub fn fall_back_from(build: &Build, reason: &str) -> Option<Build> {
    let (tools, version) = (tools_folder()?, build.version?);
    if !builds_in(tools).iter().any(|(other, _)| *other < version) {
        return None;
    }
    refuse(tools, version, reason);
    current()
}

fn refuse(tools: &Path, version: Version, reason: &str) {
    crate::error_log::report(
        crate::error_log::Level::Warning,
        "lumen",
        "A Lumen version cannot be used; Spark waits for the next one",
        &format!("{version}: {reason}"),
    );
    crate::error_log::ignored(fs::write(tools.join(REFUSED), version.to_string()));
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// Lumen is published for this system.
    pub available: bool,
    pub channel: Channel,
    /// The version in use. Empty when nothing is installed.
    pub version: String,
    pub installed: bool,
    pub installing: bool,
}

/// Reads files like `current`: call it off the interface thread.
pub fn status(channel: Channel) -> Status {
    let build = current();
    Status {
        available: releases::ASSET.is_some(),
        channel,
        version: build
            .as_ref()
            .and_then(|build| build.version)
            .map(|version| version.to_string())
            .unwrap_or_default(),
        installed: build.is_some(),
        installing: install::busy(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_are_ordered_by_version_and_the_refused_one_is_skipped() {
        let tools = tempfile::tempdir().unwrap();
        for name in [
            "lumen-0.9.0",
            "lumen-0.10.0",
            "lumen-0.11.0",
            "lumen-x",
            "ffmpeg-9.1-1",
        ] {
            fs::create_dir(tools.path().join(name)).unwrap();
        }
        refuse(tools.path(), Version(0, 11, 0), "test");
        let versions: Vec<_> = builds_in(tools.path())
            .into_iter()
            .map(|(version, _)| version)
            .collect();
        assert_eq!(versions, [Version(0, 10, 0), Version(0, 9, 0)]);
        assert!(check(versions[0], &tools.path().join("lumen-0.10.0")).is_err());
    }
}
