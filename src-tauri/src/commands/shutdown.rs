use crate::shutdown::{model::ShutdownState, ShutdownService};
use tauri::{AppHandle, State};
#[tauri::command]
pub fn get_shutdown_state(service: State<'_, ShutdownService>) -> Result<ShutdownState, String> {
    service.snapshot()
}
/// Quits the whole browser with every window still open, so they all come back on the next
/// launch. Closing a window closes only that one; this is the way to quit with several open.
#[tauri::command]
pub fn quit_browser(
    app: AppHandle,
    service: State<'_, ShutdownService>,
) -> Result<ShutdownState, String> {
    service.request(&app, None).inspect_err(|error| {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "shutdown",
            "Quit Spark could not start the protected shutdown",
            error,
        )
    })
}
#[tauri::command]
pub fn prepare_shutdown(
    webview: tauri::Webview,
    retry: Option<bool>,
    failed: Option<bool>,
    app: AppHandle,
    service: State<'_, ShutdownService>,
    attempt: String,
) -> Result<ShutdownState, String> {
    service.prepare(
        &app,
        &attempt,
        webview.label(),
        retry.unwrap_or(false),
        failed.unwrap_or(false),
    )
}
#[tauri::command]
pub async fn confirm_shutdown(
    app: AppHandle,
    service: State<'_, ShutdownService>,
    attempt: String,
    revision: u64,
) -> Result<ShutdownState, String> {
    service.confirm(app, attempt, revision).await
}
#[tauri::command]
pub fn cancel_shutdown(
    app: AppHandle,
    service: State<'_, ShutdownService>,
    attempt: String,
) -> Result<ShutdownState, String> {
    service.cancel(&app, &attempt)
}
