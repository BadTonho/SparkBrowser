//! Web apps (WhatsApp, Discord, ChatGPT) hosted as child WebViews anchored to their action buttons
//! (Windows). A child has no IPC grants and shares the default WebView2 profile, so the login
//! survives restarts. It is hidden rather than destroyed, so the connection stays alive. They share
//! one place on screen, so only one is shown at a time. A link that asks for a new window opens in
//! a new browser tab.
use crate::commands::web_apps::{Anchor, DisplayMode, WebApp};
use crate::error_log::{self, Level};
use crate::isolate::{MainThread as _, PlatformAccess as _};
use crate::state::browser_state::{BrowserState, ViewportBounds};
use crate::state::session_ops::tabs::{open_url_in_window, popup_target_allowed};
use crate::state::tab_model::MAIN_WINDOW_ID;
use crate::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use tauri::{
    webview::NewWindowResponse, AppHandle, LogicalPosition, LogicalSize, Manager, Rect, Url,
    WebviewUrl,
};

/// Tells the interface that the panel hid itself, so its button and its column follow.
const HIDDEN_EVENT: &str = "web-app-hidden";
const WIDTH: f64 = 780.0;
const HEIGHT: f64 = 700.0;
const SIDE_PANEL_WIDTH: f64 = 520.0;
const MIN_PAGE_WIDTH: f64 = 100.0;
const MIN_POPOVER_SIZE: f64 = 160.0;
const WINDOW_SPACE_FOR_PANEL: f64 = 220.0;
const GAP: f64 = 8.0;
const SIDE_PANEL_GAP: f64 = 8.0;
const MARGIN: f64 = 8.0;
const POPOVER_MARGIN: f64 = 12.0;
const POPOVER_CORNER_RADIUS: f64 = 14.0;
const MODE_POPOVER: u8 = 0;
const MODE_SIDE_PANEL: u8 = 1;

/// The app on screen. It is only copied out: no lock is held while a view is being changed.
static ACTIVE: Mutex<Option<WebApp>> = Mutex::new(None);
static ACTIVE_MODE: AtomicU8 = AtomicU8::new(MODE_POPOVER);
static LAST_ANCHOR: Mutex<Option<Anchor>> = Mutex::new(None);
/// The apps loaded only in the background by a widget and never opened by the person, one bit each.
/// Only these may be unloaded again; an app the person opened stays connected, as before.
static BACKGROUND_ONLY: AtomicU8 = AtomicU8::new(0);
/// How long the interface thread may take to close a background app.
const UNLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

impl WebApp {
    pub fn label(self) -> &'static str {
        match self {
            Self::WhatsApp => "whatsapp-popover-webview",
            Self::Discord => "discord-popover-webview",
            Self::ChatGpt => "chatgpt-popover-webview",
        }
    }

    fn bit(self) -> u8 {
        match self {
            Self::WhatsApp => 1,
            Self::Discord => 2,
            Self::ChatGpt => 4,
        }
    }

    pub fn start_url(self) -> &'static str {
        match self {
            Self::WhatsApp => "https://web.whatsapp.com/",
            Self::Discord => "https://discord.com/app",
            Self::ChatGpt => "https://chatgpt.com/",
        }
    }
}

fn active() -> Option<WebApp> {
    ACTIVE.lock().ok().and_then(|active| *active)
}

fn set_active(next: Option<WebApp>) -> Result<(), String> {
    *ACTIVE.lock().map_err(|error| error.to_string())? = next;
    Ok(())
}

/// Hides the app asked for when it is on screen; otherwise shows it in place of any other.
pub fn toggle(
    app: &AppHandle,
    web_app: WebApp,
    anchor: Anchor,
    mode: DisplayMode,
    side_panel: Option<ViewportBounds>,
) -> Result<(), String> {
    match active() {
        Some(shown) if shown == web_app => return hide(app),
        Some(_) => hide(app)?,
        None => {}
    }
    show(app, web_app, anchor, mode, side_panel)
}

