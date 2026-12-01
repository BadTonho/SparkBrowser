//! Caret browsing, switched with F7. The state lasts for the session and covers every content tab.
//!
//! Linux uses WebKitGTK's native setting. WebView2 has no setting for it and its own F7 does nothing,
//! so on Windows `caret_browsing.js` moves the selection and draws the caret.

#[cfg(target_os = "linux")]
use crate::isolate::PlatformAccess as _;
use crate::state::browser_state::BrowserState;
use tauri::{AppHandle, Manager};

pub(super) fn toggle(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let previous = state.policies().caret_browsing_enabled();
    let enabled = !previous;
    let labels = app
        .webviews()
        .into_keys()
        .filter_map(|label| {
            label
                .starts_with(crate::window::webview_manager::CONTENT_WEBVIEW_PREFIX)
                .then_some(label)
        })
        .collect::<Vec<_>>();
    let mut applied: Vec<String> = Vec::new();

    for label in labels {
        if let Err(error) = apply_to_webview(app, &label, enabled) {
            for applied_label in applied {
                crate::error_log::ignored(apply_to_webview(app, &applied_label, previous));
            }
            return Err(error);
        }
        applied.push(label);
    }

    state.policies().set_caret_browsing_enabled(enabled);
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn apply_to_webview(app: &AppHandle, label: &str, enabled: bool) -> Result<(), String> {
    let Some(webview) = app.get_webview(label) else {
        return Ok(());
    };

    webview
        .with_webview_isolated(move |platform| {
            use webkit2gtk::{SettingsExt, WebViewExt};
            if let Some(settings) = platform.inner().settings() {
                settings.set_enable_caret_browsing(enabled);
            }
        })
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
fn page_token(bridge_token: &str) -> String {
    crate::security::bridge::channel_token(bridge_token, "caret-browsing")
}

/// The page script of one tab. It starts switched off; `loaded` brings a new document up to date.
#[cfg(windows)]
pub(super) fn initializer(bridge_token: &str) -> String {
    include_str!("caret_browsing.js").replace(
        "__CARET_TOKEN__",
        &serde_json::to_string(&page_token(bridge_token)).expect("token serializable"),
    )
}

#[cfg(windows)]
fn switch(view: &tauri::Webview, bridge_token: &str, enabled: bool) -> Result<(), String> {
    let token = serde_json::to_string(&page_token(bridge_token)).map_err(|e| e.to_string())?;
    view.eval(format!(
        "window.__sparkSetCaretBrowsing?.({token}, {enabled});"
    ))
    .map_err(|e| e.to_string())
}

#[cfg(windows)]
pub(super) fn apply_to_webview(app: &AppHandle, label: &str, enabled: bool) -> Result<(), String> {
    // Copied out so the lock is released before the web view is called.
    let token = app
        .state::<BrowserState>()
        .security()
        .keyboard_bridge_tokens()
        .lock()
        .map_err(|e| e.to_string())?
        .get(label)
        .cloned();
    match (app.get_webview(label), token) {
        (Some(view), Some(token)) => switch(&view, &token, enabled),
        _ => Ok(()),
    }
}

#[cfg(windows)]
pub(super) fn loaded(view: &tauri::Webview, state: &BrowserState, bridge_token: &str) {
    if state.policies().caret_browsing_enabled() {
        crate::error_log::ignored(switch(view, bridge_token, true));
    }
}
