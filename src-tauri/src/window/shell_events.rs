//! Geometry and focus events for browser windows. The caller isolates this UI callback.
use crate::{
    resources, state, state::browser_state::BrowserState, webview_runtime, window,
    window::webview_manager::BOOKMARK_CONTEXT_MENU_WEBVIEW_LABEL,
};
use tauri::{Manager, WindowEvent};
pub(crate) fn handle(window: &tauri::Window, event: &WindowEvent) {
    window::night_light::on_window_event(window, event);
    if matches!(event, WindowEvent::Destroyed) {
        webview_runtime::interface_watch::forget(window.label());
    }
    if matches!(
        event,
        WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
    ) && window.try_state::<BrowserState>().is_some_and(|state| {
        state
            .infrastructure()
            .startup_ready()
            .load(std::sync::atomic::Ordering::Acquire)
    }) {
        window::browser_windows::capture_geometry(window);
    }
    if state::tab_model::is_window_label(window.label()) {
        if let WindowEvent::Resized(size) = event {
            if size.width == 0 && size.height == 0 {
                resources::memory_level::on_window_minimized(window.app_handle());
            }
            if window::fullscreen::any_active(window.app_handle()) {
                let app = window.app_handle();
                if let Some(state) = app.try_state::<BrowserState>() {
                    crate::error_log::ignored(window::viewport::sync_content_geometry(app, &state));
                }
            }
        }
    }
    if state::tab_model::is_window_label(window.label())
        && matches!(event, WindowEvent::Focused(false))
    {
        window::zoom_popover::focus_lost(window.app_handle());
        window::tools_popover::focus_lost(window.app_handle());
        window::downloads_popover::focus_lost(window.app_handle());
        window::suggestions_popover::focus_lost(window.app_handle());
        window::commands_popover::focus_lost(window.app_handle());
        window::resources_popover::focus_lost(window.app_handle());
        window::video_download_popover::focus_lost(window.app_handle());
        window::tab_search_popover::focus_lost(window.app_handle());
        window::quick_settings_popover::focus_lost(window.app_handle());
        window::titlebar_menu_popover::focus_lost(window.app_handle());
        if let Some(state) = window.try_state::<BrowserState>() {
            state
                .surfaces()
                .workspace_alt_pressed()
                .store(false, std::sync::atomic::Ordering::SeqCst);
            if let Ok(mut token) = state.surfaces().bookmark_context_menu_token().lock() {
                *token = None;
            }
            if let Ok(mut actions) = state.surfaces().bookmark_context_menu_actions().lock() {
                actions.clear();
            }
            if let Ok(mut open) = state.surfaces().bookmark_context_menu_open().lock() {
                *open = false;
            }
            if let Some(webview) = window
                .app_handle()
                .get_webview(BOOKMARK_CONTEXT_MENU_WEBVIEW_LABEL)
            {
                crate::error_log::ignored(webview.hide());
                crate::window::internal_overlays::release_bookmark_context_menu_later(
                    window.app_handle(),
                );
            }
        }
        crate::error_log::ignored(crate::security::emit_shell_to(
            window.app_handle(),
            window.label(),
            "workspace-shortcut-cancel",
            (),
        ));
    }
}
