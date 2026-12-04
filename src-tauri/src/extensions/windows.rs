use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Webview};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler, CoTaskMemPWSTR,
    Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler,
};
use windows_core::{Interface, PCWSTR};

type Reply<T> = Arc<Mutex<Option<tokio::sync::oneshot::Sender<Result<T, String>>>>>;

fn reply<T>(sender: &Reply<T>, result: Result<T, String>) {
    if let Ok(mut sender) = sender.lock() {
        if let Some(sender) = sender.take() {
            crate::error_log::ignored(sender.send(result).map_err(|_| "the receiver was dropped"));
        }
    }
}

pub fn get_profile7(core: &ICoreWebView2) -> Result<ICoreWebView2Profile7, String> {
    unsafe {
        core.cast::<ICoreWebView2_13>()
            .and_then(|c| c.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile7>())
            .map_err(|e| format!("ICoreWebView2Profile7 unavailable: {}", e))
    }
}

/// Executes an operation against the active content webview's Profile7 or main shell profile.
async fn with_profile7<T: Send + 'static>(
    app: &AppHandle,
    operation: impl FnOnce(ICoreWebView2Profile7, Reply<T>) -> Result<(), String> + Send + 'static,
) -> Result<T, String> {
    let view = crate::window::webview_manager::active_content_webview(app)
        .or_else(|| app.get_webview("main"))
        .ok_or_else(|| "No webview available for extension profile".to_string())?;

    let (send, receive) = tokio::sync::oneshot::channel();
    let send = Arc::new(Mutex::new(Some(send)));

    view.with_webview_isolated(move |platform| {
        let result = unsafe { platform.controller().CoreWebView2() }
            .map_err(|e| e.to_string())
            .and_then(|core| get_profile7(&core))
            .and_then(|profile| operation(profile, send.clone()));

        if let Err(error) = result {
            reply(&send, Err(error));
        }
    })
    .map_err(|e| e.to_string())?;

    receive.await.map_err(|e| e.to_string())?
}

/// Adds an unpacked browser extension to WebView2.
/// Returns the WebView2 Extension ID.
pub async fn add_browser_extension(
    app: &AppHandle,
    extension_folder_path: &str,
) -> Result<String, String> {
    let wide_path: Vec<u16> = extension_folder_path
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    with_profile7(app, move |profile, send| {
        let pcwstr = PCWSTR(wide_path.as_ptr());
        let send_clone = send.clone();

        let handler = ProfileAddBrowserExtensionCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, extension_opt| {
                if let Err(e) = status {
                    reply(
                        &send_clone,
                        Err(format!("AddBrowserExtension failed: {}", e)),
                    );
                    return Ok(());
                }

                let ext = match extension_opt {
                    Some(e) => e,
                    None => {
                        reply(
                            &send_clone,
                            Err("Extension added but handle is null".into()),
                        );
                        return Ok(());
                    }
                };

                let mut raw_id = Default::default();
                unsafe {
                    if let Err(e) = ext.Id(&mut raw_id) {
                        reply(
                            &send_clone,
                            Err(format!("Failed to retrieve extension ID: {}", e)),
                        );
                        return Ok(());
                    }
                }
                let ext_id = CoTaskMemPWSTR::from(raw_id).to_string();
                reply(&send_clone, Ok(ext_id));
                Ok(())
            })),
        );

        unsafe {
            profile
                .AddBrowserExtension(pcwstr, &handler)
                .map_err(|e| format!("Failed to call AddBrowserExtension: {}", e))?;
        }
        Ok(())
    })
    .await
}

