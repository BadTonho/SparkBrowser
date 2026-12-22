//! The titlebar overflow ("...") menu as a native popover floating above content WebViews.
pub use super::panel_popover::Presentation;
use super::panel_popover::{self, TitlebarMenu};
use tauri::AppHandle;

pub type TitlebarMenuPopover = panel_popover::Popover<TitlebarMenu>;

pub fn resize(app: &AppHandle) -> Result<(), String> {
    panel_popover::resize::<TitlebarMenu>(app)
}

pub fn is_open(app: &AppHandle) -> bool {
    panel_popover::is_open::<TitlebarMenu>(app)
}

pub fn focus_lost(app: &AppHandle) {
    panel_popover::focus_lost::<TitlebarMenu>(app)
}

pub fn dismiss(app: &AppHandle) {
    panel_popover::dismiss::<TitlebarMenu>(app)
}

pub fn sync(
    app: &AppHandle,
    state: &crate::state::browser_state::BrowserState,
) -> Result<(), String> {
    panel_popover::sync::<TitlebarMenu>(app, state)
}

pub fn set(
    app: &AppHandle,
    window_id: &str,
    visible: bool,
    session_id: u64,
    presentation: Option<Presentation>,
    restore_focus: bool,
) -> Result<(), String> {
    panel_popover::set::<TitlebarMenu>(
        app,
        window_id,
        visible,
        session_id,
        presentation,
        restore_focus,
    )
}
