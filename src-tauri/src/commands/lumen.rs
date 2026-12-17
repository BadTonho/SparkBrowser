use crate::database::{executor, preferences_repo};
use crate::lumen::{LumenAction, LumenService};
use crate::tools::lumen::{self as engine, install, releases::Channel, Status};
use tauri::{ipc::Response, AppHandle, State};

const CHANNEL_KEY: &str = "lumen_channel_v1";

/// Whether the experiment is on, and the update channel.
pub(crate) async fn update_preferences(app: &AppHandle) -> Result<(bool, Channel), String> {
    executor::read(app.clone(), |db| {
        let enabled = preferences_repo::load_bool(db, super::experiments::LUMEN_KEY)?;
        let channel = match preferences_repo::load(db, CHANNEL_KEY)?.as_deref() {
            Some("beta") => Channel::Beta,
            _ => Channel::Stable,
        };
        Ok((enabled, channel))
    })
    .await
}

async fn status(app: &AppHandle) -> Result<Status, String> {
    let (_, channel) = update_preferences(app).await?;
    tauri::async_runtime::spawn_blocking(move || engine::status(channel))
        .await
        .map_err(|e| format!("lumen.unavailable: {e}"))
}

#[tauri::command]
pub async fn get_lumen_status(app: AppHandle) -> Result<Status, String> {
    status(&app).await
}

/// Downloads the newest Lumen of the chosen channel when it is not installed yet. Progress arrives
/// as `lumen-install-progress` events.
#[tauri::command]
pub async fn install_lumen(app: AppHandle) -> Result<Status, String> {
    let (_, channel) = update_preferences(&app).await?;
    install::install(&app, channel, true).await?;
    status(&app).await
}

#[tauri::command]
pub async fn set_lumen_channel(app: AppHandle, channel: Channel) -> Result<Status, String> {
    let value = match channel {
        Channel::Stable => "stable",
        Channel::Beta => "beta",
    };
    executor::run(app.clone(), move |db| {
        preferences_repo::store(db, CHANNEL_KEY, value)
    })
    .await?;
    status(&app).await
}

#[tauri::command]
pub async fn remove_lumen(
    app: AppHandle,
    service: State<'_, LumenService>,
) -> Result<Status, String> {
    service.close_all().await;
    install::remove().await?;
    status(&app).await
}

/// Opens a page in Lumen, downloading the engine first if it is not installed.
#[tauri::command]
pub async fn lumen_open(
    app: AppHandle,
    service: State<'_, LumenService>,
    tab_id: String,
    url: String,
    width: u32,
    height: u32,
) -> Result<Response, String> {
    let current = status(&app).await?;
    if !current.installed {
        install::install(&app, current.channel, true).await?;
    }
    service
        .open(tab_id, url, width, height)
        .await
        .map(Response::new)
}

#[tauri::command]
pub async fn lumen_interact(
    service: State<'_, LumenService>,
    tab_id: String,
    action: LumenAction,
) -> Result<Response, String> {
    service.interact(tab_id, action).await.map(Response::new)
}

#[tauri::command]
pub async fn lumen_close(service: State<'_, LumenService>, tab_id: String) -> Result<(), String> {
    service.close(&tab_id);
    Ok(())
}
