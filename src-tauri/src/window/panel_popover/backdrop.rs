use super::{Panel, Popover, QuickSettings};
use crate::state::{
    browser_state::{BrowserState, ViewportBounds},
    tab_model::webview_label_for_tab,
};
use crate::window::{tab_hover_card::capture::thumbnail, viewport::visible_bounds_in};
use serde::Serialize;
use std::collections::HashMap;
use tauri::{AppHandle, Manager};

pub(super) fn enabled(theme: &HashMap<String, String>) -> bool {
    theme
        .get("--modal-surface-filter")
        .is_some_and(|value| value.starts_with("blur("))
        && theme
            .get("--modal-surface-blur")
            .and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse::<f64>().ok())
            .is_some_and(|value| value >= 1.0)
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

fn still_current(app: &AppHandle, session_id: u64, revision: u64) -> bool {
    app.state::<Popover<QuickSettings>>()
        .0
        .guard()
        .session
        .as_ref()
        .filter(|session| session.id == session_id && !session.closing)
        .and_then(|session| session.backdrop.as_ref())
        .is_some_and(|backdrop| backdrop.revision == revision)
}

pub(super) fn capture(app: AppHandle, window_id: String, session_id: u64, request: Request) {
    tauri::async_runtime::spawn(async move {
        let mut tiles = Vec::new();
        for (tab_id, bounds) in &request.panes {
            if !still_current(&app, session_id, request.revision) {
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
                Ok(_) => crate::error_log::warn(
                    "Quick Settings backdrop capture exceeded the size limit",
                ),
                Err(error) => {
                    crate::error_log::warn(&format!("Quick Settings backdrop capture: {error}"))
                }
            }
        }
        if tiles.is_empty() || !still_current(&app, session_id, request.revision) {
            return;
        }
        let state = app.state::<BrowserState>();
        match visible_bounds_in(&state, &window_id) {
            Ok(panes) if panes == request.panes => {}
            Ok(_) => return,
            Err(error) => {
                crate::error_log::warn(&format!(
                    "Quick Settings backdrop geometry changed: {error}"
                ));
                return;
            }
        }
        let Some(panel) = app
            .get_webview(QuickSettings::LABEL)
            .filter(|panel| panel.window().label() == window_id)
        else {
            return;
        };
        match serde_json::to_string(&tiles) {
            Ok(payload) => crate::error_log::ignored(panel.eval(format!(
                "window.__sparkSetQuickSettingsBackdrop?.({session_id},{},{payload});",
                request.revision
            ))),
            Err(error) => {
                crate::error_log::warn(&format!("Quick Settings backdrop payload: {error}"))
            }
        }
    });
}
