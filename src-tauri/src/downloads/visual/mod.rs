//! Presentation-only reads of registered downloads. No caller-supplied filesystem paths.
#[cfg(any(windows, target_os = "linux"))]
mod extra;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
use windows as platform;

use super::{files, manager::DownloadManager};
use crate::database::downloads_repo;
#[cfg(any(windows, target_os = "linux"))]
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    path::Path,
    sync::{Arc, OnceLock},
};
use tauri::{AppHandle, Manager};

#[cfg(any(windows, target_os = "linux", test))]
const MAX_FILE: u64 = 16 * 1024 * 1024;
#[cfg(any(windows, target_os = "linux", test))]
const MAX_PIXELS: u64 = 16_000_000;
#[cfg(any(windows, target_os = "linux", test))]
const THUMBNAIL_SIDE: u32 = 96;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VisualSource {
    Task { id: String },
    History { id: i64 },
}
#[derive(Default, Serialize)]
pub struct DownloadVisual {
    size_bytes: Option<u64>,
    thumbnail_png: Option<String>,
}

pub async fn get(app: AppHandle, source: VisualSource) -> Result<DownloadVisual, String> {
    let target = match source {
        VisualSource::Task { id } => {
            if id.is_empty() || id.len() > 128 {
                return Err("downloads.not_found".into());
            }
            let record = app.state::<DownloadManager>().record(&id)?;
            if record.task.status != "Completed" || !record.published {
                return Ok(DownloadVisual::default());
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
    let Some(target) = target else {
        return Ok(DownloadVisual::default());
    };
    let root = files::directory(&app)?;
    static WORK: OnceLock<Arc<tokio::sync::Semaphore>> = OnceLock::new();
    let permit = WORK
        .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(2)))
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| "downloads.error")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        inspect(&root, Path::new(&target))
    })
    .await
    .map_err(|_| "downloads.error".into())
}

fn owned_file(root: &Path, path: &Path) -> Option<File> {
    let root = root.canonicalize().ok()?;
    // Published downloads are direct children, never partials or arbitrary descendants.
    if path.parent()?.canonicalize().ok()? != root {
        return None;
    }
    #[cfg(target_os = "linux")]
    let file = linux::open_child(&root, path.file_name()?).ok()?;
    #[cfg(not(target_os = "linux"))]
    let file = {
        let metadata = std::fs::symlink_metadata(path).ok()?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return None;
        }
        File::open(path).ok()?
    };
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    #[cfg(windows)]
    if windows::final_path(&file)?.parent()? != root {
        return None;
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    if path.canonicalize().ok()?.parent()? != root {
        return None;
    }
    Some(file)
}

fn inspect(root: &Path, path: &Path) -> DownloadVisual {
    let Some(file) = owned_file(root, path) else {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "downloads",
            "Download preview could not open a published file",
            "Download visual file validation",
        );
        return DownloadVisual::default();
    };
    let Some(size) = file.metadata().ok().map(|m| m.len()) else {
        crate::error_log::warn("Download preview could not read file metadata");
        return DownloadVisual::default();
    };
    #[cfg(any(windows, target_os = "linux"))]
    let thumbnail_png = match read_thumbnail(file, size, root, path) {
        Ok(png) => png.map(|png| format!("data:image/png;base64,{}", STANDARD.encode(png))),
        Err(context) => {
            crate::error_log::warn(context);
            None
        }
    };
    #[cfg(not(any(windows, target_os = "linux")))]
    let thumbnail_png = None;
    DownloadVisual {
        size_bytes: Some(size),
        thumbnail_png,
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn read_thumbnail(mut file: File, size: u64, root: &Path, path: &Path) -> extra::Preview {
    use std::io::{Read, Seek};
    let mut header = [0; 12];
    let read = size.min(header.len() as u64) as usize;
    file.read_exact(&mut header[..read])
        .map_err(|_| "Download preview could not read the file header")?;
    let header = &header[..read];
    file.rewind()
        .map_err(|_| "Download preview could not rewind the file")?;
    if platform::supported_header(header) {
        if size > MAX_FILE {
            return Ok(None);
        }
        let bytes = extra::read_bounded(file, MAX_FILE)?;
        return platform::thumbnail(&bytes)
            .map(Some)
            .ok_or("Download preview could not decode the image");
    }
    extra::thumbnail(file, size, root, path, header)
}

#[cfg(any(windows, target_os = "linux", test))]
fn thumbnail_size(width: u32, height: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let longest = width.max(height).max(THUMBNAIL_SIDE);
    Some((
        (u64::from(width) * u64::from(THUMBNAIL_SIDE) / u64::from(longest)).max(1) as u32,
        (u64::from(height) * u64::from(THUMBNAIL_SIDE) / u64::from(longest)).max(1) as u32,
    ))
}
