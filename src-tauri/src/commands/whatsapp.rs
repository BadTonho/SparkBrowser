use crate::state::browser_state::ViewportBounds;
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    Popover,
    SidePanel,
}

/// Rectangle of the action button in CSS pixels of the browser shell.
#[derive(Clone, Copy, Deserialize)]
pub struct Anchor {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default, rename = "rightRail")]
    pub right_rail: bool,
}

/// Shows or hides the WhatsApp popover. Available on Windows only in this release.
#[tauri::command]
pub async fn toggle_whatsapp_popover(
    app: tauri::AppHandle,
    anchor: Anchor,
    mode: DisplayMode,
    side_panel: Option<ViewportBounds>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::window::whatsapp_window::toggle(&app, anchor, mode, side_panel)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, anchor, mode, side_panel);
        Err("whatsapp.unsupported_platform".into())
    }
}
