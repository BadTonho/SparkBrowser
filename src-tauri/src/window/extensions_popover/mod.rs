//! The Extensions panel above tab content.
pub use super::panel_popover::Presentation;
use super::panel_popover::{self, Extensions};
use tauri::AppHandle;
pub type ExtensionsPopover = panel_popover::Popover<Extensions>;
pub fn resize(app: &AppHandle) -> Result<(), String> {
    panel_popover::resize::<Extensions>(app)
}
pub fn is_open(app: &AppHandle) -> bool {
    panel_popover::is_open::<Extensions>(app)
}
pub fn dismiss(app: &AppHandle) {
    panel_popover::dismiss::<Extensions>(app)
}
pub fn sync(
    app: &AppHandle,
    state: &crate::state::browser_state::BrowserState,
) -> Result<(), String> {
    panel_popover::sync::<Extensions>(app, state)
}
pub fn set(
    app: &AppHandle,
    window_id: &str,
    visible: bool,
    session_id: u64,
    presentation: Option<Presentation>,
    restore_focus: bool,
) -> Result<(), String> {
    panel_popover::set::<Extensions>(
        app,
        window_id,
        visible,
        session_id,
        presentation,
        restore_focus,
    )
}
