use crate::lumen::{LumenAction, LumenFrameResponse, LumenService};
use tauri::State;

#[tauri::command]
pub async fn lumen_open(
    service: State<'_, LumenService>,
    tab_id: String,
    url: String,
    width: u32,
    height: u32,
) -> Result<LumenFrameResponse, String> {
    service.open(tab_id, url, width, height).await
}

#[tauri::command]
pub async fn lumen_interact(
    service: State<'_, LumenService>,
    tab_id: String,
    action: LumenAction,
) -> Result<LumenFrameResponse, String> {
    service.interact(tab_id, action).await
}

#[tauri::command]
pub async fn lumen_close(service: State<'_, LumenService>, tab_id: String) -> Result<(), String> {
    service.close(&tab_id);
    Ok(())
}
