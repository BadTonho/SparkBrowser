mod bridge;
pub mod tab;

use super::webview_manager::create_internal_bridge_token;
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use serde::{Deserialize, Serialize};
#[cfg_attr(target_os = "linux", allow(unused_imports))]
use tauri::{AppHandle, LogicalPosition, Manager, Rect, WebviewUrl};

pub const LABEL: &str = "history-overlay-webview";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    id: i64,
    title: String,
    url: String,
    time: String,
    /// The site shown after the title (`youtube.com`).
    #[serde(default)]
    host: String,
    /// The heading of the day the visit belongs to ("Today - Friday, November 27, 2026").
    #[serde(default)]
    day: String,
    /// A pause of more than half an hour since the previous (newer) visit of the same day.
    #[serde(default)]
    gap: bool,
    /// Key of the site's icon in `Presentation::icons`.
    #[serde(default)]
    site: Option<String>,
}

/// Most visits the panel shows at once ("Load more" adds pages of 60).
const MAX_ENTRIES: usize = 1200;
const MAX_ICONS: usize = 400;
const MAX_ICON_BYTES: usize = 64 * 1024;
/// Most visits one action can open or delete.
pub(super) const MAX_SELECTED: usize = MAX_ENTRIES;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Labels {
    title: String,
    clear: String,
    close: String,
    search: String,
    empty: String,
    load_more: String,
    /// "{count} selected".
    #[serde(default)]
    selected: String,
    #[serde(default)]
    open: String,
    #[serde(default)]
    delete: String,
    #[serde(default)]
    cancel_selection: String,
    #[serde(default)]
    more_from_site: String,
    #[serde(default)]
    delete_entry: String,
    #[serde(default)]
    menu: String,
    #[serde(default)]
    select: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Theme {
    surface: String,
    surface_border: Option<String>,
    surface_filter: Option<String>,
    surface_shadow: Option<String>,
    border: String,
    text: String,
    muted: String,
    accent: String,
    hover: String,
    field: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Presentation {
    tab_id: String,
    url: String,
    locale: String,
    labels: Labels,
    theme: Theme,
    query: String,
    entries: Vec<Entry>,
    /// Site icons as `data:image/` addresses, by site key, shared by the visits of each site.
    #[serde(default)]
    icons: std::collections::BTreeMap<String, String>,
    busy: bool,
    error: String,
    has_more: bool,
}

impl Presentation {
    fn is_valid(&self) -> bool {
        !self.tab_id.is_empty()
            && !self.url.is_empty()
            && self.entries.len() <= MAX_ENTRIES
            && matches!(self.locale.as_str(), "pt-BR" | "en")
            && self.icons.len() <= MAX_ICONS
            && self
                .icons
                .values()
                .all(|icon| icon.len() <= MAX_ICON_BYTES && icon.starts_with("data:image/"))
    }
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
pub struct HistoryOverlay(Mutex<Inner>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ActionPayload {
    action: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    entry_id: Option<i64>,
    /// The selection, for "open-many" and "delete".
    #[serde(default)]
    entry_ids: Vec<i64>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ActionEvent {
    session_id: u64,
    tab_id: String,
    url: String,
    action: String,
    query: String,
    entry_id: Option<i64>,
    entry_url: Option<String>,
    entry_ids: Vec<i64>,
    entry_urls: Vec<String>,
    /// The site of the entry, for "more-from-site".
    entry_host: Option<String>,
}

fn valid_context(state: &BrowserState, session: &Session) -> bool {
    if state
        .surfaces()
        .is_overlay_open()
        .lock()
        .map_or(true, |value| *value)
        || state
            .surfaces()
            .workspace_switcher_open()
            .lock()
            .map_or(true, |value| *value)
        || state
            .surfaces()
            .bookmark_context_menu_open()
            .lock()
            .map_or(true, |value| *value)
    {
        return false;
    }
    let active = state.is_active_tab(&session.presentation.tab_id);
    let workspace = state
        .active_workspace_of_tab(&session.presentation.tab_id)
        .is_some_and(|id| id == session.workspace);
    let page = state.session().tabs().lock().is_ok_and(|tabs| {
        tabs.iter()
            .any(|tab| tab.id == session.presentation.tab_id && tab.url == session.presentation.url)
    });
    active && workspace && page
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
        .join("/history-overlay.html")
        .map_err(|e| e.to_string())?;
    let callback_app = app.clone();
    let view = main
        .add_child(
            crate::window::create_webview_builder(
                LABEL,
                WebviewUrl::App("history-overlay.html".into()),
            )
            .transparent(true)
            .focused(false)
            .on_navigation(crate::isolate::navigation(move |url| {
                if url.scheme() == "spark-internal" {
                    bridge::navigation(&callback_app, url);
                    return false;
                }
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
    app.state::<HistoryOverlay>()
        .0
        .lock()
        .map_or(true, |inner| inner.session.is_some())
}

pub fn dismiss(app: &AppHandle) {
    let service = app.state::<HistoryOverlay>();
    let Ok(mut inner) = service.0.lock() else {
        return;
    };
    if let Some(session) = inner.session.take() {
        inner.closed_session = inner.closed_session.max(session.id);
        if let Some(view) = app.get_webview(LABEL) {
            crate::error_log::ignored(view.hide());
            release_later(app);
        }
    }
}

pub fn sync(app: &AppHandle, state: &BrowserState) -> Result<(), String> {
    let service = app.state::<HistoryOverlay>();
    let inner = service.0.lock().map_err(|e| e.to_string())?;
    let Some(session) = inner.session.as_ref() else {
        return Ok(());
    };
    let valid = valid_context(state, session);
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
) -> Result<(), String> {
    let service = app.state::<HistoryOverlay>();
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
            crate::error_log::ignored(view.eval(format!(
                "window.__sparkSetHistoryOverlay?.({{visible:false,sessionId:{session_id}}});"
            )));
            view.hide().map_err(|e| e.to_string())?;
            release_later(app);
        }
        super::content_focus::focus_active_content_webview(
            app,
            &super::overlay_host::host_id(app, LABEL),
        )?;
        return Ok(());
    }
    if session_id <= inner.closed_session
        || inner.session.as_ref().is_some_and(|session| {
            session.id > session_id || (session.id == session_id && session.closing)
        })
    {
        return Ok(());
    }
    let presentation = presentation.ok_or("Missing history overlay presentation")?;
    if !presentation.is_valid() {
        return Err("Invalid history overlay presentation".into());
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
            .ok_or("Missing history overlay session")?;
        if previous.presentation.tab_id != session.presentation.tab_id
            || previous.presentation.url != session.presentation.url
        {
            return Err("History overlay context changed".into());
        }
        session.token.clone_from(&previous.token);
        session.sequence = previous.sequence;
    }
    if !valid_context(&state, &session) {
        return Err("History overlay context changed".into());
    }
    let mut payload = serde_json::to_value(&session.presentation).map_err(|e| e.to_string())?;
    payload["visible"] = true.into();
    payload["sessionId"] = session_id.into();
    payload["token"] = session.token.clone().into();
    inner.session = Some(session);
    drop(inner);
    super::privacy_popover::dismiss(app);
    super::tools_popover::dismiss(app);
    super::downloads_popover::dismiss(app);
    super::quick_settings_popover::dismiss(app);
    super::titlebar_menu_popover::dismiss(app);
    super::extensions_popover::dismiss(app);
    super::zoom_popover::dismiss(app);
    super::media_popover::dismiss(app);
    ensure_webview(app, window_id)?;
    resize(app)?;
    let view = app
        .get_webview(LABEL)
        .ok_or("History overlay WebView not found")?;
    view.eval(format!("(() => {{ const payload = {payload}; let attempts = 0; const update = () => {{ if (window.__sparkSetHistoryOverlay) window.__sparkSetHistoryOverlay(payload); else if (++attempts < 120) setTimeout(update, 16); }}; update(); }})();")).map_err(|e| e.to_string())?;
    crate::window::show_overlay_webview(&view)?;
    if opening {
        view.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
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
