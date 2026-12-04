//! The hover card on Linux: a small web view layered inside the browser window, above its pages.
//!
//! Wayland does not let an application place a window of its own (the compositor centres it), so
//! the card cannot be a separate window as on Windows. As there, its content is cleared at once
//! when it closes, it is hidden a moment later and destroyed after a longer idle time.
use super::placement::{place, window_size, MARGIN};
use super::{Anchor, Placement};
use crate::window::{linux_layout, overlay_host};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, Manager, WebviewUrl};

const LABEL: &str = "tab-hover-card";
const DOCUMENT: &str = "tab-hover-card.html";
const HIDE_AFTER: Duration = Duration::from_millis(500);
const DESTROY_AFTER: Duration = Duration::from_secs(60);

/// Changes on every show and hide, so a delayed hide or destroy knows it is out of date.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Clears the card now, hides it shortly after and destroys it after a longer idle time.
pub fn hide(app: &AppHandle) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(view) = app.get_webview(LABEL) else {
        return;
    };
    crate::error_log::ignored(view.eval("window.hideTabHoverCard && window.hideTabHoverCard();"));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(HIDE_AFTER).await;
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        crate::error_log::ignored(linux_layout::set_visible(&app, LABEL, false));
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

fn create(app: &AppHandle, main: &tauri::Window, window_id: &str) -> Result<(), String> {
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
            window_size(),
        )
        .map_err(|e| e.to_string())?;
    // A new child starts in the box of the shell; move it to the overlay layer, still hidden.
    let size = window_size();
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

pub fn paint(
    app: &AppHandle,
    window_id: &str,
    payload: &mut serde_json::Value,
    placement: Placement,
    anchor: Anchor,
) -> Result<(), String> {
    let revision = payload["revision"]
        .as_u64()
        .ok_or("Missing hover card revision")?;
    if !super::paint_is_current(app, revision) {
        return Ok(());
    }
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let main = app
        .get_window(window_id)
        .ok_or("Browser window not found")?;
    if main.is_minimized().map_err(|e| e.to_string())? {
        hide(app);
        return Ok(());
    }
    if !overlay_host::reuse(app, LABEL, window_id) {
        create(app, &main, window_id)?;
    }
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let view = main
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let (left, top) = place(anchor, placement, view.width, view.height);
    // The web view cannot start outside the window; the card moves with it.
    let x = (left - MARGIN).max(0.0).round();
    let y = (top - MARGIN).max(0.0).round();
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("cardLeft".into(), serde_json::json!(x + MARGIN));
        obj.insert("cardTop".into(), serde_json::json!(y + MARGIN));
    }
    app.get_webview(LABEL)
        .ok_or("Tab preview WebView not found")?
        .eval(format!("(() => {{ const data={payload}; let attempts=0; const paint=()=>{{if(window.setTabHoverCard)window.setTabHoverCard(data);else if(++attempts<120)setTimeout(paint,16);}};paint(); }})();"))
        .map_err(|e| e.to_string())?;
    if !super::paint_is_current(app, revision) {
        return Ok(());
    }
    let size = window_size();
    linux_layout::update_bounds(
        app,
        LABEL,
        x as i32,
        y as i32,
        size.width as i32,
        size.height as i32,
        true,
    )?;
    linux_layout::raise_passive(app, LABEL)
}
