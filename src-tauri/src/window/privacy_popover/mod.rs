mod bridge;

use super::webview_manager::create_internal_bridge_token;
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use serde::{Deserialize, Serialize};
#[cfg_attr(target_os = "linux", allow(unused_imports))]
use tauri::{AppHandle, LogicalPosition, Manager, Rect, WebviewUrl};

pub const LABEL: &str = "privacy-popover-webview";

#[derive(Clone, Deserialize, Serialize)]
pub struct Anchor {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    #[serde(default, rename = "rightRail")]
    right_rail: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    background: String,
    border: String,
    accent: String,
    #[serde(default)]
    shadow: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    muted: String,
    #[serde(default)]
    accent_fg: String,
    #[serde(default)]
    row_bg: String,
    #[serde(default)]
    row_border: String,
    #[serde(default)]
    scheme: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
    tab_id: String,
    url: String,
    anchor: Anchor,
    shield: bool,
    auto_skip: bool,
    busy: bool,
    error: String,
    blocked: String,
    adblock_label: String,
    auto_skip_label: String,
    description: String,
    label: String,
    locale: String,
    theme: Theme,
    #[serde(default)]
    site_host: Option<String>,
    #[serde(default)]
    site_blocked_count: u64,
    #[serde(default)]
    site_protection: Option<crate::privacy::site_protections::SiteProtection>,
    #[serde(default)]
    strings: Option<serde_json::Value>,
}

struct Session {
    id: u64,
    token: String,
    workspace: String,
    presentation: Presentation,
    sequence: u64,
    closing: bool,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    closed_session: u64,
}

