//! Commands for the Discord card shown at the bottom of the vertical-tabs sidebar.
use crate::window::new_tab::widgets::{discord_control, discord_sidebar, DiscordCard};
use tauri::AppHandle;

#[tauri::command]
pub fn get_discord_widget(app: AppHandle) -> Option<DiscordCard> {
    discord_sidebar(&app)
}

/// `action` is one of `open`, `item`, `mute`, `deafen` or `hangup`; `key` names the unread entry of
/// `item`.
#[tauri::command]
pub async fn control_discord_widget(
    app: AppHandle,
    action: String,
    key: Option<String>,
) -> Result<(), String> {
    if discord_sidebar(&app).is_none() {
        return Err("cancelled".into());
    }
    discord_control(&app, &action, key.as_deref().unwrap_or_default())
}
