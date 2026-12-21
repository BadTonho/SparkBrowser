//! Browser windows beyond the first one. Each has its own shell, tabs and page area; the profile,
//! workspaces and settings are shared.
#[allow(unused_imports)] // Used by the code of one platform only.
use crate::isolate::MainThread as _;
use crate::state::{
    browser_state::BrowserState,
    session_ops::windows::{close_window, next_window_id, open_window},
    tab_model::MAIN_WINDOW_ID,
};
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Windows class name of every browser window, the same as `windowClassname` in `tauri.conf.json`
/// for the first one. Screen recorders such as OBS pick the modern capture (Windows Graphics
/// Capture) on their own only for classes they know, and they know any class containing "Chrome";
/// the old capture they use otherwise shows a transparent WebView2 window as black. "Chrome" is
/// also the usual word for a browser's frame.
#[cfg(windows)]
pub const WINDOW_CLASS: &str = "SparkBrowserChrome";

/// A window the user can send a tab to.
#[derive(Clone, Serialize)]
pub struct WindowSummary {
    pub id: String,
    pub tab_count: usize,
}

fn build(app: &AppHandle, id: &str) -> Result<WebviewWindow, String> {
    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(app, id, WebviewUrl::App("index.html".into()))
        .title("Spark")
        .inner_size(1280.0, 820.0)
        .min_inner_size(680.0, 480.0)
        .decorations(false)
        .transparent(true)
        .center();
    #[cfg(windows)]
    {
        builder = builder
            .browser_extensions_enabled(true)
            .window_classname(WINDOW_CLASS);
    }
    let window = builder.build().map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    {
        let shell = window.clone();
        app.run_on_main_thread_isolated(move || {
            crate::error_log::ignored(super::linux_layout::setup(&shell));
        })
        .map_err(|e| e.to_string())?;
    }
    super::vibrancy::apply_native_vibrancy(&window);
    super::night_light::sync(&window.as_ref().window());
    if let Some(view) = app.get_webview(id) {
        crate::security::harden(app, &view, true)?;
        crate::webview_runtime::initialize(app, &view)?;
    }
    Ok(window)
}

/// Opens a new window showing a new-tab page in the workspace `from_window` has selected.
pub async fn open(app: &AppHandle, from_window: &str) -> Result<String, String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let workspace = state
        .session()
        .window(from_window)
        .and_then(|window| {
            window
                .active_workspace_id()
                .lock()
                .ok()
                .map(|id| id.clone())
        })
        .unwrap_or_else(|| crate::state::workspace_model::DEFAULT_WORKSPACE_ID.to_string());
    let id = next_window_id(&state);
    open_window(&state, &id, &workspace)?;
    if let Err(error) = build(app, &id) {
        // The window never appeared: take it out of the session again, keeping its tab as closed.
        crate::error_log::ignored(close_window(&state, &id));
        return Err(error);
    }
    super::webview_manager::sync_all_webviews(app, &state)?;
    crate::state::publish::publish_tabs(app, &state, from_window);
    Ok(id)
}

