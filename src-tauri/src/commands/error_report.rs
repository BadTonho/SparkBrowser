//! Lets the browser shell report script errors so they reach the same log and notification as
//! native ones.
use crate::{
    database::{executor, preferences_repo},
    error_log::Level,
};

/// Inputs are cut before any processing so a script cannot make the report expensive.
const MAX_INPUT: usize = 8_000;

/// What the settings screen shows: the log file's path and its latest entries, newest first.
#[derive(serde::Serialize)]
pub struct RecentErrors {
    path: String,
    entries: Vec<crate::error_log::LogEntry>,
}

/// Entries returned to the settings screen at most.
const MAX_ENTRIES: usize = 150;

#[tauri::command]
pub fn get_recent_errors() -> RecentErrors {
    let (path, entries) = crate::error_log::read_recent(MAX_ENTRIES);
    RecentErrors { path, entries }
}

/// Notifications raised before the interface was listening; see `error_log::take_unseen`.
#[tauri::command]
pub fn get_unseen_errors() -> Vec<crate::error_log::ErrorReport> {
    crate::error_log::take_unseen()
}

#[derive(serde::Serialize)]
pub struct AutoErrorReport {
    supported: bool,
    /// The user already answered, so the invitation is not shown again.
    asked: bool,
    enabled: bool,
}

#[tauri::command]
pub async fn get_auto_error_report(app: tauri::AppHandle) -> Result<AutoErrorReport, String> {
    let supported = crate::auto_report::supported(&app);
    let saved = executor::read(app, |conn| {
        preferences_repo::load(conn, preferences_repo::AUTO_ERROR_REPORT_KEY)
    })
    .await?;
    Ok(AutoErrorReport {
        supported,
        asked: saved.is_some(),
        enabled: saved.as_deref() == Some("true"),
    })
}

#[tauri::command]
pub async fn set_auto_error_report(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    if !crate::auto_report::supported(&app) {
        return Err("Automatic error reports are not available in this window".into());
    }
    executor::run(app, move |conn| {
        preferences_repo::store(
            conn,
            preferences_repo::AUTO_ERROR_REPORT_KEY,
            if enabled { "true" } else { "false" },
        )
    })
    .await?;
    crate::auto_report::set_enabled(enabled);
    Ok(())
}

/// `level` is `"warning"` for a failure the interface ignored (logged only); anything else is an
/// `Error`, which also shows the notification. The interface cannot send `Info` or `Critical`.
#[tauri::command]
pub fn report_frontend_error(summary: String, details: String, level: Option<String>) {
    let cut = |text: String| text.chars().take(MAX_INPUT).collect::<String>();
    let level = if level.as_deref() == Some("warning") {
        Level::Warning
    } else {
        Level::Error
    };
    crate::error_log::report(level, "interface", &cut(summary), &cut(details));
}
