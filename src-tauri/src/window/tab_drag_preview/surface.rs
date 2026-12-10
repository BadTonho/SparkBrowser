//! The click-through window that draws the dragged tab over the browser window (Windows). It is as
//! large as the browser window, so once no tab has been dragged for a while it is destroyed rather
//! than kept hidden; the next drag creates it again.
use crate::isolate::MainThread as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl, WindowBuilder};

const LABEL: &str = "tab-drag-preview";
const DESTROY_AFTER: Duration = Duration::from_secs(60);

/// Changes on every paint and hide, so a delayed destroy knows a drag happened since.
static GENERATION: AtomicU64 = AtomicU64::new(0);

static OWNER: crate::sync::Mutex<String> = crate::sync::Mutex::new(String::new());

fn owner_of(_app: &AppHandle) -> String {
    OWNER.lock().map(|owner| owner.clone()).unwrap_or_default()
}

fn set_owner(_app: &AppHandle, window_id: &str) {
    if let Ok(mut owner) = OWNER.lock() {
        *owner = window_id.to_string();
    }
}

pub fn hide(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(window) = app.get_window(LABEL) else {
        return;
    };
    crate::error_log::ignored(visibility(&window, None));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DESTROY_AFTER).await;
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Some(window) = app.get_window(LABEL) {
            crate::error_log::ignored(window.destroy());
        }
    });
}

// Showing an owned preview must preserve the shell's real pointer capture.
#[cfg(windows)]
fn visibility(window: &tauri::Window, revision: Option<u64>) -> Result<(), String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    let app = window.app_handle().clone();
    window
        .run_on_main_thread_isolated(move || {
            if revision.is_some_and(|revision| !super::paint_is_current(&app, revision)) {
                return;
            }
            #[link(name = "user32")]
            unsafe extern "system" {
                fn ShowWindow(window: *mut std::ffi::c_void, command: i32) -> i32;
            }
            unsafe {
                ShowWindow(
                    handle as *mut std::ffi::c_void,
                    if revision.is_some() { 4 } else { 0 },
                );
            }
        })
        .map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn visibility(window: &tauri::Window, revision: Option<u64>) -> Result<(), String> {
    let target = window.clone();
    window
        .run_on_main_thread_isolated(move || {
            if revision
                .is_some_and(|revision| !super::paint_is_current(target.app_handle(), revision))
            {
                return;
            }
            if revision.is_some() {
                crate::error_log::ignored(target.show());
            } else {
                crate::error_log::ignored(target.hide());
            }
        })
        .map_err(|e| e.to_string())
}

pub fn paint(app: &AppHandle, window_id: &str, payload: &serde_json::Value) -> Result<(), String> {
    let revision = payload["revision"]
        .as_u64()
        .ok_or("Missing preview paint revision")?;
    if !super::paint_is_current(app, revision) {
        return Ok(());
    }
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let main = app
        .get_window(window_id)
        .ok_or("Browser window not found")?;
    // The preview is owned by the window it is drawn over; dragging in another window moves it.
    if let Some(existing) = app.get_window(LABEL) {
        if existing.is_visible().is_ok() && owner_of(app) != window_id {
            crate::error_log::ignored(existing.destroy());
        }
    }
    set_owner(app, window_id);
    if main.is_minimized().map_err(|e| e.to_string())? {
        hide(app);
        return Ok(());
    }
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let origin = main.inner_position().map_err(|e| e.to_string())?;
    let size = main.inner_size().map_err(|e| e.to_string())?;
    let logical = size.to_logical::<f64>(scale);
    let window = if let Some(window) = app.get_window(LABEL) {
        window
    } else {
        let document = app
            .get_webview(window_id)
            .ok_or("Browser shell not found")?
            .url()
            .map_err(|e| e.to_string())?
            .join("/tab-drag-preview.html")
            .map_err(|e| e.to_string())?;
        let window = WindowBuilder::new(app, LABEL)
            .title("Spark split preview")
            .parent(&main)
            .map_err(|e| e.to_string())?
            .decorations(false)
            .transparent(true)
            .resizable(false)
            .shadow(false)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .visible(false)
            .inner_size(logical.width, logical.height)
            .build()
            .map_err(|e| e.to_string())?;
        if let Err(error) = window.add_child(
            crate::window::create_webview_builder(
                LABEL,
                WebviewUrl::App("tab-drag-preview.html".into()),
            )
            .transparent(true)
            .focused(false)
            .on_navigation(crate::isolate::navigation(move |url| {
                crate::security::documents::same_document(url, &document)
            })),
            LogicalPosition::new(0.0, 0.0),
            logical,
        ) {
            crate::error_log::ignored(window.destroy());
            return Err(error.to_string());
        }
        if let Some(view) = app.get_webview(LABEL) {
            crate::security::harden(app, &view, true)?;
        }
        if let Err(error) = window.set_ignore_cursor_events(true) {
            crate::error_log::ignored(window.destroy());
            return Err(error.to_string());
        }
        window
    };
    if window.outer_position().map_err(|e| e.to_string())? != origin {
        window.set_position(origin).map_err(|e| e.to_string())?;
    }
    if window.inner_size().map_err(|e| e.to_string())? != size {
        window.set_size(size).map_err(|e| e.to_string())?;
    }
    let view = app
        .get_webview(LABEL)
        .ok_or("Split preview WebView not found")?;
    let bounds = Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(logical.width, logical.height).into(),
    };
    if view.size().map_err(|e| e.to_string())? != size {
        view.set_bounds(bounds).map_err(|e| e.to_string())?;
    }
    view.eval(format!("(() => {{ const data={payload}; let attempts=0; const paint=()=>{{if(window.setDragPreview)window.setDragPreview(data);else if(++attempts<120)setTimeout(paint,16);}};paint(); }})();")).map_err(|e| e.to_string())?;
    visibility(&window, Some(revision))
}
