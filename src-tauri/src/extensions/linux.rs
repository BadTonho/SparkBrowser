use tauri::{AppHandle, Webview};

/// Adds an unpacked browser extension on Linux.
///
/// Note: WebKitGTK does not provide native Chromium extension loading out-of-the-box.
/// The detailed blueprint for implementing WebKitWebExtension / WebKitUserContentManager
/// is documented in docs/en/architecture/linux-extensions-guide.md.
pub async fn add_browser_extension(
    _app: &AppHandle,
    _extension_folder_path: &str,
) -> Result<String, String> {
    Err("Browser extensions are not supported on Linux yet".into())
}

/// Loads an updated extension again in the open profiles on Linux.
pub(super) async fn reload_everywhere(
    _app: &AppHandle,
    _path: &str,
    _id: &str,
) -> Result<(), String> {
    Err("Browser extensions are not supported on Linux yet".into())
}

/// Applies the installed extensions to the open profiles on Linux.
pub(super) async fn reconcile_all(
    _app: &AppHandle,
    _desired: &super::Desired,
) -> Result<(), String> {
    Err("Browser extensions are not supported on Linux yet".into())
}

/// Synchronizes extensions for newly spawned Linux webviews.
pub fn sync_new_webview(_app: &AppHandle, _view: &Webview) -> Result<(), String> {
    Ok(())
}

/// Extension popups need extension support, which Linux does not have yet.
pub fn show_popup(
    _app: AppHandle,
    window: tauri::Window,
    _placement: super::popup::Placement,
) -> Result<(), String> {
    crate::error_log::ignored(window.destroy());
    Err("Browser extensions are not supported on Linux yet".into())
}
