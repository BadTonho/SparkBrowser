use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub fn extensions_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app_data_dir: {}", e))?;
    let ext_dir = app_data.join("extensions");
    if !ext_dir.exists() {
        fs::create_dir_all(&ext_dir)
            .map_err(|e| format!("Failed to create extensions directory: {}", e))?;
    }
    Ok(ext_dir)
}

/// Deepest folder nesting copied; a link that points back up would otherwise never end.
const MAX_DEPTH: usize = 32;

/// Copies folder `src` into `dst`. Links are followed, as Chrome does when it loads an unpacked
/// extension, so a linked file or folder is copied as what it points to.
pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    copy_dir_at(src, dst, 0)
}

fn copy_dir_at(src: &Path, dst: &Path, depth: usize) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!(
            "The extension folder is nested too deeply (a link may point to a folder above it): {}",
            src.display()
        ));
    }
    if !dst.exists() {
        fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
    }
    for entry in fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        // `metadata` follows links, where `DirEntry::file_type` would describe the link itself.
        let target = fs::metadata(&src_path).map_err(|e| format!("{}: {e}", src_path.display()))?;
        if target.is_dir() {
            copy_dir_at(&src_path, &dst_path, depth + 1)?;
        } else {
            fs::copy(&src_path, &dst_path).map_err(|e| format!("{}: {e}", src_path.display()))?;
        }
    }
    Ok(())
}

/// Prefixes of the working folders `replace_dir` leaves in managed storage while it runs; none of
/// them can be mistaken for an installed extension (store ids and `local-` folders never start so).
const STAGING_PREFIX: &str = ".staging-";
const PREVIOUS_PREFIX: &str = ".previous-";

fn unique(prefix: &str) -> String {
    let mut bytes = [0u8; 8];
    crate::error_log::ignored(getrandom::fill(&mut bytes));
    format!(
        "{prefix}{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

/// Copies `source` into a new working folder inside managed storage `base`, ready for
/// `replace_dir`.
pub fn stage(base: &Path, source: &Path) -> Result<PathBuf, String> {
    let staging = base.join(unique(STAGING_PREFIX));
    if let Err(error) = copy_dir_all(source, &staging) {
        crate::error_log::ignored(fs::remove_dir_all(&staging));
        return Err(format!("Could not copy the extension: {error}"));
    }
    Ok(staging)
}

/// Puts the staged folder in place of `target`, keeping the installed copy until the new one is in:
/// the old folder is renamed aside, the new one renamed in, and the old one deleted. If the engine
/// holds the old folder so it cannot be renamed, its contents are replaced in place instead. On a
/// failure before the new copy is in, the old one is put back.
pub fn replace_dir(staging: &Path, target: &Path) -> Result<(), String> {
    if !target.exists() {
        return fs::rename(staging, target)
            .map_err(|e| format!("Could not install the extension folder: {e}"));
    }
    let base = target
        .parent()
        .ok_or("The extension folder has no parent")?;
    let previous = base.join(unique(PREVIOUS_PREFIX));
    if fs::rename(target, &previous).is_ok() {
        if let Err(error) = fs::rename(staging, target) {
            crate::error_log::ignored(fs::rename(&previous, target));
            return Err(format!(
                "Could not install the new extension folder: {error}"
            ));
        }
        if let Err(error) = fs::remove_dir_all(&previous) {
            crate::error_log::report(
                crate::error_log::Level::Info,
                "extensions",
                "The previous copy of an updated extension is removed later",
                &format!("{}: {error}", previous.display()),
            );
        }
        return Ok(());
    }
    // In use: replace what is inside instead.
    for entry in fs::read_dir(target).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        removed.map_err(|e| format!("Could not replace {}: {e}", path.display()))?;
    }
    copy_dir_all(staging, target)?;
    fs::remove_dir_all(staging).map_err(|e| e.to_string())
}

/// Removes working folders an interrupted install or update left in managed storage.
pub fn clean_leftovers(base: &Path) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(STAGING_PREFIX) || name.starts_with(PREVIOUS_PREFIX) {
            if let Err(error) = fs::remove_dir_all(entry.path()) {
                crate::error_log::report(
                    crate::error_log::Level::Info,
                    "extensions",
                    "A leftover extension work folder could not be removed yet",
                    &format!("{name}: {error}"),
                );
            }
        }
    }
}

/// Removes extension folders in managed storage `base` that no installed extension uses: those
/// whose removal failed because the engine still held their files. `kept` are the paths of the
/// installed extensions. Returns the names of the folders that could not be removed yet.
pub fn remove_orphans(base: &Path, kept: &[String]) -> Vec<String> {
    let kept: Vec<_> = kept
        .iter()
        .filter_map(|path| Path::new(path).file_name().map(|name| name.to_os_string()))
        .collect();
    let Ok(entries) = fs::read_dir(base) else {
        return Vec::new();
    };
    let mut left = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy().to_string();
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !is_dir
            || kept.contains(&name)
            || text.starts_with(STAGING_PREFIX)
            || text.starts_with(PREVIOUS_PREFIX)
        {
            continue;
        }
        match fs::remove_dir_all(entry.path()) {
            Ok(()) => crate::error_log::report(
                crate::error_log::Level::Info,
                "extensions",
                "The folder of an extension removed earlier was deleted",
                &text,
            ),
            Err(error) => {
                crate::error_log::report(
                    crate::error_log::Level::Info,
                    "extensions",
                    "The folder of a removed extension could not be deleted yet",
                    &format!("{text}: {error}"),
                );
                left.push(text);
            }
        }
    }
    left
}

