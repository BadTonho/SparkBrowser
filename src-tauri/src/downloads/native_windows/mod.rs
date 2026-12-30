use super::{
    files,
    manager::{DownloadManager, Registration},
};
use crate::isolate::MainThread as _;
use crate::isolate::PlatformAccess as _;
use crate::state::browser_state::BrowserState;
use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use webview2_com::{
    BytesReceivedChangedEventHandler, CoTaskMemPWSTR, DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::*, StateChangedEventHandler,
};
use windows_core::Interface;

mod confirm;
mod watch;

use confirm::DANGEROUS_STATUS;
use watch::watch;
struct Operation {
    core: ICoreWebView2DownloadOperation,
    label: String,
    token: String,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
    last: Instant,
}
thread_local! {static OPERATIONS:RefCell<HashMap<String,Operation>>=RefCell::new(HashMap::new());}
fn valid(app: &AppHandle, id: &str) -> bool {
    OPERATIONS.with(|map| {
        map.borrow().get(id).is_some_and(|v| {
            app.get_webview(&v.label).is_some()
                && app
                    .state::<BrowserState>()
                    .security()
                    .keyboard_bridge_tokens()
                    .lock()
                    .is_ok_and(|m| m.get(&v.label) == Some(&v.token))
        })
    })
}
/// Readable name of a WebView2 interrupt reason, for the error log.
fn interrupt_reason_name(reason: COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON) -> &'static str {
    match reason.0 {
        1 => "file failed",
        2 => "file access denied",
        3 => "file no space",
        4 => "file name too long",
        5 => "file too large",
        6 => "file malicious",
        7 => "file transient error",
        8 => "file blocked by policy",
        9 => "file security check failed",
        10 => "file too short",
        11 => "file hash mismatch",
        12 => "network failed",
        13 => "network timeout",
        14 => "network disconnected",
        15 => "network server down",
        16 => "network invalid request",
        17 => "server failed",
        18 => "server no range",
        19 => "server bad content",
        20 => "server unauthorized",
        21 => "server certificate problem",
        22 => "server forbidden",
        23 => "server unexpected response",
        24 => "server content length mismatch",
        25 => "server cross-origin redirect",
        26 => "user canceled",
        27 => "user shutdown",
        28 => "user paused",
        29 => "download process crashed",
        _ => "none or unknown",
    }
}

fn state_changed(
    app: &AppHandle,
    id: &str,
    core: &ICoreWebView2DownloadOperation,
) -> windows_core::Result<()> {
    if !valid(app, id) {
        return Ok(());
    }
    apply_state(app, id, core)
}

/// Applies the current WebView2 state of a tracked download to the list.
fn apply_state(
    app: &AppHandle,
    id: &str,
    core: &ICoreWebView2DownloadOperation,
) -> windows_core::Result<()> {
    let (mut state, mut reason, mut resumable) =
        (Default::default(), Default::default(), Default::default());
    unsafe {
        core.State(&mut state)?;
        core.InterruptReason(&mut reason)?;
        core.CanResume(&mut resumable)?;
    }
    let manager = app.state::<DownloadManager>();
    if manager
        .record(id)
        .is_ok_and(|record| record.task.status == "Cancelled")
    {
        if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
            OPERATIONS.with(|map| {
                map.borrow_mut().remove(id);
            });
            manager.native_capability(app, id, false, false);
            manager.clean_rejected_download(id);
        }
        return Ok(());
    }
    if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
        OPERATIONS.with(|map| {
            map.borrow_mut().remove(id);
        });
        manager.native_capability(app, id, false, false);
        if let Err(e) = manager.body_completed(app, id) {
            crate::error_log::ignored(manager.update_saved(app, id, |t| {
                t.status = "Interrupted".into();
                t.error = Some(e);
            }));
        }
    } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
        let paused = reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED;
        if paused {
            OPERATIONS.with(|map| {
                if let Some(v) = map.borrow_mut().get_mut(id) {
                    v.permit.take();
                }
            });
        }
        if !paused {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "downloads",
                "native download interrupted",
                &format!(
                    "downloads::native_windows::state_changed: WebView2 interrupted download {id} with reason {} ({}), resumable: {}",
                    reason.0,
                    interrupt_reason_name(reason),
                    resumable.as_bool()
                ),
            );
        }
        manager.native_capability(app, id, true, resumable.as_bool());
        crate::error_log::ignored(manager.update_saved(app, id, |t| {
            t.status = if paused { "Paused" } else { "Interrupted" }.into();
            t.error = if paused {
                None
            } else {
                Some(format!("downloads.native_interrupted: {}", reason.0))
            };
        }));
    } else {
        manager.update(app, id, |t| {
            // Still in progress for WebView2 while the person decides on a dangerous file.
            if t.status != DANGEROUS_STATUS {
                t.status = "Downloading".into();
            }
            t.error = None;
        });
    }
    Ok(())
}

