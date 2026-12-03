//! Tauri commands for querying and requesting default-browser registration.
//!
//! Runs OS registry / `xdg-settings` operations off the interface thread via `spawn_blocking`.

use crate::default_browser::{self, DefaultBrowserStatus};
use crate::error_log::{self, Level};
use tauri::AppHandle;

#[tauri::command]
pub async fn get_default_browser_status(app: AppHandle) -> Result<DefaultBrowserStatus, String> {
    tauri::async_runtime::spawn_blocking(move || default_browser::status(&app))
        .await
        .map_err(|error| {
            error_log::report(
                Level::Error,
                "default-browser",
                "Checking default browser status stopped unexpectedly",
                &error.to_string(),
            );
            "default_browser.status_failed".to_string()
        })
}

#[tauri::command]
pub async fn set_default_browser(app: AppHandle) -> Result<DefaultBrowserStatus, String> {
    tauri::async_runtime::spawn_blocking(move || default_browser::request_default(&app))
        .await
        .map_err(|error| {
            error_log::report(
                Level::Error,
                "default-browser",
                "Setting Spark as the default browser stopped unexpectedly",
                &error.to_string(),
            );
            "default_browser.set_failed".to_string()
        })?
}
