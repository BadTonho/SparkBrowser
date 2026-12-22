mod backdrop;
pub(crate) mod bridge;
mod focus;
mod idle;

use super::webview_manager::create_internal_bridge_token;
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use serde::{Deserialize, Serialize};
#[cfg_attr(target_os = "linux", allow(unused_imports))]
use tauri::{AppHandle, LogicalPosition, Manager, Rect, WebviewUrl};

pub(super) const TOOLS_LABEL: &str = <Tools as Panel>::LABEL;
pub(super) const EXTENSIONS_LABEL: &str = <Extensions as Panel>::LABEL;
pub(super) const DOWNLOADS_LABEL: &str = <Downloads as Panel>::LABEL;
pub(super) const QUICK_SETTINGS_LABEL: &str = <QuickSettings as Panel>::LABEL;
pub(super) const TITLEBAR_MENU_LABEL: &str = <TitlebarMenu as Panel>::LABEL;
pub(super) const SETTINGS_LABEL: &str = <Settings as Panel>::LABEL;
pub(super) const SUGGESTIONS_LABEL: &str = <Suggestions as Panel>::LABEL;
pub(super) const COMMANDS_LABEL: &str = <Commands as Panel>::LABEL;
pub(super) const RESOURCES_LABEL: &str = <Resources as Panel>::LABEL;
pub(super) const VIDEO_DOWNLOAD_LABEL: &str = <VideoDownload as Panel>::LABEL;
pub(super) const TAB_SEARCH_LABEL: &str = <TabSearch as Panel>::LABEL;