#[derive(Default)]
pub struct PrivacyPopover(Mutex<Inner>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Action {
    session_id: u64,
    tab_id: String,
    url: String,
    action: String,
    value: Option<bool>,
    reason: String,
}

fn blocked(state: &BrowserState) -> bool {
    state
        .surfaces()
        .is_overlay_open()
        .lock()
        .map_or(true, |v| *v)
        || state
            .surfaces()
            .workspace_switcher_open()
            .lock()
            .map_or(true, |v| *v)
        || state
            .surfaces()
            .bookmark_context_menu_open()
            .lock()
            .map_or(true, |v| *v)
}

fn current(_app: &AppHandle, state: &BrowserState, session: &Session) -> bool {
    !blocked(state)
        && state.is_active_tab(&session.presentation.tab_id)
        && state
            .active_workspace_of_tab(&session.presentation.tab_id)
            .is_some_and(|id| id == session.workspace)
        && state.session().tabs().lock().is_ok_and(|tabs| {
            tabs.iter().any(|tab| {
                tab.id == session.presentation.tab_id && tab.url == session.presentation.url
            })
        })
}

fn action(session: &Session, name: &str, value: Option<bool>, reason: &str) -> Action {
    Action {
        session_id: session.id,
        tab_id: session.presentation.tab_id.clone(),
        url: session.presentation.url.clone(),
        action: name.into(),
        value,
        reason: reason.into(),
    }
}

/// Creates the web view, hidden, ahead of the click. See `panel_popover::prepare`.
pub fn prepare(app: &AppHandle, window_id: &str) -> Result<(), String> {
    ensure_webview(app, window_id)?;
    // Prepared on hover but maybe never opened: released like a closed one.
    release_later(app);
    Ok(())
}

fn ensure_webview(app: &AppHandle, window_id: &str) -> Result<(), String> {
    let _creating = super::panel_popover::creation_guard()?;
    if super::overlay_host::reuse(app, LABEL, window_id) {
        return Ok(());
    }
    let main = app.get_window(window_id).ok_or("Main window not found")?;
    let document = app
        .get_webview(window_id)
        .ok_or("Browser shell not found")?
        .url()
        .map_err(|e| e.to_string())?
        .join("/privacy-popover.html")
        .map_err(|e| e.to_string())?;
    let callback_app = app.clone();
    let view = main
        .add_child(
            crate::window::create_webview_builder(
                LABEL,
                WebviewUrl::App("privacy-popover.html".into()),
            )
            .transparent(true)
            .focused(false)
            .on_navigation(crate::isolate::navigation(move |url| {
                if url.scheme() == "spark-internal" {
                    bridge::navigation(&callback_app, url);
                    return false;
                }
                // Keep the auxiliary WebView on its packaged document.
                crate::security::documents::same_document(url, &document)
            })),
            LogicalPosition::new(0.0, 0.0),
            main.inner_size()
                .map_err(|e| e.to_string())?
                .to_logical::<f64>(main.scale_factor().map_err(|e| e.to_string())?),
        )
        .map_err(|e| e.to_string())?;
    crate::security::harden(app, &view, true)?;
    view.hide().map_err(|e| e.to_string())
}

pub fn resize(app: &AppHandle) -> Result<(), String> {
    if let (Some(_view), Some(window)) = (
        app.get_webview(LABEL),
        super::overlay_host::window_of(app, LABEL),
    ) {
        let size = window
            .inner_size()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(window.scale_factor().map_err(|e| e.to_string())?);
        #[cfg(target_os = "linux")]
        super::linux_layout::update_bounds(
            app,
            LABEL,
            0,
            0,
            size.width as i32,
            size.height as i32,
            is_open(app),
        )?;
        #[cfg(not(target_os = "linux"))]
        _view
            .set_bounds(Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: size.into(),
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn is_open(app: &AppHandle) -> bool {
    app.state::<PrivacyPopover>()
        .0
        .lock()
        .map_or(true, |inner| inner.session.is_some())
}

pub fn dismiss(app: &AppHandle) {
    let service = app.state::<PrivacyPopover>();
    let Ok(mut inner) = service.0.lock() else {
        return;
    };
    let Some(session) = inner.session.take() else {
        return;
    };
    inner.closed_session = inner.closed_session.max(session.id);
    drop(inner);
    crate::error_log::ignored(super::overlay_host::emit_to_host(
        app,
        LABEL,
        "privacy-popover-action",
        action(&session, "dismiss", None, "context"),
    ));
    if let Some(view) = app.get_webview(LABEL) {
        crate::error_log::ignored(view.hide());
        release_later(app);
    }
}

/// Runs after content reconciliation so the transparent popover stays above
/// both panes without changing their visibility or document lifetime.
pub fn sync(app: &AppHandle, state: &BrowserState) -> Result<(), String> {
    let service = app.state::<PrivacyPopover>();
    let inner = service.0.lock().map_err(|e| e.to_string())?;
    let Some(session) = inner.session.as_ref() else {
        return Ok(());
    };
    let valid = current(app, state, session);
    drop(inner);
    if !valid {
        dismiss(app);
    } else if let Some(view) = app.get_webview(LABEL) {
        crate::window::show_overlay_webview(&view)?;
    }
    Ok(())
}

pub fn set(
    app: &AppHandle,
    window_id: &str,
    visible: bool,
    session_id: u64,
    presentation: Option<Presentation>,
    restore_focus: bool,
) -> Result<(), String> {
    let service = app.state::<PrivacyPopover>();
    let mut inner = service.0.lock().map_err(|e| e.to_string())?;
    if !visible {
        inner.closed_session = inner.closed_session.max(session_id);
        if inner
            .session
            .as_ref()
            .is_some_and(|session| session.id > session_id)
        {
            return Ok(());
        }
        inner.session = None;
        drop(inner);
        if let Some(view) = app.get_webview(LABEL) {
            crate::error_log::ignored(
                view.eval("window.__sparkSetPrivacyPopover?.({visible:false});"),
            );
            view.hide().map_err(|e| e.to_string())?;
            release_later(app);
        }
        if restore_focus {
            if let Some(main) = app.get_webview(&super::overlay_host::host_id(app, LABEL)) {
                main.set_focus().map_err(|e| e.to_string())?;
            }
        }
        return Ok(());
    }
    if session_id <= inner.closed_session
        || inner.session.as_ref().is_some_and(|session| {
            session.id > session_id || (session.id == session_id && session.closing)
        })
    {
        return Ok(());
    }
    let presentation = presentation.ok_or("Missing privacy popover presentation")?;
    let anchor = &presentation.anchor;
    if ![anchor.left, anchor.top, anchor.width, anchor.height]
        .iter()
        .all(|value| value.is_finite())
        || anchor.width <= 0.0
        || anchor.height <= 0.0
    {
        return Err("Invalid privacy popover presentation".into());
    }
    let state = app.state::<BrowserState>();
    let workspace = state
        .session()
        .window(window_id)
        .ok_or("windows.not_found")?
        .active_workspace_id()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let opening = inner
        .session
        .as_ref()
        .is_none_or(|session| session.id != session_id);
    let mut session = Session {
        id: session_id,
        token: create_internal_bridge_token(),
        workspace,
        presentation,
        sequence: 0,
        closing: false,
    };
    if !opening {
        let previous = inner
            .session
            .as_ref()
            .ok_or("Missing privacy popover session")?;
        if previous.presentation.tab_id != session.presentation.tab_id
            || previous.presentation.url != session.presentation.url
        {
            return Err("Privacy popover context changed".into());
        }
        session.token.clone_from(&previous.token);
        session.sequence = previous.sequence;
    }
    if !current(app, &state, &session) {
        return Err("Privacy popover context changed".into());
    }
    let mut payload = serde_json::to_value(&session.presentation).map_err(|e| e.to_string())?;
    if session.presentation.site_host.as_deref() == Some("youtube.com") {
        payload["autoSkipPaused"] =
            (!crate::privacy::adblock_engine::site_is_protected(&state, &session.presentation.url))
                .into();
    }
    payload["visible"] = true.into();
    payload["token"] = session.token.clone().into();
    inner.session = Some(session);
    drop(inner);
    super::tools_popover::dismiss(app);
    super::downloads_popover::dismiss(app);
    super::quick_settings_popover::dismiss(app);
    super::extensions_popover::dismiss(app);
    super::zoom_popover::dismiss(app);
    super::media_popover::dismiss(app);
    let result = (|| {
        ensure_webview(app, window_id)?;
        resize(app)?;
        let view = app
            .get_webview(LABEL)
            .ok_or("Privacy popover WebView not found")?;
        view.eval(format!("(() => {{ const payload = {payload}; let attempts = 0; const update = () => {{ if (window.__sparkSetPrivacyPopover) window.__sparkSetPrivacyPopover(payload); else if (++attempts < 120) setTimeout(update, 16); }}; update(); }})();")).map_err(|e| e.to_string())?;
        crate::window::show_overlay_webview(&view)?;
        if opening {
            view.set_focus().map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        dismiss(app);
    }
    result
}

/// Gives the web view back once the popover has stayed closed for a while (created behind the creation lock, which the release holds while it closes the view).
fn release_later(app: &AppHandle) {
    super::overlay_idle::schedule(
        app,
        LABEL,
        super::overlay_idle::RETAIN,
        super::overlay_idle::Creation::Guarded,
        is_open,
    );
}