pub fn remove_extension_dir(app: &AppHandle, target: &Path) -> Result<(), String> {
    remove_managed_directory(&extensions_dir(app)?, target)
}

fn remove_managed_directory(base: &Path, target: &Path) -> Result<(), String> {
    let base = base.canonicalize().map_err(|e| e.to_string())?;
    if !target.exists() {
        return Ok(());
    }
    let resolved = target.canonicalize().map_err(|e| e.to_string())?;
    if resolved.parent() != Some(base.as_path()) {
        return Err("Extension directory is outside managed storage".into());
    }
    fs::remove_dir_all(resolved).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_an_installed_folder_keeps_it_until_the_new_one_is_in() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("extensions");
        let target = base.join("abc");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("old.js"), b"old").unwrap();
        let source = root.path().join("new");
        fs::create_dir_all(source.join("sub")).unwrap();
        fs::write(source.join("sub").join("new.js"), b"new").unwrap();

        let staging = stage(&base, &source).unwrap();
        replace_dir(&staging, &target).unwrap();
        assert!(!target.join("old.js").exists());
        assert_eq!(fs::read(target.join("sub").join("new.js")).unwrap(), b"new");
        assert!(!staging.exists());
        // Only the installed folder is left: no staging or previous copy.
        assert_eq!(fs::read_dir(&base).unwrap().count(), 1);

        // A folder that does not exist yet is simply put in place.
        let fresh = base.join("fresh");
        replace_dir(&stage(&base, &source).unwrap(), &fresh).unwrap();
        assert!(fresh.join("sub").join("new.js").exists());

        fs::create_dir_all(base.join(".staging-left")).unwrap();
        fs::create_dir_all(base.join(".previous-left")).unwrap();
        clean_leftovers(&base);
        let mut left: Vec<_> = fs::read_dir(&base)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        assert_eq!(left, vec!["abc", "fresh"]);
    }

    /// Links `link` to folder `to`: a symbolic link, or on Windows without the right to make one
    /// (developer mode or administrator) a junction, which needs no right.
    fn link_dir(to: &Path, link: &Path) -> std::io::Result<()> {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(to, link);
        #[cfg(windows)]
        {
            let Err(reason) = std::os::windows::fs::symlink_dir(to, link) else {
                return Ok(());
            };
            let result = std::process::Command::new("cmd")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(link)
                .arg(to)
                .output()?;
            if !result.status.success() {
                return Err(std::io::Error::other(format!(
                    "symlink: {reason}, junction: {} {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                )));
            }
            Ok(())
        }
    }

    // Exercise both invariants even on hosts where creating a real junction is denied.
    #[test]
    fn copies_nested_files_and_limits_deep_trees() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let mut nested = source.join("shared");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("lib.js"), b"lib").unwrap();
        let copy = root.path().join("copy");
        copy_dir_all(&source, &copy).unwrap();
        assert_eq!(fs::read(copy.join("shared/lib.js")).unwrap(), b"lib");
        for _ in 0..MAX_DEPTH {
            nested.push("d");
        }
        fs::create_dir_all(nested).unwrap();
        assert!(copy_dir_all(&source, &root.path().join("deep"))
            .unwrap_err()
            .contains("nested too deeply"));
    }

    #[test]
    fn linked_folders_are_copied_as_what_they_point_to() {
        let root = tempfile::tempdir().unwrap();
        let shared = root.path().join("shared");
        fs::create_dir_all(&shared).unwrap();
        fs::write(shared.join("lib.js"), b"lib").unwrap();
        let source = root.path().join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("manifest.json"), b"{}").unwrap();
        link_dir(&shared, &source.join("shared")).expect("create shared directory link");
        let copy = root.path().join("copy");
        copy_dir_all(&source, &copy).unwrap();
        assert_eq!(
            fs::read(copy.join("shared").join("lib.js")).unwrap(),
            b"lib"
        );
        assert!(!fs::symlink_metadata(copy.join("shared"))
            .unwrap()
            .file_type()
            .is_symlink());

        // A link to a folder above it is refused instead of copying forever.
        link_dir(&source, &source.join("loop")).expect("create loop link");
        assert!(copy_dir_all(&source, &root.path().join("again"))
            .unwrap_err()
            .contains("nested too deeply"));
    }

    #[test]
    fn folders_no_installed_extension_uses_are_removed() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("extensions");
        for name in ["kept", "orphan", ".staging-x"] {
            fs::create_dir_all(base.join(name)).unwrap();
        }
        fs::write(base.join("note.txt"), b"not a folder").unwrap();
        let kept = vec![base.join("kept").to_string_lossy().to_string()];
        assert!(remove_orphans(&base, &kept).is_empty());
        let mut left: Vec<_> = fs::read_dir(&base)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        // Work folders are left to `clean_leftovers`, files are never touched.
        assert_eq!(left, vec![".staging-x", "kept", "note.txt"]);
    }

    #[test]
    fn removes_the_recorded_directory_but_refuses_paths_outside_storage() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("extensions");
        let installed = base.join("copied-folder");
        let outside = root.path().join("outside");
        fs::create_dir_all(&installed).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(installed.join("manifest.json"), b"{}").unwrap();
        assert!(remove_managed_directory(&base, &outside).is_err());
        assert!(outside.exists());
        remove_managed_directory(&base, &installed).unwrap();
        assert!(!installed.exists());
        assert!(base.exists());
    }
}