pub trait Panel: Send + Sync + 'static {
    const LABEL: &'static str;
    const SURFACE: &'static str;
    const HOST: &'static str;
    const SETTER: &'static str;
    const EVENT: &'static str;
    /// The web view covers only what lies under its anchor, so the anchor itself (for example the
    /// address bar) stays reachable by the pointer.
    const BELOW_ANCHOR: bool = false;
    /// Whether opening moves the keyboard focus into the panel. The address bar's suggestions must not,
    /// or typing would stop.
    const TAKES_FOCUS: bool = true;
    /// How long the web view is kept after the panel closes, so the next open is instant.
    const RETAIN_SECS: u64 = 30;
    /// Global JS callback that receives captured tab thumbnails for backdrop blur, when supported.
    const BACKDROP_SETTER: Option<&'static str> = None;
}
#[derive(Default)]
pub struct Tools;
#[derive(Default)]
pub struct Downloads;
#[derive(Default)]
pub struct QuickSettings;
#[derive(Default)]
pub struct Settings;
#[derive(Default)]
pub struct Extensions;
impl Panel for Extensions {
    const LABEL: &'static str = "extensions-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=extensions";
    const HOST: &'static str = "extensions-popover";
    const SETTER: &'static str = "__sparkSetExtensionsPopover";
    const EVENT: &'static str = "extensions-popover-action";
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetExtensionsBackdrop");
}
/// The resources panel (memory, limits and data cleaning), opened from a button in the top bar.
#[derive(Default)]
pub struct Resources;
impl Panel for Resources {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "resources-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=resources";
    const HOST: &'static str = "resources-popover";
    const SETTER: &'static str = "__sparkSetResourcesPopover";
    const EVENT: &'static str = "resources-popover-action";
}
/// The videos of the page that can be saved, opened from a button in the top bar.
#[derive(Default)]
pub struct VideoDownload;
impl Panel for VideoDownload {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "video-download-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=video-download";
    const HOST: &'static str = "video-download-popover";
    const SETTER: &'static str = "__sparkSetVideoDownloadPopover";
    const EVENT: &'static str = "video-download-popover-action";
}
/// The titlebar overflow ("...") menu, rendered above content WebViews so Split View and pages stay visible.
#[derive(Default)]
pub struct TitlebarMenu;
impl Panel for TitlebarMenu {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "titlebar-menu-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=titlebar-menu";
    const HOST: &'static str = "titlebar-menu-popover";
    const SETTER: &'static str = "__sparkSetTitlebarMenuPopover";
    const EVENT: &'static str = "titlebar-menu-popover-action";
}
/// The tab search popover (open and recently closed tabs), opened from the tab bar or Ctrl+Shift+A.
#[derive(Default)]
pub struct TabSearch;
impl Panel for TabSearch {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "tab-search-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=tab-search";
    const HOST: &'static str = "tab-search-popover";
    const SETTER: &'static str = "__sparkSetTabSearchPopover";
    const EVENT: &'static str = "tab-search-popover-action";
    const RETAIN_SECS: u64 = 60;
}
/// The command bar: a window-wide layer over the page, so the page stays visible behind it.
#[derive(Default)]
pub struct Commands;
impl Panel for Commands {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "commands-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=commands";
    const HOST: &'static str = "commands-popover";
    const SETTER: &'static str = "__sparkSetCommandsPopover";
    const EVENT: &'static str = "commands-popover-action";
    // Opened with a shortcut and often: worth keeping ready for a few minutes.
    const RETAIN_SECS: u64 = 180;
}
#[derive(Default)]
pub struct Suggestions;
impl Panel for Suggestions {
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetPanelBackdrop");
    const LABEL: &'static str = "suggestions-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=suggestions";
    const HOST: &'static str = "suggestions-popover";
    const SETTER: &'static str = "__sparkSetSuggestionsPopover";
    const EVENT: &'static str = "suggestions-popover-action";
    const BELOW_ANCHOR: bool = true;
    const TAKES_FOCUS: bool = false;
}
impl Panel for Settings {
    const LABEL: &'static str = "settings-overlay-webview";
    const SURFACE: &'static str = "/index.html?surface=settings";
    const HOST: &'static str = "settings-popover";
    const SETTER: &'static str = "__sparkSetSettingsPopover";
    const EVENT: &'static str = "settings-popover-action";
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetSettingsBackdrop");
}
impl Panel for Tools {
    const LABEL: &'static str = "tools-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=tools";
    const HOST: &'static str = "tools-popover";
    const SETTER: &'static str = "__sparkSetToolsPopover";
    const EVENT: &'static str = "tools-popover-action";
    // A layer of its own cannot blur the page behind it, so Glass draws a blurred capture of the page instead.
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetToolsBackdrop");
}
impl Panel for Downloads {
    const LABEL: &'static str = "downloads-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=downloads";
    const HOST: &'static str = "downloads-popover";
    const SETTER: &'static str = "__sparkSetDownloadsPopover";
    const EVENT: &'static str = "downloads-popover-action";
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetDownloadsBackdrop");
}
impl Panel for QuickSettings {
    const LABEL: &'static str = "quick-settings-popover-webview";
    const SURFACE: &'static str = "/index.html?surface=settings-quick";
    const HOST: &'static str = "settings-quick-popover";
    const SETTER: &'static str = "__sparkSetQuickSettingsPopover";
    const EVENT: &'static str = "quick-settings-popover-action";
    const BACKDROP_SETTER: Option<&'static str> = Some("__sparkSetQuickSettingsBackdrop");
}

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
pub struct Presentation {
    anchor: Anchor,
    tree: serde_json::Value,
    theme: std::collections::HashMap<String, String>,
    locale: String,
    ack: u64,
    revision: u64,
}

struct Session {
    id: u64,
    token: String,
    presentation: Presentation,
    sequence: u64,
    closing: bool,
    backdrop: Option<backdrop::Request>,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    closed_session: u64,
    close_generation: u64,
    idle_generation: u64,
    release_pending: bool,
}

#[derive(Default)]
pub struct Popover<P: Panel>(Mutex<Inner>, std::marker::PhantomData<P>);