fn show(
    app: &AppHandle,
    web_app: WebApp,
    anchor: Anchor,
    mode: DisplayMode,
    side_panel: Option<ViewportBounds>,
) -> Result<(), String> {
    let main = app.get_window("main").ok_or("Main window not found")?;
    let scale = main.scale_factor().map_err(|error| error.to_string())?;
    let window = main
        .inner_size()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(scale);
    let (x, y, width, height) = match mode {
        DisplayMode::Popover => popover_rect(anchor, window.width, window.height),
        DisplayMode::SidePanel => match side_panel {
            Some(bounds)
                if [bounds.x, bounds.y, bounds.width, bounds.height]
                    .iter()
                    .all(|value| value.is_finite() && *value >= 0.0)
                    && bounds.width > 0.0
                    && bounds.height > 0.0 =>
            {
                (bounds.x, bounds.y, bounds.width, bounds.height)
            }
            Some(_) => return Err("Invalid web app side panel bounds".into()),
            None => side_panel_from_anchor(anchor, window.width, window.height),
        },
    };

    let view = match app.get_webview(web_app.label()) {
        Some(view) => view,
        // A background load may have created it in the meantime.
        None => create(app, &main, web_app, x, y, width, height)
            .or_else(|error| app.get_webview(web_app.label()).ok_or(error))?,
    };
    set_bounds(&view, (x, y, width, height))?;
    apply_popover_corners(
        &main,
        &view,
        matches!(mode, DisplayMode::Popover),
        width,
        height,
        scale,
    );
    // Opened by the person: it now stays connected and is never unloaded behind their back.
    BACKGROUND_ONLY.fetch_and(!web_app.bit(), Ordering::AcqRel);
    view.show().map_err(|error| error.to_string())?;
    crate::error_log::ignored(crate::resources::memory_level::set_webview_level(
        &view, false,
    ));
    view.set_focus().map_err(|error| error.to_string())?;
    *LAST_ANCHOR.lock().map_err(|error| error.to_string())? = Some(anchor);
    ACTIVE_MODE.store(mode_code(mode), Ordering::Release);
    set_active(Some(web_app))
}

/// Loads an app without showing it, so it can connect in the background (the Discord widget). It is
/// created outside the window, then hidden.
pub fn preload(app: &AppHandle, web_app: WebApp) -> Result<(), String> {
    if app.get_webview(web_app.label()).is_some() {
        return Ok(());
    }
    let main = app.get_window("main").ok_or("Main window not found")?;
    let view = create(app, &main, web_app, -2.0 * WIDTH, 0.0, WIDTH, HEIGHT)?;
    // The person may have opened it while it was being created.
    if active() != Some(web_app) {
        BACKGROUND_ONLY.fetch_or(web_app.bit(), Ordering::AcqRel);
        view.hide().map_err(|error| error.to_string())?;
        crate::error_log::ignored(crate::resources::memory_level::set_webview_level(
            &view, true,
        ));
    }
    Ok(())
}

/// Whether the app was loaded only by a widget, and so may be unloaded by it.
pub fn loaded_in_background(web_app: WebApp) -> bool {
    BACKGROUND_ONLY.load(Ordering::Acquire) & web_app.bit() != 0
}

