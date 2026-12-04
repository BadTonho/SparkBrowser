//! Rules shared by the downloads the web engine starts where Windows' own handling does not apply:
//! what is refused, how a download is registered and how it ends.
use super::{
    files,
    manager::{DownloadManager, Registration},
};
use crate::state::browser_state::BrowserState;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// A download the engine is transferring into Spark's partial file. Dropped before it finishes,
/// it is recorded as interrupted.
pub(super) struct Pending {
    pub(super) id: String,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub(super) url: String,
    pub(super) path: PathBuf,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
    app: AppHandle,
    settled: bool,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if !self.settled {
            let manager = self.app.state::<DownloadManager>();
            crate::error_log::ignored(manager.update_saved(&self.app, &self.id, |t| {
                t.status = "Interrupted".into();
                t.error = Some("downloads.native_unavailable".into());
            }));
        }
    }
}

/// Refuses the addresses Spark never downloads from a page.
pub(super) fn screen(app: &AppHandle, tab_id: &str, url: &tauri::Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https" | "blob")
        || !url.username().is_empty()
        || url.password().is_some()
        || crate::privacy::adblock_engine::should_block_url(
            url.as_str(),
            crate::privacy::adblock_engine::download_shield_enabled(
                &app.state::<BrowserState>(),
                Some(tab_id),
                url.as_str(),
            ),
        )
    {
        return Err("downloads.blocked".into());
    }
    Ok(())
}

/// Records a screened download. `selected_target` is where the person chose to save it.
pub(super) fn register(
    app: &AppHandle,
    tab_id: &str,
    url: &tauri::Url,
    name: String,
    selected_target: Option<PathBuf>,
    risky_suggestion: bool,
) -> Result<Pending, String> {
    let manager = app.state::<DownloadManager>();
    let permit = manager
        .slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| "downloads.slots_busy")?;
    let task = manager.register(
        app,
        Registration {
            tab_id: tab_id.to_owned(),
            url: url.to_string(),
            name,
            native: true,
            selected_target,
            expected: None,
            referer: None,
            stream: false,
        },
    )?;
    if risky_suggestion {
        manager.edit(app, &task.id, true, |record| record.risk.named = true)?;
    }
    let path = files::owned_partial(&manager.record(&task.id)?)?;
    manager.native_capability(app, &task.id, false, false);
    manager.refresh_protection(app, tab_id);
    Ok(Pending {
        id: task.id,
        url: url.to_string(),
        path,
        permit: Some(permit),
        app: app.clone(),
        settled: false,
    })
}

impl Pending {
    /// The engine stopped: publish a whole file, or record why there is none.
    pub(super) fn finish(mut self, success: bool) {
        self.settled = true;
        let app = self.app.clone();
        let manager = app.state::<DownloadManager>();
        if success {
            self.permit.take();
            if let Err(error) = manager.body_completed(&app, &self.id) {
                crate::error_log::ignored(manager.update_saved(&app, &self.id, |t| {
                    t.status = "Interrupted".into();
                    t.error = Some(error);
                }));
            }
            return;
        }
        #[cfg(target_os = "linux")]
        let cancelled = super::native_linux::take_cancelled(&self.id);
        #[cfg(not(target_os = "linux"))]
        let cancelled = false;
        if cancelled && self.path.exists() {
            crate::error_log::ignored(std::fs::remove_file(&self.path));
        }
        crate::error_log::ignored(manager.update_saved(&app, &self.id, |t| {
            if cancelled {
                t.status = "Cancelled".into();
                t.error = None;
            } else {
                t.status = "Interrupted".into();
                t.error = Some("downloads.native_unavailable".into());
            }
        }));
    }
}

/// The handler Tauri calls on the systems with no engine-specific one.
#[cfg(not(target_os = "linux"))]
pub fn handler(
    app: AppHandle,
    tab_id: String,
) -> impl Fn(tauri::Webview, tauri::webview::DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    use tauri::webview::DownloadEvent;
    use tauri_plugin_dialog::DialogExt;
    let pending: crate::sync::Mutex<Vec<Pending>> = crate::sync::Mutex::new(Vec::new());
    move |_, event| {
        match event {
            DownloadEvent::Requested { url, destination } => {
                let result = (|| -> Result<(), String> {
                    let risky_suggestion = destination
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(super::security::risky_name);
                    screen(&app, &tab_id, &url)?;
                    let selected_target = if app
                        .state::<BrowserState>()
                        .policies()
                        .ask_download_destination()
                    {
                        let mut dialog = app
                            .dialog()
                            .file()
                            .set_file_name(super::transfer::file_name(&url));
                        if let Ok(start) = files::directory(&app) {
                            dialog = dialog.set_directory(start);
                        }
                        let Some(path) = dialog.blocking_save_file() else {
                            return Err("downloads.cancelled".into());
                        };
                        Some(path.into_path().map_err(|_| "downloads.invalid_target")?)
                    } else {
                        None
                    };
                    let item = register(
                        &app,
                        &tab_id,
                        &url,
                        super::transfer::file_name(&url),
                        selected_target,
                        risky_suggestion,
                    )?;
                    *destination = item.path.clone();
                    pending.lock().map_err(|e| e.to_string())?.push(item);
                    Ok(())
                })();
                if let Err(error) = result {
                    if error != "downloads.cancelled" {
                        crate::error_log::ignored(crate::security::emit_shell(
                            &app,
                            "browser-error",
                            error,
                        ));
                    }
                    return false;
                }
            }
            DownloadEvent::Finished { url, path, success } => {
                let item = pending.lock().ok().and_then(|mut m| {
                    let index = m.iter().position(|v| {
                        path.as_ref()
                            .map_or(v.url == url.as_str(), |p| p == &v.path)
                    })?;
                    Some(m.remove(index))
                });
                if let Some(item) = item {
                    let success = success && path.as_ref() == Some(&item.path);
                    item.finish(success);
                }
            }
            _ => {}
        }
        true
    }
}