fn can_finish_animated_close(inner: &Inner, session_id: u64, generation: u64) -> bool {
    inner.session.is_none()
        && inner.closed_session == session_id
        && inner.close_generation == generation
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Action {
    session_id: u64,
    sequence: u64,
    action: bridge::UiAction,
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

fn current(_app: &AppHandle, state: &BrowserState, _session: &Session) -> bool {
    !blocked(state)
}

fn action(session: &Session, value: bridge::UiAction) -> Action {
    Action {
        session_id: session.id,
        sequence: session.sequence + 1,
        action: value,
    }
}

/// Creating a panel's web view is check-then-create, and it can now start from two places (the
/// user opening the panel and the warm-up below), so the check and the creation are one step.
static CREATING: Mutex<()> = Mutex::new(());

/// The same guard for the single-purpose overlays (history, zoom, privacy, media), which are created
/// from the same two places: the click and the preparation ahead of it.
pub(crate) fn creation_guard() -> Result<crate::sync::MutexGuard<'static, ()>, String> {
    CREATING.lock().map_err(|e| e.to_string())
}

fn ensure_webview<P: Panel>(app: &AppHandle, window_id: &str) -> Result<(), String> {
    let _creating = CREATING.lock().map_err(|e| e.to_string())?;
    if super::overlay_host::reuse(app, P::LABEL, window_id) {
        return Ok(());
    }
    let main = app.get_window(window_id).ok_or("Main window not found")?;
    let document = app
        .get_webview(window_id)
        .ok_or("Browser shell not found")?
        .url()
        .map_err(|e| e.to_string())?
        .join(P::SURFACE)
        .map_err(|e| e.to_string())?;
    let callback_app = app.clone();
    let view = main
        .add_child(
            crate::window::create_webview_builder(P::LABEL, WebviewUrl::External(document.clone()))
                .transparent(true)
                .focused(false)
                .on_navigation(crate::isolate::navigation(move |url| {
                    if url.scheme() == "spark-internal" {
                        bridge::navigation::<P>(&callback_app, url);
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

fn warm_overlay(result: Result<(), String>) {
    if let Err(error) = result {
        crate::error_log::warn(&format!("Could not prepare overlay: {error}"));
    }
}

fn warm<P: Panel>(app: &AppHandle, window_id: &str) {
    if is_open::<P>(app) {
        return;
    }
    match ensure_webview::<P>(app, window_id) {
        Ok(()) => idle::schedule::<P>(app),
        Err(error) => crate::error_log::warn(&format!("Could not prepare {}: {error}", P::LABEL)),
    }
}

/// Creates a panel's web view, hidden, ahead of the click. The first open of each panel used to pay for
/// creating the web view and loading its page (about 300 ms on top of the roughly 80 ms a reopen takes).
/// The interface calls this when the pointer reaches a panel's button or the button gets focus, which
/// typically happens well before the click. Doing it only on demand matters: preparing all four panels
/// at startup measured at about +100 MB of private memory for everyone, used or not.
pub fn prepare(app: &AppHandle, window_id: &str, panel: &str) -> Result<(), String> {
    match panel {
        "quick-settings" => warm::<QuickSettings>(app, window_id),
        "titlebar-menu" => warm::<TitlebarMenu>(app, window_id),
        "tools" => warm::<Tools>(app, window_id),
        "downloads" => warm::<Downloads>(app, window_id),
        "settings" => warm::<Settings>(app, window_id),
        "suggestions" => warm::<Suggestions>(app, window_id),
        "commands" => warm::<Commands>(app, window_id),
        "resources" => warm::<Resources>(app, window_id),
        "video-download" => warm::<VideoDownload>(app, window_id),
        "tab-search" => warm::<TabSearch>(app, window_id),
        "history" => warm_overlay(super::history_overlay::prepare(app, window_id)),
        "zoom" => warm_overlay(super::zoom_popover::prepare(app, window_id)),
        "privacy" => warm_overlay(super::privacy_popover::prepare(app, window_id)),
        "media" => warm_overlay(super::media_popover::prepare(app, window_id)),
        _ => return Err("panel.unknown".into()),
    }
    Ok(())
}

pub fn resize<P: Panel>(app: &AppHandle) -> Result<(), String> {
    if let (Some(_view), Some(window)) = (
        app.get_webview(P::LABEL),
        super::overlay_host::window_of(app, P::LABEL),
    ) {
        let size = window
            .inner_size()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(window.scale_factor().map_err(|e| e.to_string())?);
        let top = below_anchor::<P>(app, size.height);
        #[cfg(target_os = "linux")]
        super::linux_layout::update_bounds(
            app,
            P::LABEL,
            0,
            top as i32,
            size.width as i32,
            (size.height - top).max(0.0) as i32,
            is_open::<P>(app),
        )?;
        #[cfg(not(target_os = "linux"))]
        _view
            .set_bounds(Rect {
                position: LogicalPosition::new(0.0, top).into(),
                size: tauri::LogicalSize::new(size.width, (size.height - top).max(0.0)).into(),
            })
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Where the panel's web view starts: the top of the window, or the bottom of the anchor for a
/// panel that sits below it. The anchor never leaves the window, and the result never passes its height.
fn below_anchor<P: Panel>(app: &AppHandle, window_height: f64) -> f64 {
    if !P::BELOW_ANCHOR {
        return 0.0;
    }
    let service = app.state::<Popover<P>>();
    let Ok(inner) = service.0.lock() else {
        return 0.0;
    };
    inner.session.as_ref().map_or(0.0, |session| {
        let anchor = &session.presentation.anchor;
        (anchor.top + anchor.height).clamp(0.0, window_height)
    })
}

pub fn is_open<P: Panel>(app: &AppHandle) -> bool {
    app.state::<Popover<P>>()
        .0
        .lock()
        .map_or(true, |inner| inner.session.is_some())
}

pub fn focus_lost<P: Panel>(app: &AppHandle) {
    focus::lost::<P>(app);
}

pub fn dismiss<P: Panel>(app: &AppHandle) {
    dismiss_session::<P>(app, None);
}

fn dismiss_session<P: Panel>(app: &AppHandle, expected: Option<u64>) {
    let service = app.state::<Popover<P>>();
    let Ok(mut inner) = service.0.lock() else {
        return;
    };
    if expected.is_some_and(|expected| {
        inner
            .session
            .as_ref()
            .is_none_or(|session| session.id != expected)
    }) {
        return;
    }
    let Some(session) = inner.session.take() else {
        return;
    };
    inner.closed_session = inner.closed_session.max(session.id);
    drop(inner);
    crate::error_log::ignored(super::overlay_host::emit_to_host(
        app,
        P::LABEL,
        P::EVENT,
        action(
            &session,
            bridge::UiAction::Dismiss {
                reason: bridge::DismissReason::Blur,
            },
        ),
    ));
    if let Some(view) = app.get_webview(P::LABEL) {
        crate::error_log::ignored(view.hide());
        idle::schedule::<P>(app);
    }
}

/// Runs after content reconciliation so the transparent popover stays above
/// both panes without changing their visibility or document lifetime.
pub fn sync<P: Panel>(app: &AppHandle, state: &BrowserState) -> Result<(), String> {
    let service = app.state::<Popover<P>>();
    let inner = service.0.lock().map_err(|e| e.to_string())?;
    let Some(session) = inner.session.as_ref() else {
        return Ok(());
    };
    let valid = current(app, state, session);
    drop(inner);
    if !valid {
        dismiss::<P>(app);
    } else if let Some(view) = app.get_webview(P::LABEL) {
        crate::window::show_overlay_webview(&view)?;
    }
    Ok(())
}

/// Close a popover after its exit animation, without hiding a newer session.
pub fn close_animated<P: Panel>(
    app: &AppHandle,
    session_id: u64,
    restore_focus: bool,
) -> Result<(), String> {
    let service = app.state::<Popover<P>>();
    let mut inner = service.0.lock().map_err(|e| e.to_string())?;
    if inner
        .session
        .as_ref()
        .is_some_and(|session| session.id > session_id)
    {
        return Ok(());
    }
    inner.closed_session = inner.closed_session.max(session_id);
    inner.close_generation += 1;
    let generation = inner.close_generation;
    inner.session = None;
    if let Some(view) = app.get_webview(P::LABEL) {
        crate::error_log::ignored(view.eval(format!(
            "window.{}?.({{visible:false,sessionId:{session_id},animate:true}});",
            P::SETTER
        )));
    }
    drop(inner);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let service = app.state::<Popover<P>>();
        let Ok(inner) = service.0.lock() else {
            return;
        };
        if !can_finish_animated_close(&inner, session_id, generation) {
            return;
        }
        if let Some(view) = app.get_webview(P::LABEL) {
            crate::error_log::ignored(view.eval(format!(
                "window.{}?.({{visible:false,sessionId:{session_id}}});",
                P::SETTER
            )));
            crate::error_log::ignored(view.hide());
        }
        if restore_focus
            && super::overlay_host::window_of(&app, P::LABEL)
                .is_some_and(|window| focus::focused(&window))
        {
            if let Some(main) = app.get_webview(&super::overlay_host::host_id(&app, P::LABEL)) {
                crate::error_log::ignored(main.set_focus());
            }
        }
        drop(inner);
        idle::schedule::<P>(&app);
    });
    Ok(())
}

pub fn set<P: Panel>(
    app: &AppHandle,
    window_id: &str,
    visible: bool,
    session_id: u64,
    presentation: Option<Presentation>,
    restore_focus: bool,
) -> Result<(), String> {
    crate::error_log::trail(&format!(
        "{} set visible={visible} session={session_id}",
        P::HOST
    ));
    let service = app.state::<Popover<P>>();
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
        inner.close_generation += 1;
        inner.session = None;
        drop(inner);
        if let Some(view) = app.get_webview(P::LABEL) {
            crate::error_log::ignored(view.eval(format!(
                "window.{}?.({{visible:false,sessionId:{session_id}}});",
                P::SETTER
            )));
            view.hide().map_err(|e| e.to_string())?;
            idle::schedule::<P>(app);
        }
        if restore_focus {
            if let Some(main) = app.get_webview(&super::overlay_host::host_id(app, P::LABEL)) {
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
    let presentation = presentation.ok_or("Missing tools popover presentation")?;
    let anchor = &presentation.anchor;
    if ![anchor.left, anchor.top, anchor.width, anchor.height]
        .iter()
        .all(|value| value.is_finite())
        || anchor.width <= 0.0
        || anchor.height <= 0.0
    {
        return Err("Invalid tools popover presentation".into());
    }
    if serde_json::to_vec(&presentation)
        .map_err(|e| e.to_string())?
        .len()
        > 2_000_000
    {
        return Err("Panel presentation too large".into());
    }
    let state = app.state::<BrowserState>();
    let opening = inner
        .session
        .as_ref()
        .is_none_or(|session| session.id != session_id);
    let mut session = Session {
        id: session_id,
        token: create_internal_bridge_token(),
        presentation,
        sequence: 0,
        closing: false,
        backdrop: None,
    };
    if !opening {
        let previous = inner
            .session
            .as_ref()
            .ok_or("Missing tools popover session")?;
        if previous.presentation.revision > session.presentation.revision {
            return Ok(());
        }
        session.token.clone_from(&previous.token);
        session.sequence = previous.sequence;
    }
    if !current(app, &state, &session) {
        return Err("Panel popover context changed".into());
    }
    let mut capture = None;
    let backdrop_active = P::BACKDROP_SETTER.is_some()
        && backdrop::enabled(
            &session.presentation.theme,
            P::LABEL == Settings::LABEL || P::LABEL == Commands::LABEL,
        );
    if backdrop_active {
        match backdrop::Request::new(&state, window_id, session.presentation.revision) {
            Ok(request) => {
                let previous = inner
                    .session
                    .as_ref()
                    .filter(|_| !opening)
                    .and_then(|s| s.backdrop.as_ref());
                session.backdrop = Some(
                    if let Some(previous) = previous.filter(|old| old.panes == request.panes) {
                        previous.clone()
                    } else {
                        capture = Some(request.clone());
                        request
                    },
                );
            }
            Err(error) => {
                crate::error_log::warn(&format!("{} backdrop geometry: {error}", P::HOST))
            }
        }
    }
    let mut payload = serde_json::to_value(&session.presentation).map_err(|e| e.to_string())?;
    payload["visible"] = true.into();
    payload["sessionId"] = session_id.into();
    payload["token"] = session.token.clone().into();
    if backdrop_active {
        let rev = session
            .backdrop
            .as_ref()
            .map_or(0, |request| request.revision);
        if P::LABEL == QuickSettings::LABEL {
            payload["quickBackdropRevision"] = rev.into();
        } else {
            payload["backdropRevision"] = rev.into();
        }
    }
    let previous = if P::LABEL == Extensions::LABEL && opening {
        inner.session.take()
    } else {
        None
    };
    inner.session = Some(session);
    inner.close_generation += 1;
    inner.release_pending = false;
    drop(inner);
    if let Some(previous) = previous {
        if super::overlay_host::host_id(app, P::LABEL) != window_id {
            crate::error_log::ignored(super::overlay_host::emit_to_host(
                app,
                P::LABEL,
                P::EVENT,
                action(
                    &previous,
                    bridge::UiAction::Dismiss {
                        reason: bridge::DismissReason::Blur,
                    },
                ),
            ));
        }
    }
    if opening && P::LABEL != Extensions::LABEL {
        super::extensions_popover::dismiss(app);
    }
    if P::HOST == "tools-popover" {
        super::downloads_popover::dismiss(app);
        super::quick_settings_popover::dismiss(app);
    } else if P::HOST == "downloads-popover" {
        super::tools_popover::dismiss(app);
        super::quick_settings_popover::dismiss(app);
    } else if P::HOST == "settings-quick-popover"
        || P::HOST == "commands-popover"
        || P::LABEL == Extensions::LABEL
        || P::HOST == "resources-popover"
        || P::HOST == "video-download-popover"
        || P::HOST == "tab-search-popover"
    {
        super::tools_popover::dismiss(app);
        super::downloads_popover::dismiss(app);
        super::history_overlay::dismiss(app);
        super::permission_popover::dismiss(app);
        super::suggestions_popover::dismiss(app);
        if P::HOST != "settings-quick-popover" {
            super::quick_settings_popover::dismiss(app);
        }
    } else {
        super::tools_popover::dismiss(app);
    }
    if P::LABEL == Extensions::LABEL {
        super::resources_popover::dismiss(app);
    }
    if P::HOST != "video-download-popover" {
        super::video_download_popover::dismiss(app);
    } else {
        super::resources_popover::dismiss(app);
    }
    if P::HOST != "tab-search-popover" {
        super::tab_search_popover::dismiss(app);
    } else {
        super::resources_popover::dismiss(app);
    }
    if P::HOST != "titlebar-menu-popover" {
        super::titlebar_menu_popover::dismiss(app);
    }
    super::zoom_popover::dismiss(app);
    super::media_popover::dismiss(app);
    super::privacy_popover::dismiss(app);
    let result = (|| {
        ensure_webview::<P>(app, window_id)?;
        resize::<P>(app)?;
        let view = app.get_webview(P::LABEL).ok_or("Panel WebView not found")?;
        view.eval(format!("(() => {{ const payload = {payload}; let attempts = 0; const update = () => {{ if (window.{setter}) window.{setter}(payload); else if (++attempts < 120) setTimeout(update, 16); }}; update(); }})();", setter = P::SETTER)).map_err(|e| e.to_string())?;
        crate::window::show_overlay_webview(&view)?;
        if opening && P::TAKES_FOCUS {
            view.set_focus().map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if result.is_err() {
        dismiss::<P>(app);
    } else if let Some(request) = capture {
        backdrop::capture::<P>(app.clone(), window_id.to_owned(), session_id, request);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{
        can_finish_animated_close, Commands, Downloads, Inner, Panel, Presentation, QuickSettings,
        Resources, Session, Suggestions, TabSearch, TitlebarMenu, Tools, VideoDownload,
    };

    #[test]
    fn quick_settings_action_host_matches_its_surface_route() {
        assert_eq!(Tools::HOST, "tools-popover");
        assert_eq!(Downloads::HOST, "downloads-popover");
        assert_eq!(QuickSettings::HOST, "settings-quick-popover");
        assert_eq!(TitlebarMenu::HOST, "titlebar-menu-popover");
        assert_eq!(Suggestions::HOST, "suggestions-popover");
        assert_eq!(Commands::HOST, "commands-popover");
        assert_eq!(Resources::HOST, "resources-popover");
        assert_eq!(VideoDownload::HOST, "video-download-popover");
        assert_eq!(TabSearch::HOST, "tab-search-popover");
    }

    #[test]
    fn only_the_suggestions_panel_sits_below_its_anchor_without_taking_focus() {
        const { assert!(Suggestions::BELOW_ANCHOR && !Suggestions::TAKES_FOCUS) };
        const { assert!(!Commands::BELOW_ANCHOR && Commands::TAKES_FOCUS) };
        for (below, focus) in [
            (Tools::BELOW_ANCHOR, Tools::TAKES_FOCUS),
            (Downloads::BELOW_ANCHOR, Downloads::TAKES_FOCUS),
            (QuickSettings::BELOW_ANCHOR, QuickSettings::TAKES_FOCUS),
        ] {
            assert!(!below && focus);
        }
    }

    #[test]
    fn stale_animated_close_cannot_hide_a_later_session() {
        let mut inner = Inner {
            closed_session: 4,
            close_generation: 1,
            ..Inner::default()
        };
        assert!(can_finish_animated_close(&inner, 4, 1));
        inner.close_generation = 2;
        assert!(!can_finish_animated_close(&inner, 4, 1));
        let presentation: Presentation = serde_json::from_value(serde_json::json!({
            "anchor": {"left": 0.0, "top": 0.0, "width": 1.0, "height": 1.0},
            "tree": {}, "theme": {}, "locale": "en", "ack": 0, "revision": 1
        }))
        .unwrap();
        inner.session = Some(Session {
            id: 5,
            token: String::new(),
            presentation,
            sequence: 0,
            closing: false,
            backdrop: None,
        });
        assert!(!can_finish_animated_close(&inner, 4, 2));
        inner.session = None;
        inner.closed_session = 5;
        assert!(!can_finish_animated_close(&inner, 4, 2));
    }
}