/// Closes an app that only a widget loaded, to give back its memory (a whole Discord client is a few
/// hundred megabytes). Nothing happens when the person opened it, or opens it meanwhile. Returns
/// whether a close was started. Waits for the interface thread, with a limit: call it on a blocking
/// thread, holding no lock.
pub fn unload_background(app: &AppHandle, web_app: WebApp) -> Result<bool, String> {
    if BACKGROUND_ONLY.fetch_and(!web_app.bit(), Ordering::AcqRel) & web_app.bit() == 0 {
        return Ok(false);
    }
    let (finished, wait) = std::sync::mpsc::channel();
    let main_app = app.clone();
    app.run_on_main_thread_isolated(move || {
        // Checked again here: a click on its button may have shown it since.
        let result = if active() == Some(web_app) {
            Ok(())
        } else if let Some(view) = main_app.get_webview(web_app.label()) {
            view.close().map_err(|error| error.to_string())
        } else {
            Ok(())
        };
        error_log::ignored(finished.send(result));
    })
    .map_err(|error| error.to_string())?;
    match wait.recv_timeout(UNLOAD_TIMEOUT) {
        Ok(result) => result.map(|()| true),
        Err(error) => Err(format!(
            "The interface thread did not close {} in time: {error}",
            web_app.label()
        )),
    }
}

/// Keeps the active child aligned with the visible browser viewport while the window changes.
pub fn resize(app: &AppHandle, viewport: ViewportBounds) -> Result<(), String> {
    let Some(web_app) = active() else {
        return Ok(());
    };
    let Some(view) = app.get_webview(web_app.label()) else {
        return set_active(None);
    };
    let main = app.get_window("main").ok_or("Main window not found")?;
    let scale = main.scale_factor().map_err(|error| error.to_string())?;
    let window = main
        .inner_size()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(scale);
    let is_popover = ACTIVE_MODE.load(Ordering::Acquire) != MODE_SIDE_PANEL;
    let rect = if !is_popover {
        side_panel_from_viewport(viewport, window.width, window.height)
    } else {
        let anchor = LAST_ANCHOR
            .lock()
            .map_err(|error| error.to_string())?
            .unwrap_or(Anchor {
                left: 0.0,
                top: 0.0,
                width: 0.0,
                height: 0.0,
                right_rail: false,
                left_bar: false,
            });
        popover_rect(anchor, window.width, window.height)
    };
    set_bounds(&view, rect)?;
    apply_popover_corners(&main, &view, is_popover, rect.2, rect.3, scale);
    Ok(())
}

fn create(
    app: &AppHandle,
    main: &tauri::Window,
    web_app: WebApp,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<tauri::Webview, String> {
    let url = Url::parse(web_app.start_url()).map_err(|error| error.to_string())?;
    let links = app.clone();
    let view = main
        .add_child(
            crate::window::create_webview_builder(web_app.label(), WebviewUrl::External(url))
                .on_new_window(crate::isolate::new_window(move |url, _| {
                    // The app never gets a window of its own; an ordinary link becomes a tab.
                    open_link(&links, web_app, url);
                    NewWindowResponse::Deny
                })),
            LogicalPosition::new(x, y),
            LogicalSize::new(width, height),
        )
        .map_err(|error| error.to_string())?;
    if let Err(error) = crate::security::harden(app, &view, false) {
        crate::error_log::ignored(view.close());
        return Err(error);
    }
    Ok(view)
}

pub fn hide(app: &AppHandle) -> Result<(), String> {
    let Some(web_app) = active() else {
        return Ok(());
    };
    set_active(None)?;
    if let Some(view) = app.get_webview(web_app.label()) {
        view.hide().map_err(|error| error.to_string())?;
        crate::error_log::ignored(crate::resources::memory_level::set_webview_level(
            &view, true,
        ));
    }
    Ok(())
}

/// Whether a link asked for by an app may become a tab: only web addresses without credentials, and
/// only from the app the person is looking at.
fn link_allowed(shown: Option<WebApp>, source: WebApp, url: &Url) -> bool {
    shown == Some(source) && popup_target_allowed(true, url)
}

/// Opens the link in a tab, on a task of its own: this runs inside a web engine callback. A pop-up
/// covers the page, so it hides to show the tab; the side panel stays beside it.
fn open_link(app: &AppHandle, source: WebApp, url: Url) {
    if !link_allowed(active(), source, &url) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<BrowserState>();
        let _operation = state.session().operation().await;
        // The address is left out of the log.
        if let Err(error) = open_url_in_window(&app, &state, url.as_str(), MAIN_WINDOW_ID) {
            error_log::report(
                Level::Error,
                "web-apps",
                "A link from a web app panel could not be opened in a tab",
                &error,
            );
            return;
        }
        if ACTIVE_MODE.load(Ordering::Acquire) == MODE_POPOVER && active() == Some(source) {
            if let Err(error) = hide(&app) {
                error_log::report(
                    Level::Warning,
                    "web-apps",
                    "A web app panel could not be hidden after opening a link",
                    &error,
                );
                return;
            }
            error_log::ignored(crate::security::emit_shell_to(
                &app,
                MAIN_WINDOW_ID,
                HIDDEN_EVENT,
                (),
            ));
        }
    });
}