/// Toggles an extension enabled/disabled state in WebView2.
pub async fn set_browser_extension_enabled(
    app: &AppHandle,
    extension_id: String,
    enabled: bool,
) -> Result<(), String> {
    with_profile7(app, move |profile, send| {
        let send_clone = send.clone();
        let target_id = extension_id.clone();

        let get_handler = ProfileGetBrowserExtensionsCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, list_opt| {
                if let Err(e) = status {
                    reply(
                        &send_clone,
                        Err(format!("GetBrowserExtensions failed: {}", e)),
                    );
                    return Ok(());
                }

                let list = match list_opt {
                    Some(l) => l,
                    None => {
                        reply(&send_clone, Err("Extension list is null".into()));
                        return Ok(());
                    }
                };

                let mut count = 0;
                unsafe {
                    if let Err(e) = list.Count(&mut count) {
                        reply(
                            &send_clone,
                            Err(format!("Failed to get extension count: {}", e)),
                        );
                        return Ok(());
                    }
                }

                let mut found_ext = None;
                for i in 0..count {
                    unsafe {
                        if let Ok(item) = list.GetValueAtIndex(i) {
                            let mut raw_id = Default::default();
                            if item.Id(&mut raw_id).is_ok() {
                                let item_id = CoTaskMemPWSTR::from(raw_id).to_string();
                                if item_id == target_id {
                                    found_ext = Some(item);
                                    break;
                                }
                            }
                        }
                    }
                }

                let ext = match found_ext {
                    Some(e) => e,
                    None => {
                        reply(
                            &send_clone,
                            Err("Extension not found in the active profile".into()),
                        );
                        return Ok(());
                    }
                };

                let send_inner = send_clone.clone();
                let enable_handler = BrowserExtensionEnableCompletedHandler::create(
                    crate::isolate::com::finished(Box::new(move |status| {
                        if let Err(e) = status {
                            reply(&send_inner, Err(format!("Enable/disable failed: {}", e)));
                        } else {
                            reply(&send_inner, Ok(()));
                        }
                        Ok(())
                    })),
                );

                unsafe {
                    if let Err(e) = ext.Enable(enabled, &enable_handler) {
                        reply(&send_clone, Err(format!("Failed to call Enable: {}", e)));
                    }
                }
                Ok(())
            })),
        );

        unsafe {
            profile
                .GetBrowserExtensions(&get_handler)
                .map_err(|e| format!("Failed to call GetBrowserExtensions: {}", e))?;
        }
        Ok(())
    })
    .await
}

/// Removes an extension from WebView2.
pub async fn remove_browser_extension(app: &AppHandle, extension_id: String) -> Result<(), String> {
    with_profile7(app, move |profile, send| {
        let send_clone = send.clone();
        let target_id = extension_id.clone();

        let get_handler = ProfileGetBrowserExtensionsCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, list_opt| {
                if let Err(e) = status {
                    reply(
                        &send_clone,
                        Err(format!("GetBrowserExtensions failed: {}", e)),
                    );
                    return Ok(());
                }

                let list = match list_opt {
                    Some(l) => l,
                    None => {
                        reply(&send_clone, Ok(()));
                        return Ok(());
                    }
                };

                let mut count = 0;
                unsafe {
                    if let Err(e) = list.Count(&mut count) {
                        reply(
                            &send_clone,
                            Err(format!("Failed to count extensions: {}", e)),
                        );
                        return Ok(());
                    }
                }

                let mut found_ext = None;
                for i in 0..count {
                    unsafe {
                        if let Ok(item) = list.GetValueAtIndex(i) {
                            let mut raw_id = Default::default();
                            if item.Id(&mut raw_id).is_ok() {
                                let item_id = CoTaskMemPWSTR::from(raw_id).to_string();
                                if item_id == target_id {
                                    found_ext = Some(item);
                                    break;
                                }
                            }
                        }
                    }
                }

                let ext = match found_ext {
                    Some(e) => e,
                    None => {
                        reply(&send_clone, Ok(()));
                        return Ok(());
                    }
                };

                let send_inner = send_clone.clone();
                let remove_handler = BrowserExtensionRemoveCompletedHandler::create(
                    crate::isolate::com::finished(Box::new(move |status| {
                        if let Err(e) = status {
                            reply(&send_inner, Err(format!("Remove extension failed: {}", e)));
                        } else {
                            reply(&send_inner, Ok(()));
                        }
                        Ok(())
                    })),
                );

                unsafe {
                    if let Err(e) = ext.Remove(&remove_handler) {
                        reply(&send_clone, Err(format!("Failed to call Remove: {}", e)));
                    }
                }
                Ok(())
            })),
        );

        unsafe {
            profile
                .GetBrowserExtensions(&get_handler)
                .map_err(|e| format!("Failed to call GetBrowserExtensions: {}", e))?;
        }
        Ok(())
    })
    .await
}