/// Drops a tab that was released outside its window. If the cursor landed over another browser
/// window's tab bar, the tab moves into that window (leaving a new-tab page behind if it was the
/// last tab of its source window). Otherwise, if the source window has more than one tab, it opens
/// in a new window placed at the drop point. The page reloads in its destination window.
pub async fn detach_tab(app: &AppHandle, tab_id: &str, x: i32, y: i32) -> Result<String, String> {
    let state = app.state::<BrowserState>();
    let (drop_x, drop_y) = drop_point(app, x, y);
    let source = state.window_of_tab(tab_id)?;
    if let Some(target) = tab_bar_target_at(app, &state, &source, drop_x, drop_y) {
        move_tab(app, tab_id, &target).await?;
        if let Some(window) = app.get_window(&target) {
            crate::error_log::ignored(window.set_focus());
        }
        return Ok(target);
    }
    let _operation = state.session().operation().await;
    let source = state.window_of_tab(tab_id)?;
    // The only tab of a window has nothing to leave behind when dropped outside every tab bar.
    let tabs_in_source = state
        .snapshot_tabs()
        .into_iter()
        .filter(|tab| tab.window_id == source)
        .count();
    if tabs_in_source <= 1 {
        return Ok(source);
    }
    let id = next_window_id(&state);
    let source = crate::state::session_ops::windows::move_tab_to_new_window(&state, tab_id, &id)?;
    let window = match build(app, &id) {
        Ok(window) => window,
        Err(error) => {
            // The window never appeared: its tab goes back to the window it came from.
            crate::error_log::ignored(crate::state::session_ops::windows::move_tab(
                &state, tab_id, &source,
            ));
            crate::error_log::ignored(close_window(&state, &id));
            return Err(error);
        }
    };
    place_near(&window, drop_x, drop_y);
    super::webview_manager::close_tab_webview(app, tab_id)?;
    super::webview_manager::sync_all_webviews(app, &state)?;
    for window_id in [source.as_str(), id.as_str()] {
        crate::state::publish::publish_tabs(app, &state, window_id);
    }
    crate::error_log::ignored(window.set_focus());
    Ok(id)
}

/// Physical screen coordinates of the drop. Reading the OS cursor directly stays accurate across
/// multiple monitors with different DPI scales, where WebView `screenX * devicePixelRatio` drifts.
fn drop_point(app: &AppHandle, fallback_x: i32, fallback_y: i32) -> (i32, i32) {
    #[cfg(windows)]
    {
        let _ = app;
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_ok() {
            return (pt.x, pt.y);
        }
    }
    #[cfg(not(windows))]
    {
        if can_place_windows() {
            if let Ok(pos) = app.cursor_position() {
                if pos.x.is_finite() && pos.y.is_finite() {
                    return (pos.x.round() as i32, pos.y.round() as i32);
                }
            }
        }
    }
    (fallback_x, fallback_y)
}

fn point_in_tab_bar(
    x: i32,
    y: i32,
    inner_x: i32,
    inner_y: i32,
    scale: f64,
    bar: crate::state::browser_state::TabBarBounds,
) -> bool {
    if !scale.is_finite() || scale <= 0.0 || bar.width <= 0.0 || bar.height <= 0.0 {
        return false;
    }
    let left = inner_x as f64 + bar.x * scale;
    let top = inner_y as f64 + bar.y * scale;
    let right = left + bar.width * scale;
    let bottom = top + bar.height * scale;
    let (px, py) = (x as f64, y as f64);
    px >= left && px <= right && py >= top && py <= bottom
}

/// Returns the other browser window whose visible tab bar contains physical point `(x, y)`.
fn tab_bar_target_at(
    app: &AppHandle,
    state: &BrowserState,
    source: &str,
    x: i32,
    y: i32,
) -> Option<String> {
    if !can_place_windows() {
        return None;
    }
    // Copy window ids and tab bar rects before calling any window getters (which wait for the UI thread).
    let candidates: Vec<(String, crate::state::browser_state::TabBarBounds)> = state
        .session()
        .window_ids()
        .into_iter()
        .filter(|id| id != source)
        .filter_map(|id| state.surfaces().tab_bar(&id).map(|bar| (id, bar)))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
        let top_root = unsafe {
            let hit = WindowFromPoint(POINT { x, y });
            if hit.0.is_null() {
                None
            } else {
                let root = GetAncestor(hit, GA_ROOT);
                let target = if root.0.is_null() { hit } else { root };
                Some(target.0 as isize)
            }
        }?;
        for (id, bar) in candidates {
            let Some(window) = app.get_window(&id) else {
                continue;
            };
            let matches_top = window
                .hwnd()
                .ok()
                .is_some_and(|hwnd| hwnd.0 as isize == top_root);
            if !matches_top {
                continue;
            }
            if window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true) {
                return None;
            }
            let (Ok(pos), Ok(scale)) = (window.inner_position(), window.scale_factor()) else {
                return None;
            };
            return point_in_tab_bar(x, y, pos.x, pos.y, scale, bar).then_some(id);
        }
        None
    }
    #[cfg(not(windows))]
    {
        for (id, bar) in candidates.into_iter().rev() {
            let Some(window) = app.get_window(&id) else {
                continue;
            };
            if window.is_minimized().unwrap_or(false) || !window.is_visible().unwrap_or(true) {
                continue;
            }
            let (Ok(pos), Ok(scale)) = (window.inner_position(), window.scale_factor()) else {
                continue;
            };
            if point_in_tab_bar(x, y, pos.x, pos.y, scale, bar) {
                return Some(id);
            }
        }
        None
    }
}

