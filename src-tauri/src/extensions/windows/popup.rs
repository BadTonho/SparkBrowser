//! The Windows side of extension popups: measuring the page, showing the window and closing it.
use super::{reply, Reply};
use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::sync::Arc;
use tauri::{AppHandle, Manager, Webview};
use windows_core::PCWSTR;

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
/// Ticks without a size change after which the popup counts as settled.
const SETTLED_AFTER: u32 = 10;

/// Whether to measure the popup on `tick`: on every tick until it is shown, every other tick while
/// its size changed lately (popups often grow after loading their data), then once a second.
fn measure_now(tick: u32, shown: bool, last_change: u32) -> bool {
    !shown
        || (tick - last_change < SETTLED_AFTER && tick.is_multiple_of(2))
        || tick.is_multiple_of(5)
}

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
    Ok(size.and_then(|[width, height]| super::super::popup::clamp_size(width, height)))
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
    placement: super::super::popup::Placement,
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
        let mut last_change = 0u32;
        for tick in 0u32.. {
            tokio::time::sleep(POPUP_TICK).await;
            // A newer popup replaced this one, or this one was closed.
            if super::super::popup::current_label().as_deref() != Some(window.label()) {
                crate::error_log::ignored(window.destroy());
                return;
            }
            let current = match app.get_window(window.label()) {
                Some(current) => current,
                None => return,
            };
            if measure_now(tick, shown, last_change) {
                match measure_popup(placement.view()).await {
                    Ok(Some(measured)) if size != Some(measured) => {
                        last_change = tick;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settled_popup_is_measured_less_often() {
        let measured = |from: u32, to: u32, shown: bool, last_change: u32| {
            (from..to)
                .filter(|tick| measure_now(*tick, shown, last_change))
                .count()
        };
        // Every tick before it is shown.
        assert_eq!(measured(0, 5, false, 0), 5);
        // Every other tick just after a change.
        assert_eq!(measured(20, 30, true, 20), 6);
        // Once a second (every fifth tick of 200 ms) once settled.
        assert_eq!(measured(40, 50, true, 20), 2);
    }
}