struct NativeDownloadStart<'a> {
    label: &'a str,
    tab_id: &'a str,
    token: &'a str,
    args: &'a ICoreWebView2DownloadStartingEventArgs,
    operation: ICoreWebView2DownloadOperation,
    url: String,
    parsed: tauri::Url,
    target: Option<std::path::PathBuf>,
}

/// The file name of a download, preferring `Content-Disposition` (e.g. GitHub Releases signed URLs),
/// then the engine's suggested path for `blob:` or extensionless URLs, and finally the URL path.
fn download_name(
    args: &ICoreWebView2DownloadStartingEventArgs,
    operation: &ICoreWebView2DownloadOperation,
    parsed: &tauri::Url,
) -> String {
    let mut suggested = Default::default();
    let mut disposition = Default::default();
    crate::error_log::ignored(unsafe { args.ResultFilePath(&mut suggested) });
    crate::error_log::ignored(unsafe { operation.ContentDisposition(&mut disposition) });
    super::transfer::engine_name(
        &CoTaskMemPWSTR::from(suggested).to_string(),
        &CoTaskMemPWSTR::from(disposition).to_string(),
        parsed,
    )
}

fn remember_suggested_risk(
    app: &AppHandle,
    id: &str,
    args: &ICoreWebView2DownloadStartingEventArgs,
    operation: &ICoreWebView2DownloadOperation,
) -> Result<(), String> {
    use crate::downloads::security::{risky_disposition, risky_name};
    let mut suggested = Default::default();
    let mut disposition = Default::default();
    crate::error_log::ignored(unsafe { args.ResultFilePath(&mut suggested) });
    crate::error_log::ignored(unsafe { operation.ContentDisposition(&mut disposition) });
    if risky_name(&CoTaskMemPWSTR::from(suggested).to_string())
        || risky_disposition(&CoTaskMemPWSTR::from(disposition).to_string())
    {
        app.state::<DownloadManager>()
            .edit(app, id, true, |record| record.risk.named = true)?;
    }
    Ok(())
}

