use tauri::AppHandle;

/// Draws the night light over every browser window. The colour is `#rrggbb`; intensity 0 turns it off.
#[tauri::command]
pub fn set_night_light(app: AppHandle, color: String, intensity: u8) -> Result<(), String> {
    let veil = crate::window::night_light::parse(&color, intensity)?;
    crate::window::night_light::set(&app, veil);
    Ok(())
}