/// An extension that does not reach a new tab is logged with what failed; the tab still opens.
fn report_sync_failure(what: &str, error: &str) {
    crate::error_log::report(
        crate::error_log::Level::Warning,
        "extensions",
        &format!("Extension sync to a new tab failed: {what}"),
        error,
    );
}

/// Synchronizes all enabled extensions onto a newly spawned Webview profile.
pub fn sync_new_webview(app: &AppHandle, view: &Webview) -> Result<(), String> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let extensions = {
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        crate::database::extensions_repo::get_all(db.as_ref().ok_or("Database is not ready")?)?
    };
    let enabled_paths: Vec<String> = extensions
        .into_iter()
        .filter(|e| e.enabled)
        .map(|e| e.path)
        .collect();

    if enabled_paths.is_empty() {
        return Ok(());
    }

    view.with_webview_isolated(move |platform| {
        let profile7 = match unsafe { platform.controller().CoreWebView2() }
            .map_err(|e| e.to_string())
            .and_then(|core| get_profile7(&core))
        {
            Ok(profile7) => profile7,
            Err(error) => {
                report_sync_failure("the WebView2 profile is unavailable", &error);
                return;
            }
        };

        for path in enabled_paths {
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let completed_path = path.clone();
            let handler = ProfileAddBrowserExtensionCompletedHandler::create(
                crate::isolate::com::completed(Box::new(move |status, _| {
                    if let Err(error) = status {
                        report_sync_failure(
                            &format!("{completed_path} could not be loaded"),
                            &error.to_string(),
                        );
                    }
                    Ok(())
                })),
            );
            if let Err(error) =
                unsafe { profile7.AddBrowserExtension(PCWSTR(wide.as_ptr()), &handler) }
            {
                report_sync_failure(
                    &format!("{path} could not be requested"),
                    &error.to_string(),
                );
            }
        }
    })
    .map_err(|e| e.to_string())?;

    Ok(())
}

/// Measures the popup's content in CSS pixels as `[width, height]`: the document is laid out at its
/// preferred width for a moment (and put back in the same task, so nothing is painted in between).
const MEASURE_SCRIPT: &str = "(() => { const d = document.documentElement, b = document.body; \
if (!d || !b) return null; const width = d.style.width; d.style.width = 'max-content'; \
const r = d.getBoundingClientRect(), s = getComputedStyle(b); \
const w = Math.max(r.width, b.scrollWidth); \
const h = Math.max(b.scrollHeight, b.getBoundingClientRect().height + parseFloat(s.marginTop) + parseFloat(s.marginBottom)); \
d.style.width = width; return [Math.ceil(w), Math.ceil(h)]; })()";
const MEASURE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);
const POPUP_TICK: std::time::Duration = std::time::Duration::from_millis(200);
/// The popup is shown at its first measured size, or at its initial size after this long.
const SHOW_WITHOUT_SIZE_AFTER: u32 = 8;

