//! The tab search panel as a native popover anchored to the tab bar button.
pub use super::panel_popover::Presentation;
use super::panel_popover::{self, TabSearch};
use tauri::AppHandle;

pub type TabSearchPopover = panel_popover::Popover<TabSearch>;

pub fn resize(app: &AppHandle) -> Result<(), String> {
    panel_popover::resize::<TabSearch>(app)
}

pub fn focus_lost(app: &AppHandle) {
    panel_popover::focus_lost::<TabSearch>(app)
}

pub fn dismiss(app: &AppHandle) {
    panel_popover::dismiss::<TabSearch>(app)
}

pub fn sync(
    app: &AppHandle,
    state: &crate::state::browser_state::BrowserState,
) -> Result<(), String> {
    panel_popover::sync::<TabSearch>(app, state)
}

pub fn set(
    app: &AppHandle,
    window_id: &str,
    visible: bool,
    session_id: u64,
    presentation: Option<Presentation>,
    restore_focus: bool,
    animate_close: bool,
) -> Result<(), String> {
    if !visible && animate_close {
        return panel_popover::close_animated::<TabSearch>(app, session_id, restore_focus);
    }
    panel_popover::set::<TabSearch>(
        app,
        window_id,
        visible,
        session_id,
        presentation,
        restore_focus,
    )
}
