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

pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    if !dst.exists() {
        fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    }
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let entry_type = entry.file_type().map_err(|e| e.to_string())?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if entry_type.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path).map_err(|e| e.to_string())?;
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