fn set_bounds(
    view: &tauri::Webview,
    (x, y, width, height): (f64, f64, f64, f64),
) -> Result<(), String> {
    view.set_bounds(Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width, height).into(),
    })
    .map_err(|error| error.to_string())
}

fn mode_code(mode: DisplayMode) -> u8 {
    match mode {
        DisplayMode::Popover => MODE_POPOVER,
        DisplayMode::SidePanel => MODE_SIDE_PANEL,
    }
}

fn side_panel_width(window_width: f64) -> f64 {
    SIDE_PANEL_WIDTH.min((window_width - WINDOW_SPACE_FOR_PANEL).max(MIN_PAGE_WIDTH))
}

fn side_panel_from_anchor(
    anchor: Anchor,
    window_width: f64,
    window_height: f64,
) -> (f64, f64, f64, f64) {
    let width = side_panel_width(window_width);
    let x = (window_width - width - MARGIN).max(MARGIN);
    let y = (anchor.top + anchor.height + GAP).clamp(MARGIN, (window_height - MARGIN).max(MARGIN));
    let height = (window_height - y - MARGIN).max(MARGIN);
    (x, y, width, height)
}

fn side_panel_from_viewport(
    viewport: ViewportBounds,
    window_width: f64,
    window_height: f64,
) -> (f64, f64, f64, f64) {
    let y = viewport.y.max(0.0);
    let height = viewport
        .height
        .max(MARGIN)
        .min((window_height - y).max(MARGIN));
    // Match the viewport frame padding: 8px when framed, 0px when edge-to-edge.
    let frame_pad = (window_height - (y + height)).clamp(0.0, MARGIN);
    let right = (window_width - viewport.right_inset - frame_pad).max(0.0);
    let x = (viewport.x + viewport.width + SIDE_PANEL_GAP)
        .min(right)
        .max(0.0);
    let actual_width = (right - x).max(0.0);
    (x, y, actual_width, height)
}

/// Rounds the child WebView host HWND in popover mode and resets it in side-panel mode.
fn apply_popover_corners(
    main: &tauri::Window,
    view: &tauri::Webview,
    rounded: bool,
    width: f64,
    height: f64,
    scale: f64,
) {
    let Ok(main_hwnd) = main.hwnd() else { return };
    let main_raw = main_hwnd.0 as isize;
    let phys_w = (width * scale).round().max(1.0) as i32;
    let phys_h = (height * scale).round().max(1.0) as i32;
    let diameter = ((POPOVER_CORNER_RADIUS * scale).round().max(1.0) as i32) * 2;
    crate::error_log::ignored(view.with_webview_isolated(move |platform| unsafe {
        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn CreateRoundRectRgn(
                x1: i32,
                y1: i32,
                x2: i32,
                y2: i32,
                w: i32,
                h: i32,
            ) -> *mut std::ffi::c_void;
            fn DeleteObject(obj: *mut std::ffi::c_void) -> i32;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SetWindowRgn(
                hwnd: *mut std::ffi::c_void,
                hrgn: *mut std::ffi::c_void,
                redraw: i32,
            ) -> i32;
        }
        let mut parent = Default::default();
        if platform.controller().ParentWindow(&mut parent).is_err() {
            return;
        }
        let child_raw = parent.0 as isize;
        // Guard: never clip the main browser window itself.
        if child_raw == 0 || child_raw == main_raw {
            return;
        }
        if rounded {
            let rgn = CreateRoundRectRgn(0, 0, phys_w + 1, phys_h + 1, diameter, diameter);
            if !rgn.is_null() && SetWindowRgn(child_raw as *mut std::ffi::c_void, rgn, 1) == 0 {
                DeleteObject(rgn);
            }
        } else {
            SetWindowRgn(child_raw as *mut std::ffi::c_void, std::ptr::null_mut(), 1);
        }
    }));
}

