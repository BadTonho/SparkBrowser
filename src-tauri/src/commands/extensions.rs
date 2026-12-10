use crate::extensions::types::{ExtensionAction, ExtensionDetails};
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Writes a failed extension command to the error log with what was asked, then returns it.
fn logged<T>(result: Result<T, String>, what: &str) -> Result<T, String> {
    if let Err(error) = &result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "extensions",
            &format!("Extension command failed: {what}"),
            error,
        );
    }
    result
}

#[tauri::command]
pub async fn get_installed_extensions(app: AppHandle) -> Result<Vec<ExtensionDetails>, String> {
    // Reading icons and locale files is disk work: it stays off the async runtime.
    let result = tauri::async_runtime::spawn_blocking(move || {
        crate::extensions::get_installed_extensions(&app)
    })
    .await
    .map_err(|e| format!("Listing the extensions stopped: {e}"))
    .and_then(|list| list);
    logged(result, "list the installed extensions")
}

#[tauri::command]
pub async fn load_unpacked_extension(
    app: AppHandle,
    path: Option<String>,
) -> Result<Option<ExtensionDetails>, String> {
    let folder_path = match path {
        Some(p) => PathBuf::from(p),
        None => {
            let dialog_app = app.clone();
            let selected = tauri::async_runtime::spawn_blocking(move || {
                dialog_app.dialog().file().blocking_pick_folder()
            })
            .await
            .map_err(|e| e.to_string())?;

            match selected {
                Some(p) => p.into_path().map_err(|e| e.to_string())?,
                None => return Ok(None),
            }
        }
    };

    let details = logged(
        crate::extensions::load_unpacked_extension(&app, &folder_path).await,
        "load an unpacked extension",
    )?;
    Ok(Some(details))
}

#[tauri::command]
pub async fn toggle_extension(app: AppHandle, id: String, enabled: bool) -> Result<(), String> {
    logged(
        crate::extensions::toggle_extension(&app, &id, enabled).await,
        &format!("turn {} {id}", if enabled { "on" } else { "off" }),
    )
}

#[tauri::command]
pub async fn remove_extension(app: AppHandle, id: String) -> Result<(), String> {
    logged(
        crate::extensions::remove_extension(&app, &id).await,
        &format!("remove {id}"),
    )
}

#[tauri::command]
pub async fn install_extension_from_url(
    app: AppHandle,
    url: String,
) -> Result<ExtensionDetails, String> {
    logged(
        crate::extensions::install_from_webstore(&app, &url).await,
        "install from the Chrome Web Store",
    )
}

#[tauri::command]
pub async fn install_extension_from_archive(
    app: AppHandle,
    path: Option<String>,
) -> Result<Option<ExtensionDetails>, String> {
    let file_path = match path {
        Some(p) => PathBuf::from(p),
        None => {
            let dialog_app = app.clone();
            let selected = tauri::async_runtime::spawn_blocking(move || {
                dialog_app
                    .dialog()
                    .file()
                    .add_filter("Extension Archive", &["zip", "crx"])
                    .blocking_pick_file()
            })
            .await
            .map_err(|e| e.to_string())?;

            match selected {
                Some(p) => p.into_path().map_err(|e| e.to_string())?,
                None => return Ok(None),
            }
        }
    };

    let details = logged(
        crate::extensions::install_from_archive(&app, &file_path).await,
        "install from an archive",
    )?;
    Ok(Some(details))
}

#[tauri::command]
pub async fn get_extension_action(
    app: AppHandle,
    id: String,
) -> Result<Option<ExtensionAction>, String> {
    crate::extensions::get_extension_action(&app, &id)
}

/// Whether store extensions are updated by themselves.
#[tauri::command]
pub async fn get_extension_auto_update(app: AppHandle) -> Result<bool, String> {
    logged(
        crate::extensions::with_database(&app, crate::extensions::updates::auto_update),
        "read whether extensions update by themselves",
    )
}

/// Turns the automatic updates of store extensions on or off; returns the recorded value.
#[tauri::command]
pub async fn set_extension_auto_update(app: AppHandle, enabled: bool) -> Result<bool, String> {
    logged(
        crate::extensions::with_database(&app, |conn| {
            crate::extensions::updates::set_auto_update(conn, enabled)?;
            crate::extensions::updates::auto_update(conn)
        }),
        &format!(
            "turn automatic extension updates {}",
            if enabled { "on" } else { "off" }
        ),
    )
}

/// Opens the popup of an extension's toolbar action under `anchor` in the caller's window.
#[tauri::command]
pub async fn open_extension_popup(
    app: AppHandle,
    webview: tauri::Webview,
    id: String,
    anchor: crate::extensions::popup::Anchor,
) -> Result<(), String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let result = crate::extensions::popup::open(&app, &window_id, &id, anchor).await;
    if let Err(error) = &result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "extensions",
            &format!("The popup of extension {id} could not open"),
            error,
        );
    }
    result
}

/// Opens the options page of an extension as a new tab of the caller's window.
#[tauri::command]
pub async fn open_extension_options(
    app: AppHandle,
    webview: tauri::Webview,
    id: String,
) -> Result<(), String> {
    let window_id = crate::commands::access::caller_window(&webview);
    let result = crate::extensions::open_options(&app, &window_id, &id).await;
    if let Err(error) = &result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "extensions",
            &format!("The options of extension {id} could not open"),
            error,
        );
    }
    result
}