fn start_native_download(app: &AppHandle, start: NativeDownloadStart<'_>) -> Result<(), String> {
    let NativeDownloadStart {
        label,
        tab_id,
        token,
        args,
        operation,
        url,
        parsed,
        target,
    } = start;
    if !matches!(parsed.scheme(), "http" | "https" | "blob")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || crate::privacy::adblock_engine::should_block_url(
            &url,
            crate::privacy::adblock_engine::download_shield_enabled(
                &app.state::<BrowserState>(),
                Some(tab_id),
                &url,
            ),
        )
    {
        return Err("downloads.blocked".into());
    }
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
            url,
            name: download_name(args, &operation, &parsed),
            native: true,
            selected_target: target,
            expected: None,
            referer: None,
            stream: false,
        },
    )?;
    remember_suggested_risk(app, &task.id, args, &operation)?;
    let path = files::owned_partial(&manager.record(&task.id)?)?;
    let raw = path.to_string_lossy();
    let native_path = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
    };
    unsafe {
        args.SetResultFilePath(&windows_core::HSTRING::from(native_path.as_str()))
            .map_err(|e| e.to_string())?;
        args.SetHandled(true).map_err(|e| e.to_string())?;
    }
    OPERATIONS.with(|map| {
        map.borrow_mut().insert(
            task.id.clone(),
            Operation {
                core: operation.clone(),
                label: label.to_owned(),
                token: token.to_owned(),
                permit: Some(permit),
                last: Instant::now() - Duration::from_secs(1),
            },
        );
    });
    let (a1, id1) = (app.clone(), task.id.clone());
    let progress = BytesReceivedChangedEventHandler::create(crate::isolate::com::event(Box::new(
        move |sender, _| {
            if !valid(&a1, &id1) {
                return Ok(());
            }
            let emit = OPERATIONS.with(|map| {
                map.borrow_mut().get_mut(&id1).is_some_and(|v| {
                    if v.last.elapsed() < Duration::from_millis(100) {
                        false
                    } else {
                        v.last = Instant::now();
                        true
                    }
                })
            });
            if emit {
                if let Some(core) = sender {
                    let (mut received, mut total) = (0, 0);
                    unsafe {
                        core.BytesReceived(&mut received)?;
                        core.TotalBytesToReceive(&mut total)?;
                    }
                    a1.state::<DownloadManager>().update(&a1, &id1, |t| {
                        t.received = received.max(0) as u64;
                        t.total = (total >= 0).then_some(total as u64);
                    });
                }
            }
            Ok(())
        },
    )));
    let (a2, id2) = (app.clone(), task.id.clone());
    let changed =
        StateChangedEventHandler::create(crate::isolate::com::event(Box::new(move |sender, _| {
            if let Some(core) = sender {
                state_changed(&a2, &id2, &core)?;
            }
            Ok(())
        })));
    unsafe {
        operation
            .add_BytesReceivedChanged(&progress, &mut 0)
            .map_err(|e| e.to_string())?;
        operation
            .add_StateChanged(&changed, &mut 0)
            .map_err(|e| e.to_string())?;
    }
    manager.native_capability(app, &task.id, true, false);
    manager.refresh_protection(app, tab_id);
    watch(app, task.id.clone());
    Ok(())
}
pub fn install(
    app: &AppHandle,
    view: &tauri::Webview,
    tab_id: &str,
    token: &str,
) -> Result<(), String> {
    let (app, label, tab_id, token) = (
        app.clone(),
        view.label().to_owned(),
        tab_id.to_owned(),
        token.to_owned(),
    );
    view.with_webview_isolated(move |platform| {
        let result = (|| -> webview2_com::Result<()> {
            let core: ICoreWebView2_4 = unsafe { platform.controller().CoreWebView2()? }.cast()?;
            let a = app.clone();
            let mut registration = 0;
            let handler = DownloadStartingEventHandler::create(crate::isolate::com::event(
                Box::new(move |sender, args| {
                    let Some(args) = args else {
                        return Ok(());
                    };
                    let mut registered = None;
                    let admit = (|| -> Result<(), String> {
                        let operation =
                            unsafe { args.DownloadOperation().map_err(|e| e.to_string())? };
                        let mut uri = Default::default();
                        unsafe {
                            operation.Uri(&mut uri).map_err(|e| e.to_string())?;
                        }
                        let url = CoTaskMemPWSTR::from(uri).to_string();
                        let parsed =
                            tauri::Url::parse(&url).map_err(|_| "downloads.invalid_url")?;

                        // The Chrome Web Store's "Add to Chrome" downloads the package from the
                        // store's update service: Spark installs it itself, after asking the
                        // person. Only that request from a store page is taken; any other `.crx`
                        // is an ordinary download.
                        let page = sender.as_ref().and_then(|core| {
                            let mut source = Default::default();
                            unsafe { core.Source(&mut source) }.ok()?;
                            tauri::Url::parse(&CoTaskMemPWSTR::from(source).to_string()).ok()
                        });
                        if let Some(ext_id) =
                            crate::extensions::crx::store_request(&parsed, page.as_ref())
                        {
                            let install_app = a.clone();
                            tauri::async_runtime::spawn(async move {
                                match crate::extensions::install_from_page(&install_app, &ext_id)
                                    .await
                                {
                                    Ok(None) => {}
                                    Ok(Some(details)) => {
                                        crate::error_log::ignored(crate::security::emit_shell(
                                            &install_app,
                                            "extension-installed",
                                            details,
                                        ));
                                    }
                                    Err(err) => {
                                        crate::error_log::warn(&format!(
                                            "Failed to install extension {}: {}",
                                            ext_id, err
                                        ));
                                        crate::error_log::ignored(crate::security::emit_shell(
                                            &install_app,
                                            "extension-install-failed",
                                            serde_json::json!({ "id": ext_id, "error": err }),
                                        ));
                                    }
                                }
                            });
                            unsafe {
                                crate::error_log::ignored(args.SetCancel(true));
                                crate::error_log::ignored(args.SetHandled(true));
                            }
                            return Ok(());
                        }
                        if !matches!(parsed.scheme(), "http" | "https" | "blob")
                            || !parsed.username().is_empty()
                            || parsed.password().is_some()
                            || crate::privacy::adblock_engine::should_block_url(
                                &url,
                                crate::privacy::adblock_engine::download_shield_enabled(
                                    &a.state::<BrowserState>(),
                                    Some(&tab_id),
                                    &url,
                                ),
                            )
                        {
                            return Err("downloads.blocked".into());
                        }
                        if a.state::<BrowserState>()
                            .policies()
                            .ask_download_destination()
                        {
                            let mut dialog = a
                                .dialog()
                                .file()
                                .set_file_name(download_name(&args, &operation, &parsed));
                            if let Ok(start) = super::files::directory(&a) {
                                dialog = dialog.set_directory(start);
                            }
                            let selected = dialog.blocking_save_file();
                            let Some(path) = selected else {
                                unsafe {
                                    crate::error_log::ignored(args.SetCancel(true));
                                }
                                return Ok(());
                            };
                            let target =
                                path.into_path().map_err(|_| "downloads.invalid_target")?;
                            start_native_download(
                                &a,
                                NativeDownloadStart {
                                    label: &label,
                                    tab_id: &tab_id,
                                    token: &token,
                                    args: &args,
                                    operation,
                                    url,
                                    parsed,
                                    target: Some(target),
                                },
                            )?;
                            return Ok(());
                        }
                        let manager = a.state::<DownloadManager>();
                        let permit = manager
                            .slots
                            .clone()
                            .try_acquire_owned()
                            .map_err(|_| "downloads.slots_busy")?;
                        let task = manager.register(
                            &a,
                            Registration {
                                tab_id: tab_id.clone(),
                                url,
                                name: download_name(&args, &operation, &parsed),
                                native: true,
                                selected_target: None,
                                expected: None,
                                referer: None,
                                stream: false,
                            },
                        )?;
                        registered = Some(task.id.clone());
                        remember_suggested_risk(&a, &task.id, &args, &operation)?;
                        let path = files::owned_partial(&manager.record(&task.id)?)?;
                        // Chromium requires a regular Win32 path here, not Rust's verbatim prefix.
                        let raw = path.to_string_lossy();
                        let native_path = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
                            format!(r"\\{unc}")
                        } else {
                            raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
                        };
                        unsafe {
                            args.SetResultFilePath(&windows_core::HSTRING::from(
                                native_path.as_str(),
                            ))
                            .map_err(|e| e.to_string())?;
                            args.SetHandled(true).map_err(|e| e.to_string())?;
                        }
                        OPERATIONS.with(|map| {
                            map.borrow_mut().insert(
                                task.id.clone(),
                                Operation {
                                    core: operation.clone(),
                                    label: label.clone(),
                                    token: token.clone(),
                                    permit: Some(permit),
                                    last: Instant::now() - Duration::from_secs(1),
                                },
                            );
                        });
                        let (a1, id1) = (a.clone(), task.id.clone());
                        let progress = BytesReceivedChangedEventHandler::create(
                            crate::isolate::com::event(Box::new(move |sender, _| {
                                if !valid(&a1, &id1) {
                                    return Ok(());
                                }
                                let emit = OPERATIONS.with(|map| {
                                    map.borrow_mut().get_mut(&id1).is_some_and(|v| {
                                        if v.last.elapsed() < Duration::from_millis(100) {
                                            false
                                        } else {
                                            v.last = Instant::now();
                                            true
                                        }
                                    })
                                });
                                if emit {
                                    if let Some(core) = sender {
                                        let (mut received, mut total) = (0, 0);
                                        unsafe {
                                            core.BytesReceived(&mut received)?;
                                            core.TotalBytesToReceive(&mut total)?;
                                        }
                                        a1.state::<DownloadManager>().update(&a1, &id1, |t| {
                                            t.received = received.max(0) as u64;
                                            t.total = (total >= 0).then_some(total as u64);
                                        });
                                    }
                                }
                                Ok(())
                            })),
                        );
                        let (a2, id2) = (a.clone(), task.id.clone());
                        let changed = StateChangedEventHandler::create(crate::isolate::com::event(
                            Box::new(move |sender, _| {
                                if let Some(core) = sender {
                                    state_changed(&a2, &id2, &core)?;
                                }
                                Ok(())
                            }),
                        ));
                        unsafe {
                            operation
                                .add_BytesReceivedChanged(&progress, &mut 0)
                                .map_err(|e| e.to_string())?;
                            operation
                                .add_StateChanged(&changed, &mut 0)
                                .map_err(|e| e.to_string())?;
                        }
                        manager.native_capability(&a, &task.id, true, false);
                        manager.refresh_protection(&a, &tab_id);
                        watch(&a, task.id.clone());
                        Ok(())
                    })();
                    if let Err(error) = admit {
                        if let Some(id) = registered {
                            let manager = a.state::<DownloadManager>();
                            manager.native_capability(&a, &id, false, false);
                            crate::error_log::ignored(manager.update_saved(&a, &id, |t| {
                                t.status = "Interrupted".into();
                                t.error = Some(error.clone());
                            }));
                        }
                        unsafe {
                            crate::error_log::ignored(args.SetCancel(true));
                        }
                        crate::error_log::ignored(crate::security::emit_shell(
                            &a,
                            "browser-error",
                            error,
                        ));
                    }
                    Ok(())
                }),
            ));
            unsafe {
                core.add_DownloadStarting(&handler, &mut registration)?;
            }
            confirm::install(&app, &core)?;
            Ok(())
        })();
        if let Err(e) = result {
            crate::error_log::ignored(crate::security::emit_shell(
                &app,
                "browser-error",
                format!("downloads.native_unavailable: {e}"),
            ));
        }
    })
    .map_err(|e| e.to_string())
}
pub async fn control(app: &AppHandle, id: &str, action: &str) -> Result<(), String> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let a = app.clone();
    let id = id.to_owned();
    let action = action.to_owned();
    app.run_on_main_thread_isolated(move || {
        let result = (|| {
            if !valid(&a, &id) {
                if matches!(action.as_str(), "cancel" | "discard") {
                    confirm::settle(&id, confirm::Decision::Discard);
                    let record = a.state::<DownloadManager>().record(&id)?;
                    if let Ok(path) = files::owned_partial(&record) {
                        if path.exists() {
                            std::fs::remove_file(path).map_err(|e| e.to_string())?;
                        }
                    }
                    a.state::<DownloadManager>()
                        .update_saved(&a, &id, |t| t.status = "Cancelled".into())?;
                    return Ok(());
                }
                return Err("downloads.native_unavailable".into());
            }
            let core = OPERATIONS
                .with(|map| map.borrow().get(&id).map(|v| v.core.clone()))
                .ok_or("downloads.native_unavailable")?;
            let blocked = action == "keep"
                && a.state::<crate::downloads::security::Policy>().get()
                    == crate::downloads::security::Level::Block;
            match action.as_str() {
                "keep" if !blocked => confirm::keep(&a, &id)?,
                "pause" => unsafe {
                    core.Pause().map_err(|e| e.to_string())?;
                },
                "resume" => {
                    let mut can = Default::default();
                    unsafe {
                        core.CanResume(&mut can).map_err(|e| e.to_string())?;
                    }
                    if !can.as_bool() {
                        return Err("downloads.native_unavailable".into());
                    }
                    let already_held = OPERATIONS
                        .with(|m| m.borrow().get(&id).is_some_and(|v| v.permit.is_some()));
                    if !already_held {
                        let permit = a
                            .state::<DownloadManager>()
                            .slots
                            .clone()
                            .try_acquire_owned()
                            .map_err(|_| "downloads.slots_busy")?;
                        OPERATIONS.with(|m| {
                            if let Some(v) = m.borrow_mut().get_mut(&id) {
                                v.permit = Some(permit);
                            }
                        });
                    }
                    if let Err(error) = unsafe { core.Resume() } {
                        if !already_held {
                            OPERATIONS.with(|m| {
                                if let Some(v) = m.borrow_mut().get_mut(&id) {
                                    v.permit.take();
                                }
                            });
                        }
                        return Err(error.to_string());
                    }
                }
                "cancel" | "discard" | "keep" => {
                    let manager = a.state::<DownloadManager>();
                    let awaiting = manager.record(&id)?.task.status == DANGEROUS_STATUS;
                    confirm::settle(&id, confirm::Decision::Discard);
                    OPERATIONS.with(|map| {
                        map.borrow_mut().remove(&id);
                    });
                    unsafe {
                        core.Cancel().map_err(|e| e.to_string())?;
                    }
                    manager.native_capability(&a, &id, false, false);
                    if blocked || awaiting {
                        use crate::downloads::security::{BLOCKED, DISCARDED};
                        return manager.reject_risk(
                            &a,
                            &id,
                            if blocked { BLOCKED } else { DISCARDED },
                        );
                    }
                    manager.update_saved(&a, &id, |t| {
                        t.status = "Cancelled".into();
                        t.error = None;
                    })?;
                    let record = manager.record(&id)?;
                    if let Ok(path) = files::owned_partial(&record) {
                        crate::error_log::ignored(files::remove_partial(&path));
                    }
                }
                _ => return Err("downloads.not_available".into()),
            }
            Ok(())
        })();
        crate::error_log::ignored(send.send(result));
    })
    .map_err(|e| e.to_string())?;
    tokio::time::timeout(std::time::Duration::from_secs(5), receive)
        .await
        .map_err(|_| "downloads.native_unavailable")?
        .map_err(|e| e.to_string())?
}
pub fn cancel_view(app: &AppHandle, label: &str) {
    let a = app.clone();
    let label = label.to_owned();
    crate::error_log::ignored(app.run_on_main_thread_isolated(move || {
        let ids = OPERATIONS.with(|map| {
            map.borrow()
                .iter()
                .filter(|(_, v)| v.label == label)
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>()
        });
        for id in ids {
            let awaiting = a
                .state::<DownloadManager>()
                .record(&id)
                .is_ok_and(|record| record.task.status == DANGEROUS_STATUS);
            confirm::settle(&id, confirm::Decision::Discard);
            if let Some(v) = OPERATIONS.with(|map| map.borrow_mut().remove(&id)) {
                unsafe {
                    crate::error_log::ignored(v.core.Cancel());
                }
                let manager = a.state::<DownloadManager>();
                manager.native_capability(&a, &id, false, false);
                if awaiting {
                    crate::error_log::ignored(manager.reject_risk(
                        &a,
                        &id,
                        crate::downloads::security::DISCARDED,
                    ));
                    continue;
                }
                crate::error_log::ignored(manager.update_saved(&a, &id, |t| {
                    t.status = "Interrupted".into();
                    t.error = Some("downloads.native_unavailable".into());
                }));
            }
        }
    }));
}

