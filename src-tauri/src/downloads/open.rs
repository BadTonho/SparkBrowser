//! Opens a completed download or reveals it in the system file manager.
//! Paths are always resolved from registered download records — never from caller input.
use super::{manager::DownloadManager, visual::VisualSource};
use crate::database::downloads_repo;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

async fn resolve_path(app: &AppHandle, source: VisualSource) -> Result<PathBuf, String> {
    let target = match source {
        VisualSource::Task { id } => {
            if id.is_empty() || id.len() > 128 {
                return Err("downloads.not_found".into());
            }
            let record = app.state::<DownloadManager>().record(&id)?;
            if record.task.status != "Completed" || !record.published {
                return Err("downloads.not_found".into());
            }
            record.task.save_path
        }
        VisualSource::History { id } => {
            if id <= 0 {
                return Err("downloads.not_found".into());
            }
            Some(
                crate::database::executor::read(app.clone(), move |conn| {
                    downloads_repo::find_path(conn, id)?.ok_or("downloads.not_found".into())
                })
                .await?,
            )
        }
    };
    let path = target
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| "downloads.not_found".to_string())?;
    Ok(path)
}

pub async fn open(app: AppHandle, source: VisualSource) -> Result<(), String> {
    let path = resolve_path(&app, source).await?;
    tauri::async_runtime::spawn_blocking(move || open_file_blocking(&path))
        .await
        .map_err(|_| "downloads.open_failed".to_string())?
}

pub async fn reveal(app: AppHandle, source: VisualSource) -> Result<(), String> {
    let path = resolve_path(&app, source).await?;
    tauri::async_runtime::spawn_blocking(move || reveal_file_blocking(&path))
        .await
        .map_err(|_| "downloads.open_failed".to_string())?
}

fn validate_regular_file(path: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| "downloads.file_missing".to_string())?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err("downloads.file_missing".into());
    }
    Ok(())
}

#[cfg(windows)]
fn open_file_blocking(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    validate_regular_file(path)?;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (result.0 as isize) <= 32 {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "downloads",
            "opening downloaded file failed",
            &format!(
                "downloads::open failed to open {}: ShellExecuteW returned {}",
                path.display(),
                result.0 as isize
            ),
        );
        return Err("downloads.open_failed".into());
    }
    Ok(())
}

#[cfg(windows)]
fn reveal_file_blocking(path: &Path) -> Result<(), String> {
    use std::ffi::OsString;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("explorer.exe");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if validate_regular_file(path).is_ok() {
        let mut arg = OsString::from("/select,");
        arg.push(path.as_os_str());
        cmd.arg(arg);
    } else if let Some(parent) = path.parent().filter(|dir| dir.is_dir()) {
        cmd.arg(parent);
    } else {
        return Err("downloads.file_missing".into());
    }
    cmd.spawn().map(|_| ()).map_err(|error| {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "downloads",
            "opening download location failed",
            &format!(
                "downloads::reveal failed to open Explorer for {}: {error}",
                path.display()
            ),
        );
        "downloads.open_failed".to_string()
    })
}

#[cfg(target_os = "linux")]
fn open_file_blocking(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    validate_regular_file(path)?;
    Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            crate::error_log::report(
                crate::error_log::Level::Error,
                "downloads",
                "opening downloaded file failed",
                &format!(
                    "downloads::open failed to run xdg-open for {}: {error}",
                    path.display()
                ),
            );
            "downloads.open_failed".to_string()
        })
}

#[cfg(target_os = "linux")]
fn reveal_file_blocking(path: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let parent = path
        .parent()
        .filter(|dir| dir.is_dir())
        .ok_or_else(|| "downloads.file_missing".to_string())?;
    Command::new("xdg-open")
        .arg(parent)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| {
            crate::error_log::report(
                crate::error_log::Level::Error,
                "downloads",
                "opening download location failed",
                &format!(
                    "downloads::reveal failed to run xdg-open for {}: {error}",
                    parent.display()
                ),
            );
            "downloads.open_failed".to_string()
        })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn open_file_blocking(_path: &Path) -> Result<(), String> {
    Err("downloads.open_failed".into())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn reveal_file_blocking(_path: &Path) -> Result<(), String> {
    Err("downloads.open_failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_rejected_before_opening() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.bin");
        assert_eq!(
            validate_regular_file(&missing).unwrap_err(),
            "downloads.file_missing"
        );
    }

    #[test]
    fn existing_regular_file_passes_validation() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample.txt");
        std::fs::write(&file, b"ok").unwrap();
        assert!(validate_regular_file(&file).is_ok());
    }
}
