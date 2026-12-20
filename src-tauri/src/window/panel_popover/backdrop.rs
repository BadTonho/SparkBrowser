use super::{Panel, Popover};
use crate::state::{
    browser_state::{BrowserState, ViewportBounds},
    tab_model::webview_label_for_tab,
};
use crate::window::{tab_hover_card::capture::thumbnail, viewport::visible_bounds_in};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Manager};

fn blur_at_least_one_px(theme: &HashMap<String, String>, key: &str) -> bool {
    theme
        .get(key)
        .and_then(|value| value.strip_suffix("px"))
        .and_then(|value| value.parse::<f64>().ok())
        .is_some_and(|value| value >= 1.0)
}

pub(super) fn enabled(theme: &HashMap<String, String>, include_overlay_blur: bool) -> bool {
    // A fully opaque panel cannot reveal the captured page. Dialog blur
    // outside the panel is an independent preference.
    let opaque = theme
        .get("--modal-surface-opacity")
        .and_then(|value| value.parse::<f64>().ok())
        .is_some_and(|value| value >= 1.0);
    let modal_blur = !opaque
        && theme
            .get("--modal-surface-filter")
            .is_some_and(|value| value.starts_with("blur("))
        && blur_at_least_one_px(theme, "--modal-surface-blur");
    modal_blur || (include_overlay_blur && blur_at_least_one_px(theme, "--overlay-backdrop-blur"))
}

#[derive(Clone)]
pub(super) struct Request {
    pub(super) revision: u64,
    pub(super) panes: Vec<(String, ViewportBounds)>,
}

impl Request {
    pub(super) fn new(
        state: &BrowserState,
        window_id: &str,
        revision: u64,
    ) -> Result<Self, String> {
        Ok(Self {
            revision,
            panes: visible_bounds_in(state, window_id)?,
        })
    }
}

#[derive(Serialize)]
struct Tile {
    bounds: ViewportBounds,
    image: String,
}

fn still_current<P: Panel>(app: &AppHandle, session_id: u64, revision: u64) -> bool {
    app.state::<Popover<P>>()
        .0
        .guard()
        .session
        .as_ref()
        .filter(|session| session.id == session_id && !session.closing)
        .and_then(|session| session.backdrop.as_ref())
        .is_some_and(|backdrop| backdrop.revision == revision)
}

pub(super) fn capture<P: Panel>(
    app: AppHandle,
    window_id: String,
    session_id: u64,
    request: Request,
) {
    let Some(setter) = P::BACKDROP_SETTER else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let mut tiles = Vec::new();
        for (tab_id, bounds) in &request.panes {
            if !still_current::<P>(&app, session_id, request.revision) {
                return;
            }
            let Some(view) = app.get_webview(&webview_label_for_tab(tab_id)) else {
                continue;
            };
            match thumbnail(&view).await {
                Ok(image) if image.len() <= 850_000 => tiles.push(Tile {
                    bounds: *bounds,
                    image,
                }),
                Ok(_) => crate::error_log::warn(&format!(
                    "{} backdrop capture exceeded the size limit",
                    P::HOST
                )),
                Err(error) => {
                    crate::error_log::warn(&format!("{} backdrop capture: {error}", P::HOST))
                }
            }
        }
        if tiles.is_empty() || !still_current::<P>(&app, session_id, request.revision) {
            return;
        }
        let state = app.state::<BrowserState>();
        match visible_bounds_in(&state, &window_id) {
            Ok(panes) if panes == request.panes => {}
            Ok(_) => return,
            Err(error) => {
                crate::error_log::warn(&format!("{} backdrop geometry changed: {error}", P::HOST));
                return;
            }
        }
        let Some(panel) = app
            .get_webview(P::LABEL)
            .filter(|panel| panel.window().label() == window_id)
        else {
            return;
        };
        match serde_json::to_string(&tiles) {
            Ok(payload) => crate::error_log::ignored(panel.eval(format!(
                "window.{setter}?.({session_id},{},{payload});",
                request.revision
            ))),
            Err(error) => crate::error_log::warn(&format!("{} backdrop payload: {error}", P::HOST)),
        }
    });
}
