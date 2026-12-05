//! The earlier copies kept on the target, and reviewing one before it is applied.
use super::*;
use crate::backup::{encryption, gdrive_webview, model::BackupPreferences, service};
use tauri::{AppHandle, Manager};

/// The earlier versions of the file in the cloud, newest first.
pub async fn list_versions(
    app: &AppHandle,
) -> Result<Vec<crate::backup::sync_versions::SyncVersion>, String> {
    let backup_service = app.state::<service::BackupService>();
    let (config, secret) = with_db(app, |conn| {
        Ok((
            load_config(conn)?,
            resolve_secret(conn, &backup_service.sync)?,
        ))
    })?;
    match config {
        SyncTargetConfig::Disabled => Err("backup.sync_not_configured".into()),
        SyncTargetConfig::GoogleDriveWeb { .. } => {
            gdrive_webview::list_versions_via_webview(app).await
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            tauri::async_runtime::spawn_blocking(move || {
                crate::backup::sync_versions::list_folder(&resolve_folder_file_path(
                    &directory_path,
                )?)
            })
            .await
            .map_err(|e| e.to_string())?
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => tauri::async_runtime::spawn_blocking(move || {
            let request = webdav_requester(&username, secret.as_deref())?;
            crate::backup::sync_versions::list_webdav(
                &resolve_webdav_file_url(&endpoint_url)?,
                &request,
            )
        })
        .await
        .map_err(|e| e.to_string())?,
    }
}

/// Opens one earlier version in the review panel; nothing is applied until it is confirmed there.
pub async fn review_version(
    app: &AppHandle,
    id: String,
    current_preferences: BackupPreferences,
) -> Result<SyncPullResponse, String> {
    let backup_service = app.state::<service::BackupService>();
    let (config, secret, password, groups) = with_db(app, |conn| {
        Ok((
            load_config(conn)?,
            resolve_secret(conn, &backup_service.sync)?,
            encryption::read_password(conn, &backup_service.sync.credentials),
            crate::backup::sync_options::groups(conn),
        ))
    })?;
    let doc = match config {
        SyncTargetConfig::Disabled => Err("backup.sync_not_configured".to_string()),
        SyncTargetConfig::GoogleDriveWeb { .. } => {
            gdrive_webview::pull_version_via_webview(app, &id, password.as_deref()).await
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            tauri::async_runtime::spawn_blocking(move || {
                crate::backup::sync_versions::read_folder_version(
                    &resolve_folder_file_path(&directory_path)?,
                    &id,
                    password.as_deref(),
                )
            })
            .await
            .map_err(|e| e.to_string())?
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => tauri::async_runtime::spawn_blocking(move || {
            let request = webdav_requester(&username, secret.as_deref())?;
            crate::backup::sync_versions::read_webdav_version(
                &resolve_webdav_file_url(&endpoint_url)?,
                &id,
                &request,
                password.as_deref(),
            )
        })
        .await
        .map_err(|e| e.to_string())?,
    }?;
    let source_token = backup_service.select(doc)?;
    let preview = service::preview_with(
        app,
        None,
        Some(source_token.clone()),
        current_preferences,
        sync_restore_options(&groups),
    )
    .await?;
    let state = with_db(app, |conn| snapshot(conn, &backup_service.sync))?;
    Ok(SyncPullResponse::Preview {
        source_token,
        preview: Box::new(preview),
        state,
    })
}