/// Puts the window's top-left corner a little up and left of the drop point, so the pointer lands on
/// its tab bar. Only where the platform lets an application choose; elsewhere the window is centered.
fn place_near(window: &WebviewWindow, x: i32, y: i32) {
    if can_place_windows() {
        crate::error_log::ignored(window.set_position(tauri::PhysicalPosition::new(
            x.saturating_sub(120),
            y.saturating_sub(20),
        )));
    }
}

/// Sends a tab to another window. The page is rebuilt inside that window, so it reloads.
pub async fn move_tab(app: &AppHandle, tab_id: &str, target: &str) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let source = crate::state::session_ops::windows::move_tab(&state, tab_id, target)?;
    if source == target {
        return Ok(());
    }
    super::webview_manager::close_tab_webview(app, tab_id)?;
    super::webview_manager::sync_all_webviews(app, &state)?;
    for id in [source.as_str(), target] {
        crate::state::publish::publish_tabs(app, &state, id);
    }
    Ok(())
}

/// Closes a window the user closed: its tabs move to the recently closed list.
pub async fn closed(app: &AppHandle, window_id: &str) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    super::overlay_host::release_window(app, window_id);
    let closed = close_window(&state, window_id)?;
    for tab in &closed.tab_ids {
        if let Err(error) = super::webview_manager::close_tab_webview(app, tab) {
            crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
        } else if closed.ephemeral_tab_ids.contains(tab) {
            super::ephemeral::purge_ephemeral_tab_data(app, tab);
        }
    }
    #[cfg(target_os = "linux")]
    super::linux_layout::forget_window(window_id);
    state.surfaces().forget_window_geometry(window_id);
    // The shell is a Window that hosts several WebViews: get_webview_window only finds windows made of
    // a single one, so it would leave this window on screen and keep its labels taken.
    match app.get_window(window_id) {
        Some(window) => crate::error_log::ignored(window.destroy()),
        None => crate::error_log::warn(&format!("No native window to destroy for {window_id}")),
    }
    crate::state::session_ops::closed_tabs::notify(app, &state);
    crate::state::publish::publish_tabs(app, &state, MAIN_WINDOW_ID);
    Ok(())
}

