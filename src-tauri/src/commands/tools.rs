//! Spark's own FFmpeg, downloaded on demand (`crate::tools::ffmpeg`).
use crate::tools::ffmpeg::{self, Status};
use tauri::AppHandle;

async fn current_status() -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(ffmpeg::status)
        .await
        .map_err(|error| {
            crate::error_log::report(
                crate::error_log::Level::Error,
                "ffmpeg",
                "Reading the FFmpeg status stopped unexpectedly",
                &error.to_string(),
            );
            "ffmpeg.unavailable".to_string()
        })
}

#[tauri::command]
pub async fn get_ffmpeg_status() -> Result<Status, String> {
    current_status().await
}

/// Downloads and installs FFmpeg; progress arrives as `ffmpeg-install-progress` events.
#[tauri::command]
pub async fn install_ffmpeg(app: AppHandle) -> Result<Status, String> {
    ffmpeg::install::install(&app).await?;
    current_status().await
}

#[tauri::command]
pub async fn remove_ffmpeg() -> Result<Status, String> {
    ffmpeg::install::remove().await?;
    current_status().await
}
