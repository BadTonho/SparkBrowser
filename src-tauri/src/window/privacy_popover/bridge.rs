use super::{action, current, PrivacyPopover};
use crate::state::browser_state::BrowserState;
use tauri::{AppHandle, Manager, Url};

/// Child content pages have no IPC grants. Only this WebView's authenticated
/// navigation callback can forward the two fixed popover actions to the shell.
pub(super) fn navigation(app: &AppHandle, url: &Url) {
    if url.scheme() != "spark-internal" || url.host_str() != Some("privacy-popover") {
        return;
    }
    let Some(parameters) =
        crate::security::bridge::query(url, &["token", "sequence", "value", "reason"])
    else {
        return;
    };
    let query = |name: &str| parameters.get(name).cloned();
    let Some(sequence) = query("sequence").and_then(|value| value.parse::<u64>().ok()) else {
        return;
    };
    let value = query("value").and_then(|value| value.parse::<bool>().ok());
    if parameters.contains_key("value") && value.is_none() {
        return;
    }
    let service = app.state::<PrivacyPopover>();
    let Ok(mut inner) = service.0.lock() else {
        return;
    };
    let Some(session) = inner.session.as_mut() else {
        return;
    };
    if session.closing
        || query("token").as_deref() != Some(&session.token)
        || sequence <= session.sequence
        || !current(app, &app.state::<BrowserState>(), session)
    {
        return;
    }
    let name = url.path().trim_matches('/');
    let reason = query("reason").unwrap_or_default();
    let is_bool_action = matches!(
        name,
        "shield"
            | "auto-skip"
            | "site-shields"
            | "site-trackers"
            | "site-scripts"
            | "site-fingerprinting"
            | "site-forget"
    );
    let is_cookie_action = name == "site-cookies"
        && matches!(
            reason.as_str(),
            "block_third_party" | "allow_all" | "block_all"
        );
    let is_nav_action = matches!(name, "open-filter-lists" | "open-global-settings");
    let is_dismiss =
        name == "dismiss" && matches!(reason.as_str(), "escape" | "tab" | "outside" | "trigger");
    if !(is_bool_action || is_cookie_action || is_nav_action || is_dismiss) {
        return;
    }
    if is_bool_action && (session.presentation.busy || value.is_none()) {
        return;
    }
    if is_cookie_action && session.presentation.busy {
        return;
    }
    session.sequence = sequence;
    session.closing = is_dismiss || is_nav_action;
    let event = action(session, name, value, &reason);
    drop(inner);
    // The shell hides the WebView after delivery, rather than interrupting its
    // own navigation callback, and applies only these fixed privacy actions.
    crate::error_log::ignored(crate::window::overlay_host::emit_to_host(
        app,
        super::LABEL,
        "privacy-popover-action",
        event,
    ));
}