/// Closes the main window the user closed while other windows are open, without quitting: the main
/// window takes the place, size, tabs and selection of the newest other window, which goes away, and
/// its own tabs move to the recently closed list. Returns `false` when no other window is open, so
/// the caller quits as before. The pages taken over are rebuilt in the main window, so they reload.
pub async fn close_main(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let Some(heir) = state
        .session()
        .window_ids()
        .into_iter()
        .rev()
        .find(|id| id != MAIN_WINDOW_ID)
    else {
        return Ok(false);
    };
    // Where the window sits now, not where it sat at the last save.
    let heir_window = app.get_window(&heir);
    if let Some(window) = &heir_window {
        capture_geometry(window);
    }
    let geometry = state.surfaces().window_geometry(&heir);
    super::overlay_host::release_window(app, &heir);
    super::overlay_host::release_window(app, MAIN_WINDOW_ID);
    let taken = crate::state::session_ops::windows::main_takes_over(&state, &heir)?;
    for tab in &taken.closed.tab_ids {
        if let Err(error) = super::webview_manager::close_tab_webview(app, tab) {
            crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
        } else if taken.closed.ephemeral_tab_ids.contains(tab) {
            super::ephemeral::purge_ephemeral_tab_data(app, tab);
        }
    }
    // These pages live in the window that goes away; they are built again in the main window.
    for tab in &taken.moved_tab_ids {
        if let Err(error) = super::webview_manager::close_tab_webview(app, tab) {
            crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
        }
    }
    #[cfg(target_os = "linux")]
    super::linux_layout::forget_window(&heir);
    state.surfaces().forget_window_geometry(&heir);
    if let Some(main) = app.get_window(MAIN_WINDOW_ID) {
        if let Some(record) = geometry {
            if !record.maximized && main.is_maximized().unwrap_or(false) {
                crate::error_log::ignored(main.unmaximize());
            }
            apply_geometry(&main, &record);
            state.surfaces().set_window_geometry(MAIN_WINDOW_ID, record);
        }
    }
    match heir_window {
        Some(window) => crate::error_log::ignored(window.destroy()),
        None => crate::error_log::warn(&format!("No native window to destroy for {heir}")),
    }
    super::webview_manager::sync_all_webviews(app, &state)?;
    crate::state::session_ops::closed_tabs::notify(app, &state);
    crate::state::publish::publish_tabs(app, &state, MAIN_WINDOW_ID);
    if let Some(main) = app.get_window(MAIN_WINDOW_ID) {
        crate::error_log::ignored(main.set_focus());
    }
    Ok(true)
}

pub fn summaries(state: &BrowserState) -> Vec<WindowSummary> {
    let tabs = state.snapshot_tabs();
    state
        .session()
        .window_ids()
        .into_iter()
        .map(|id| WindowSummary {
            tab_count: tabs.iter().filter(|tab| tab.window_id == id).count(),
            id,
        })
        .collect()
}

/// Remembers where a window sits so the next launch can put it back. A minimized window keeps its
/// previous place, and a maximized one keeps the size it had before.
pub fn capture_geometry(window: &tauri::Window) {
    if !crate::state::tab_model::is_window_label(window.label()) {
        return;
    }
    let app = window.app_handle();
    let Some(state) = app.try_state::<BrowserState>() else {
        return;
    };
    if window.is_minimized().unwrap_or(false) || state.session().window(window.label()).is_none() {
        return;
    }
    let mut record = state
        .surfaces()
        .window_geometry(window.label())
        .unwrap_or_default();
    let maximized = window.is_maximized().unwrap_or(false);
    record.maximized = maximized;
    if !maximized && !window.is_fullscreen().unwrap_or(false) {
        if let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) {
            record.x = Some(position.x);
            record.y = Some(position.y);
            record.width = Some(size.width);
            record.height = Some(size.height);
        }
    }
    record.monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .and_then(|monitor| monitor.name().cloned());
    state.surfaces().set_window_geometry(window.label(), record);
}

/// Refreshes the remembered place of every window, so the final save is exact.
pub fn capture_all(app: &AppHandle) {
    for (label, window) in app.windows() {
        if crate::state::tab_model::is_window_label(&label) {
            capture_geometry(&window);
        }
    }
}

