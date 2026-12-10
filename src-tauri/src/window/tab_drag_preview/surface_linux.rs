//! The split preview on Linux: a web view layered over the whole browser window.
//!
//! It cannot be a window of its own, as on Windows: Wayland lets an application neither place it
//! nor keep it from taking the focus, and losing the focus cancels the tab drag. The pointer stays
//! with the shell, which received the button press, until the button is released.
use crate::window::{linux_layout, overlay_host};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, Manager, WebviewUrl};

const LABEL: &str = "tab-drag-preview";
const DOCUMENT: &str = "tab-drag-preview.html";
const DESTROY_AFTER: Duration = Duration::from_secs(60);

/// Changes on every paint and hide, so a delayed close knows a drag happened since.
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn hide(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    crate::error_log::ignored(linux_layout::set_visible(app, LABEL, false));
    if app.get_webview(LABEL).is_none() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DESTROY_AFTER).await;
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Some(view) = app.get_webview(LABEL) {
            crate::error_log::ignored(view.close());
            linux_layout::remove_child(&app, LABEL);
        }
    });
}

fn create(
    app: &AppHandle,
    main: &tauri::Window,
    window_id: &str,
    size: tauri::LogicalSize<f64>,
) -> Result<(), String> {
    let document = app
        .get_webview(window_id)
        .ok_or("Browser shell not found")?
        .url()
        .map_err(|e| e.to_string())?
        .join(&format!("/{DOCUMENT}"))
        .map_err(|e| e.to_string())?;
    let view = main
        .add_child(
            crate::window::create_webview_builder(LABEL, WebviewUrl::App(DOCUMENT.into()))
                .transparent(true)
                .focused(false)
                .on_navigation(crate::isolate::navigation(move |url| {
                    crate::security::documents::same_document(url, &document)
                })),
            LogicalPosition::new(0.0, 0.0),
            size,
        )
        .map_err(|e| e.to_string())?;
    // A new child starts in the box of the shell; move it to the overlay layer, still hidden.
    let ready = linux_layout::update_bounds(
        app,
        LABEL,
        0,
        0,
        size.width as i32,
        size.height as i32,
        false,
    )
    .and_then(|()| crate::security::harden(app, &view, true));
    if ready.is_err() {
        crate::error_log::ignored(view.close());
        linux_layout::remove_child(app, LABEL);
    }
    ready
}

pub fn paint(app: &AppHandle, window_id: &str, payload: &serde_json::Value) -> Result<(), String> {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let revision = payload["revision"]
        .as_u64()
        .ok_or("Missing preview paint revision")?;
    if !super::paint_is_current(app, revision) {
        return Ok(());
    }
    let main = app
        .get_window(window_id)
        .ok_or("Browser window not found")?;
    if main.is_minimized().map_err(|e| e.to_string())? {
        hide(app);
        return Ok(());
    }
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let size = main
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    if !overlay_host::reuse(app, LABEL, window_id) {
        create(app, &main, window_id, size)?;
    }
    app.get_webview(LABEL)
        .ok_or("Split preview WebView not found")?
        .eval(format!("(() => {{ const data={payload}; let attempts=0; const paint=()=>{{if(window.setDragPreview)window.setDragPreview(data);else if(++attempts<120)setTimeout(paint,16);}};paint(); }})();"))
        .map_err(|e| e.to_string())?;
    if !super::paint_is_current(app, revision) {
        return Ok(());
    }
    linux_layout::update_bounds(
        app,
        LABEL,
        0,
        0,
        size.width as i32,
        size.height as i32,
        true,
    )?;
    linux_layout::raise_passive(app, LABEL)
}