/// Called off the UI thread, only after explicit shutdown approval.
pub(crate) fn stop_for_exit(
    app: &AppHandle,
    deadline: crate::shutdown::Deadline,
) -> Result<(), String> {
    let (send, receive) = std::sync::mpsc::channel();
    let a = app.clone();
    app.run_on_main_thread_isolated(move || {
        let result = (|| {
            deadline.check()?;
            let ids = OPERATIONS.with(|m| m.borrow().keys().cloned().collect::<Vec<_>>());
            for id in ids {
                deadline.check()?;
                let Some(operation) = OPERATIONS.with(|m| m.borrow_mut().remove(&id)) else {
                    continue;
                };
                let manager = a.state::<DownloadManager>();
                let awaiting = manager.record(&id)?.task.status == DANGEROUS_STATUS;
                confirm::settle(&id, confirm::Decision::Discard);
                unsafe {
                    operation.core.Cancel().map_err(|e| e.to_string())?;
                }
                manager.native_capability(&a, &id, false, false);
                if awaiting {
                    manager.reject_risk(&a, &id, crate::downloads::security::DISCARDED)?;
                    continue;
                }
                manager.update_saved(&a, &id, |t| {
                    t.status = "Interrupted".into();
                    t.error = Some("downloads.native_unavailable".into());
                })?;
            }
            Ok(())
        })();
        crate::error_log::ignored(send.send(result));
    })
    .map_err(|e| e.to_string())?;
    receive
        .recv_timeout(Duration::from_secs(5))
        .map_err(|e| e.to_string())?
}
