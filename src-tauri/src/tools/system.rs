//! Programs on `PATH` that Spark may run (Poppler's `pdftoppm`, a system FFmpeg).
use std::{
    env,
    path::{Path, PathBuf},
};

/// The first `name` on `PATH` that is an absolute, local executable outside `root` (where downloads
/// land), the temporary folder, the default downloads folder and the current directory, so a file a
/// page saved can never be run in its place.
pub fn find(name: &str, root: &Path) -> Option<PathBuf> {
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let root = root.canonicalize().ok()?;
    let default_downloads = dirs::download_dir().and_then(|dir| dir.canonicalize().ok());
    let temp = env::temp_dir().canonicalize().ok()?;
    let current = env::current_dir()
        .ok()
        .and_then(|dir| dir.canonicalize().ok());
    let allowed = |path: &Path| {
        !under(path, &root)
            && !under(path, &temp)
            && !default_downloads
                .as_ref()
                .is_some_and(|dir| under(path, dir))
    };
    let search = env::var_os("PATH")?;
    env::split_paths(&search)
        .filter(|dir| dir.is_absolute())
        .filter_map(|dir| dir.canonicalize().ok())
        .filter(|dir| allowed(dir) && current.as_ref() != Some(dir))
        .filter_map(|dir| dir.join(&executable).canonicalize().ok())
        .find(|binary| allowed(binary) && binary.is_file() && local_executable(binary))
}

fn under(path: &Path, directory: &Path) -> bool {
    #[cfg(windows)]
    {
        path.components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .zip(
                directory
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().to_lowercase()),
            )
            .all(|(path, directory)| path == directory)
            && path.components().count() >= directory.components().count()
    }
    #[cfg(not(windows))]
    path.starts_with(directory)
}

#[cfg(windows)]
fn local_executable(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    ) && path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

#[cfg(target_os = "linux")]
fn local_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
}
