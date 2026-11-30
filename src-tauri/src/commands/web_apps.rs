use crate::state::browser_state::ViewportBounds;
use serde::Deserialize;

/// The web apps that have a button of their own.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebApp {
    WhatsApp,
    Discord,
    ChatGpt,
}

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
    #[serde(default, rename = "leftBar")]
    pub left_bar: bool,
}

/// Shows or hides the panel of a web app. Available on Windows only.
#[tauri::command]
pub async fn toggle_web_app(
    app: tauri::AppHandle,
    web_app: WebApp,
    anchor: Anchor,
    mode: DisplayMode,
    side_panel: Option<ViewportBounds>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::window::web_apps::toggle(&app, web_app, anchor, mode, side_panel)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, web_app, anchor, mode, side_panel);
        Err("web_apps.unsupported_platform".into())
    }
}