/// Computes popover bounds anchored cleanly below the top toolbar (right-aligned to the window)
/// to the left of the right action rail, or to the right of a button in the vertical sidebar,
/// never overlapping the toolbar or clipping off-screen.
fn popover_rect(anchor: Anchor, window_width: f64, window_height: f64) -> (f64, f64, f64, f64) {
    if anchor.left_bar {
        let start = anchor.left + anchor.width + GAP;
        let available_w = (window_width - start - POPOVER_MARGIN).max(MIN_POPOVER_SIZE);
        let width = WIDTH.min(available_w);
        let available_h = (window_height - 2.0 * POPOVER_MARGIN).max(MIN_POPOVER_SIZE);
        let height = HEIGHT.min(available_h);
        let max_x = (window_width - width - POPOVER_MARGIN).max(POPOVER_MARGIN);
        let max_y = (window_height - height - POPOVER_MARGIN).max(POPOVER_MARGIN);
        return (
            start.clamp(POPOVER_MARGIN, max_x),
            anchor.top.clamp(POPOVER_MARGIN, max_y),
            width,
            height,
        );
    }
    if anchor.right_rail {
        let available_w = (anchor.left - GAP - POPOVER_MARGIN).max(MIN_POPOVER_SIZE);
        let width = WIDTH.min(available_w);
        let available_h = (window_height - 2.0 * POPOVER_MARGIN).max(MIN_POPOVER_SIZE);
        let height = HEIGHT.min(available_h);
        let x = (anchor.left - width - GAP).max(POPOVER_MARGIN);
        let max_y = (window_height - height - POPOVER_MARGIN).max(POPOVER_MARGIN);
        let y = anchor.top.clamp(POPOVER_MARGIN, max_y);
        return (x, y, width, height);
    }
    let y = (anchor.top + anchor.height + GAP).clamp(
        POPOVER_MARGIN,
        (window_height - POPOVER_MARGIN).max(POPOVER_MARGIN),
    );
    let available_w = (window_width - 2.0 * POPOVER_MARGIN).max(MIN_POPOVER_SIZE.min(window_width));
    let available_h = (window_height - y - POPOVER_MARGIN).max(MIN_POPOVER_SIZE.min(window_height));
    let width = WIDTH.min(available_w);
    let height = HEIGHT.min(available_h);
    let x = (window_width - width - POPOVER_MARGIN).max(POPOVER_MARGIN);
    (x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_app_has_its_own_background_mark() {
        let apps = [WebApp::WhatsApp, WebApp::Discord, WebApp::ChatGpt];
        let mut all = 0u8;
        for app in apps {
            assert_eq!(app.bit().count_ones(), 1);
            assert_eq!(all & app.bit(), 0, "{app:?} shares its mark");
            all |= app.bit();
        }
    }

    #[test]
    fn each_app_has_its_own_view_and_secure_address() {
        let apps = [WebApp::WhatsApp, WebApp::Discord, WebApp::ChatGpt];
        for (index, app) in apps.iter().enumerate() {
            let url = Url::parse(app.start_url()).unwrap();
            assert_eq!(url.scheme(), "https");
            assert!(app.label().ends_with("-popover-webview"));
            assert!(apps[index + 1..]
                .iter()
                .all(|other| other.label() != app.label()));
        }
    }

    #[test]
    fn only_web_links_from_the_app_on_screen_become_tabs() {
        let web = Url::parse("https://example.com/page").unwrap();
        assert!(link_allowed(Some(WebApp::Discord), WebApp::Discord, &web));
        assert!(!link_allowed(None, WebApp::Discord, &web));
        assert!(!link_allowed(Some(WebApp::ChatGpt), WebApp::Discord, &web));
        for bad in [
            "file:///c:/x",
            "javascript:alert(1)",
            "https://user:pass@example.com/",
            "about:blank",
        ] {
            let url = Url::parse(bad).unwrap();
            assert!(
                !link_allowed(Some(WebApp::Discord), WebApp::Discord, &url),
                "{bad}"
            );
        }
    }

    #[test]
    fn compact_popover_uses_reference_size_and_shrinks_to_window() {
        let top_anchor = Anchor {
            left: 900.0,
            top: 44.0,
            width: 32.0,
            height: 30.0,
            right_rail: false,
            left_bar: false,
        };
        assert_eq!(
            popover_rect(top_anchor, 1280.0, 900.0),
            (488.0, 82.0, 780.0, 700.0)
        );
        // Smaller window stays below the toolbar and shrinks width/height cleanly.
        assert_eq!(
            popover_rect(top_anchor, 1280.0, 720.0),
            (488.0, 82.0, 780.0, 626.0)
        );
        assert_eq!(
            popover_rect(top_anchor, 400.0, 500.0),
            (12.0, 82.0, 376.0, 406.0)
        );
    }

    #[test]
    fn a_button_in_the_left_sidebar_opens_its_panel_beside_it() {
        let anchor = Anchor {
            left: 50.0,
            top: 150.0,
            width: 30.0,
            height: 30.0,
            right_rail: false,
            left_bar: true,
        };
        let (x, y, width, height) = popover_rect(anchor, 1920.0, 1000.0);
        assert_eq!((x, width), (80.0 + GAP, WIDTH));
        assert!(y >= POPOVER_MARGIN && y + height <= 1000.0 - POPOVER_MARGIN);
        // The smallest window: the panel shrinks and stays inside it.
        let (x, y, width, height) = popover_rect(anchor, 680.0, 480.0);
        assert!(x >= POPOVER_MARGIN && x + width <= 680.0 - POPOVER_MARGIN);
        assert!(y >= POPOVER_MARGIN && y + height <= 480.0 - POPOVER_MARGIN);
    }

    #[test]
    fn side_panel_matches_the_reserved_column_and_keeps_page_space() {
        // Framed viewport (8px padding on edges) with default 520px panel width.
        let framed = ViewportBounds {
            x: 8.0,
            y: 80.0,
            width: 456.0,
            height: 712.0,
            right_inset: 0.0,
        };
        assert_eq!(side_panel_width(1000.0), 520.0);
        assert_eq!(
            side_panel_from_viewport(framed, 1000.0, 800.0),
            (472.0, 80.0, 520.0, 712.0)
        );
        // Unframed viewport (0px padding) resized to a custom 640px panel width.
        let unframed_wide = ViewportBounds {
            x: 0.0,
            y: 88.0,
            width: 352.0,
            height: 712.0,
            right_inset: 0.0,
        };
        assert_eq!(
            side_panel_from_viewport(unframed_wide, 1000.0, 800.0),
            (360.0, 88.0, 640.0, 712.0)
        );
        // Narrow window with left sidebar and right action bar.
        assert_eq!(side_panel_width(600.0), 380.0);
        let narrow = ViewportBounds {
            x: 276.0,
            width: 104.0,
            right_inset: 38.0,
            ..framed
        };
        assert_eq!(
            side_panel_from_viewport(narrow, 680.0, 800.0),
            (388.0, 80.0, 246.0, 712.0)
        );
    }
}