async fn measure_popup(view: &Webview) -> Result<Option<(f64, f64)>, String> {
    use webview2_com::ExecuteScriptCompletedHandler;
    let (send, receive) = tokio::sync::oneshot::channel();
    let send: Reply<String> = Arc::new(Mutex::new(Some(send)));
    let script: Vec<u16> = MEASURE_SCRIPT.encode_utf16().chain(Some(0)).collect();
    let on_error = send.clone();
    view.with_webview_isolated(move |platform| {
        let result = (|| -> windows_core::Result<()> {
            let core = unsafe { platform.controller().CoreWebView2()? };
            let done = send.clone();
            let handler = ExecuteScriptCompletedHandler::create(crate::isolate::com::completed(
                Box::new(move |status, json| {
                    reply(&done, status.map(|()| json).map_err(|e| e.to_string()));
                    Ok(())
                }),
            ));
            unsafe { core.ExecuteScript(PCWSTR(script.as_ptr()), &handler) }
        })();
        if let Err(error) = result {
            reply(&on_error, Err(error.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    let json = tokio::time::timeout(MEASURE_TIMEOUT, receive)
        .await
        .map_err(|_| "Measuring the extension popup timed out".to_string())?
        .map_err(|e| e.to_string())??;
    let size: Option<[f64; 2]> = serde_json::from_str(&json).unwrap_or(None);
    Ok(size.and_then(|[width, height]| super::popup::clamp_size(width, height)))
}

/// Leaves a trail of what the popup did, so a popup that vanishes can be explained from the log.
fn popup_trail(event: &str) {
    crate::error_log::report(
        crate::error_log::Level::Info,
        "extensions",
        &format!("Extension popup {event}"),
        "",
    );
}

/// Whether the window in front is the popup or a dialog it owns (an `alert`, a file picker).
fn popup_is_in_front(popup: isize) -> bool {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetAncestor(window: *mut c_void, flags: u32) -> *mut c_void;
    }
    const GA_ROOTOWNER: u32 = 3;
    let front = unsafe { GetForegroundWindow() };
    front as isize == popup
        || (!front.is_null() && unsafe { GetAncestor(front, GA_ROOTOWNER) } as isize == popup)
}

/// Shows the popup at the size of its content, follows later size changes and closes it when the
/// page calls `window.close()` or another window comes to the front.
pub fn show_popup(
    app: AppHandle,
    window: tauri::Window,
    placement: super::popup::Placement,
) -> Result<(), String> {
    popup_trail(&format!(
        "created for {}",
        placement
            .view()
            .url()
            .map(|url| url.to_string())
            .unwrap_or_default()
    ));
    let closing = window.clone();
    placement
        .view()
        .with_webview_isolated(move |platform| {
            let result = unsafe {
                platform.controller().CoreWebView2().and_then(|core| {
                    core.add_WindowCloseRequested(
                        &webview2_com::WindowCloseRequestedEventHandler::create(
                            crate::isolate::com::event(Box::new(move |_, _| {
                                popup_trail("closed by its page (window.close)");
                                crate::error_log::ignored(closing.destroy());
                                Ok(())
                            })),
                        ),
                        &mut 0,
                    )
                })
            };
            if let Err(error) = result {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "extensions",
                    "The extension popup cannot close itself",
                    &error.to_string(),
                );
            }
        })
        .map_err(|e| e.to_string())?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as isize;

    tauri::async_runtime::spawn(async move {
        let mut shown = false;
        let mut size = None;
        let mut was_in_front = false;
        for tick in 0u32.. {
            tokio::time::sleep(POPUP_TICK).await;
            let current = match app.get_window(super::popup::LABEL) {
                Some(current) if current.label() == window.label() => current,
                _ => return,
            };
            // Measure on every other tick: popups often grow after loading their data.
            if tick % 2 == 0 || !shown {
                match measure_popup(placement.view()).await {
                    Ok(Some(measured)) if size != Some(measured) => {
                        if let Err(error) = placement.apply(&current, measured) {
                            crate::error_log::warn(&format!(
                                "Could not resize the extension popup: {error}"
                            ));
                        }
                        size = Some(measured);
                    }
                    Ok(_) => {}
                    Err(error) if !shown => {
                        crate::error_log::report(
                            crate::error_log::Level::Info,
                            "extensions",
                            "The extension popup could not be measured yet",
                            &error,
                        );
                    }
                    Err(_) => {}
                }
            }
            if !shown && (size.is_some() || tick >= SHOW_WITHOUT_SIZE_AFTER) {
                shown = true;
                popup_trail(&format!("shown at {size:?} after {tick} checks"));
                if let Err(error) = current.show().and_then(|()| current.set_focus()) {
                    crate::error_log::warn(&format!("Could not show the extension popup: {error}"));
                    crate::error_log::ignored(current.destroy());
                    return;
                }
                continue;
            }
            if !shown {
                continue;
            }
            // Closes once another window is in front, after the popup has been there (or after a
            // while, in case it never got the focus).
            if popup_is_in_front(hwnd) {
                was_in_front = true;
            } else if was_in_front || tick > SHOW_WITHOUT_SIZE_AFTER + 10 {
                popup_trail(if was_in_front {
                    "closed: another window came to the front"
                } else {
                    "closed: it never came to the front"
                });
                crate::error_log::ignored(current.destroy());
                return;
            }
        }
    });
    Ok(())
}
