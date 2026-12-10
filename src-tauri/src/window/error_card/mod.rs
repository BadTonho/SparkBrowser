//! The error notification card. Pages are drawn above the interface, so a card drawn by the shell
//! would stay hidden behind them: it lives in its own small web view, in the bottom-right corner of
//! the window, sized to its content so the rest of the page stays clickable. Each browser window has
//! its own, and the shell that owns it decides what it shows.
mod bridge;

use super::webview_manager::create_internal_bridge_token;
use crate::sync::Mutex;
use std::collections::HashMap;
#[cfg_attr(target_os = "linux", allow(unused_imports))]
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Rect, WebviewUrl};

const PREFIX: &str = "error-card-";
const WIDTH: f64 = 380.0;
const MARGIN: f64 = 16.0;
/// Size before the page reports how tall its cards are. The view stays hidden until then.
const INITIAL_HEIGHT: f64 = 200.0;

struct Session {
    token: String,
    sequence: u64,
    height: Option<f64>,
}

#[derive(Default)]
pub struct ErrorCard(Mutex<HashMap<String, Session>>);

fn label(window_id: &str) -> String {
    format!("{PREFIX}{window_id}")
}

/// Position and size inside a window of the given logical size: `(x, y, width, height)`.
fn corner(window_width: f64, window_height: f64, content_height: f64) -> (f64, f64, f64, f64) {
    let width = WIDTH.min(window_width - 2.0 * MARGIN).max(1.0);
    let height = content_height.min(window_height - 2.0 * MARGIN).max(1.0);
    (
        (window_width - width - MARGIN).max(0.0),
        (window_height - height - MARGIN).max(0.0),
        width,
        height,
    )
}

fn ensure_webview(app: &AppHandle, window_id: &str) -> Result<(), String> {
    let label = label(window_id);
    if app.get_webview(&label).is_some() {
        return Ok(());
    }
    let window = app.get_window(window_id).ok_or("windows.not_found")?;
    let document = app
        .get_webview(window_id)
        .ok_or("Browser shell not found")?
        .url()
        .map_err(|e| e.to_string())?
        .join("/error-card.html")
        .map_err(|e| e.to_string())?;
    let callback_app = app.clone();
    let callback_window = window_id.to_string();
    let view = window
        .add_child(
            crate::window::create_webview_builder(
                &label,
                WebviewUrl::App("error-card.html".into()),
            )
            .transparent(true)
            .focused(false)
            .on_navigation(crate::isolate::navigation(move |url| {
                if url.scheme() == "spark-internal" {
                    bridge::navigation(&callback_app, &callback_window, url);
                    return false;
                }
                crate::security::documents::same_document(url, &document)
            })),
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(WIDTH, INITIAL_HEIGHT),
        )
        .map_err(|e| e.to_string())?;
    crate::security::harden(app, &view, true)?;
    view.hide().map_err(|e| e.to_string())
}

/// Puts the card of one window in its corner and above the pages. It is hidden while a page of
/// that window is in fullscreen.
fn place(app: &AppHandle, window_id: &str) -> Result<(), String> {
    // Copied before asking the window anything: getters wait for the interface thread.
    let height = app
        .state::<ErrorCard>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .get(window_id)
        .and_then(|session| session.height);
    let label = label(window_id);
    let (Some(height), Some(view), Some(window)) =
        (height, app.get_webview(&label), app.get_window(window_id))
    else {
        return Ok(());
    };
    if super::fullscreen::all(app)
        .iter()
        .any(|(_, window)| window == window_id)
    {
        return view.hide().map_err(|e| e.to_string());
    }
    let size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(window.scale_factor().map_err(|e| e.to_string())?);
    let (x, y, width, height) = corner(size.width, size.height, height);
    #[cfg(target_os = "linux")]
    super::linux_layout::update_bounds(
        app,
        &label,
        x as i32,
        y as i32,
        width as i32,
        height as i32,
        true,
    )?;
    #[cfg(not(target_os = "linux"))]
    view.set_bounds(Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width, height).into(),
    })
    .map_err(|e| e.to_string())?;
    crate::window::show_overlay_webview(&view)
}

/// Keeps every open card in its corner after the window or its pages change.
pub fn sync(app: &AppHandle) -> Result<(), String> {
    let windows: Vec<String> = app
        .state::<ErrorCard>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .keys()
        .cloned()
        .collect();
    for window_id in windows {
        place(app, &window_id)?;
    }
    Ok(())
}

/// Forgets the card of a window that is going away.
pub fn forget(app: &AppHandle, window_id: &str) {
    if let Ok(mut sessions) = app.state::<ErrorCard>().0.lock() {
        sessions.remove(window_id);
    }
}

/// Closes a card whose web view failed, so the next update creates it again.
pub fn discard(app: &AppHandle, label: &str) {
    let Some(window_id) = label.strip_prefix(PREFIX) else {
        return;
    };
    forget(app, window_id);
    if let Some(view) = app.get_webview(label) {
        crate::error_log::ignored(view.close());
    }
    #[cfg(target_os = "linux")]
    super::linux_layout::remove_child(app, label);
}

/// Shows `presentation` in the card of `window_id`, or hides the card when there is none.
pub fn set(
    app: &AppHandle,
    window_id: &str,
    presentation: Option<serde_json::Value>,
) -> Result<(), String> {
    let label = label(window_id);
    let Some(mut payload) = presentation else {
        forget(app, window_id);
        if let Some(view) = app.get_webview(&label) {
            view.hide().map_err(|e| e.to_string())?;
            release_later(app, window_id);
        }
        return Ok(());
    };
    if !payload.is_object() {
        return Err("Invalid error card presentation".into());
    }
    let token = app
        .state::<ErrorCard>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .entry(window_id.to_string())
        .or_insert_with(|| Session {
            token: create_internal_bridge_token(),
            sequence: 0,
            height: None,
        })
        .token
        .clone();
    payload["token"] = token.into();
    let result = (|| {
        ensure_webview(app, window_id)?;
        let view = app
            .get_webview(&label)
            .ok_or("Error card WebView not found")?;
        view.eval(format!("(() => {{ const payload = {payload}; let attempts = 0; const update = () => {{ if (window.__sparkSetErrorCard) window.__sparkSetErrorCard(payload); else if (++attempts < 120) setTimeout(update, 16); }}; update(); }})();")).map_err(|e| e.to_string())?;
        place(app, window_id)
    })();
    if result.is_err() {
        forget(app, window_id);
    }
    result
}

/// Gives the card's web view back once no card was shown in its window for a while. `set` can run on
/// the interface thread, so the release does not take the creation lock; it asks again, on that
/// thread, whether a card is shown before closing.
fn release_later(app: &AppHandle, window_id: &str) {
    let window = window_id.to_string();
    super::overlay_idle::schedule(
        app,
        &label(window_id),
        super::overlay_idle::RETAIN,
        super::overlay_idle::Creation::Free,
        move |app| {
            app.state::<ErrorCard>()
                .0
                .lock()
                .map_or(true, |sessions| sessions.contains_key(&window))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_sits_in_the_bottom_right_corner() {
        assert_eq!(corner(1000.0, 800.0, 120.0), (604.0, 664.0, 380.0, 120.0));
    }

    #[test]
    fn a_small_window_limits_the_card() {
        assert_eq!(corner(300.0, 200.0, 900.0), (16.0, 16.0, 268.0, 168.0));
    }
}