/// True where an application may choose where its windows go. Wayland compositors decide that
/// themselves, so there only the size and the maximized state come back.
fn can_place_windows() -> bool {
    #[cfg(windows)]
    {
        true
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("WAYLAND_DISPLAY").is_none()
            || std::env::var("GDK_BACKEND").is_ok_and(|value| value.contains("x11"))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

/// Puts a window back where it was. A place that no monitor shows any more is ignored, so the
/// window never reopens out of reach.
pub fn apply_geometry(
    window: &tauri::Window,
    record: &crate::database::session_windows_repo::WindowRecord,
) {
    use tauri::{PhysicalPosition, PhysicalSize};
    if let (Some(width), Some(height)) = (record.width, record.height) {
        if width >= 400 && height >= 300 {
            crate::error_log::ignored(window.set_size(PhysicalSize::new(width, height)));
        }
    }
    if can_place_windows() {
        if let (Some(x), Some(y)) = (record.x, record.y) {
            let visible = window.available_monitors().is_ok_and(|monitors| {
                monitors.iter().any(|monitor| {
                    let (origin, size) = (monitor.position(), monitor.size());
                    x >= origin.x - 50
                        && y >= origin.y - 50
                        && x < origin.x + size.width as i32 - 100
                        && y < origin.y + size.height as i32 - 100
                })
            });
            if visible {
                crate::error_log::ignored(window.set_position(PhysicalPosition::new(x, y)));
            }
        }
    }
    if record.maximized {
        crate::error_log::ignored(window.maximize());
    }
}

/// Opens the windows the last session had, each with its own tabs, and puts every window back where
/// it was. A window that cannot open keeps its tabs: they go to the recently closed list.
pub async fn restore_saved(app: &AppHandle) {
    let state = app.state::<BrowserState>();
    let _operation = state.session().operation().await;
    let ids = state.session().window_ids();
    for id in ids {
        let record = state.surfaces().window_geometry(&id);
        if id == MAIN_WINDOW_ID {
            // By now the main window hosts its tabs, so it is only found as a Window.
            if let (Some(window), Some(record)) = (app.get_window(&id), record) {
                apply_geometry(&window, &record);
            }
            continue;
        }
        match build(app, &id) {
            Ok(window) => {
                if let Some(record) = record {
                    apply_geometry(&window.as_ref().window(), &record);
                }
            }
            Err(error) => {
                crate::error_log::warn(&format!("Could not reopen {id}: {error}"));
                if let Ok(closed) = close_window(&state, &id) {
                    for tab in &closed.tab_ids {
                        crate::error_log::ignored(super::webview_manager::close_tab_webview(
                            app, tab,
                        ));
                    }
                }
                crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
            }
        }
    }
    if let Err(error) = super::webview_manager::sync_all_webviews(app, &state) {
        crate::error_log::ignored(crate::security::emit_shell(app, "browser-error", error));
    }
    crate::state::session_ops::closed_tabs::notify(app, &state);
    for id in state.session().window_ids() {
        crate::state::publish::publish_tabs(app, &state, &id);
    }
}

#[cfg(test)]
mod tests {
    use super::point_in_tab_bar;
    use crate::state::browser_state::TabBarBounds;

    #[test]
    fn hit_tests_horizontal_tab_bar_across_scaled_monitors() {
        // Second monitor at x = 1920, 150% DPI scaling, horizontal tab bar 1280x44 logical px.
        let bar = TabBarBounds {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 44.0,
        };
        assert!(point_in_tab_bar(1920, 0, 1920, 0, 1.5, bar));
        assert!(point_in_tab_bar(2600, 65, 1920, 0, 1.5, bar));
        // Below the tab bar (address bar / page content) does not match.
        assert!(!point_in_tab_bar(2600, 67, 1920, 0, 1.5, bar));
        // Left of the second monitor does not match.
        assert!(!point_in_tab_bar(1919, 20, 1920, 0, 1.5, bar));
    }

    #[test]
    fn hit_tests_vertical_tab_bar_and_negative_monitor_coordinates() {
        // Secondary monitor to the left of primary (negative X), vertical tab bar inside sidebar.
        let bar = TabBarBounds {
            x: 8.0,
            y: 120.0,
            width: 240.0,
            height: 600.0,
        };
        assert!(point_in_tab_bar(-1800, 300, -1920, 0, 1.0, bar));
        // Above the tab list (workspace/bookmarks section) does not match.
        assert!(!point_in_tab_bar(-1800, 80, -1920, 0, 1.0, bar));
        // Over the page area to the right of the sidebar does not match.
        assert!(!point_in_tab_bar(-1500, 300, -1920, 0, 1.0, bar));
    }
}
