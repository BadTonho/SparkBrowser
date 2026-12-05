//! Sending this computer's data and receiving what the target holds.
use super::*;
use crate::backup::{
    encryption, files, gdrive_webview,
    model::{BackupDocument, BackupImportResult, BackupPreferences},
    service,
};
use crate::{database::preferences_repo, state::browser_state::BrowserState};
use rusqlite::Connection;
use tauri::{AppHandle, Manager};

pub async fn push_sync(
    app: &AppHandle,
    preferences: BackupPreferences,
    only_if_changed: bool,
) -> Result<SyncPushResult, String> {
    let service = app.state::<service::BackupService>();
    let _serial = service.operation.lock().await;
    let mut document = service::capture(app, preferences).await?;
    let groups = with_db(app, |conn| Ok(crate::backup::sync_options::groups(conn)))?;
    crate::backup::sync_filter::filter(&mut document, &groups);
    let current_fp = crate::backup::sync_filter::fingerprint(&document, &groups)?;

    let (config, previous_fp, password) = {
        let state = app.state::<BrowserState>();
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db.as_ref().ok_or("backup.database_unavailable")?;
        let cfg = load_config(conn)?;
        let prev = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
        let password = encryption::write_password(conn, &service.sync.credentials)?;
        (cfg, prev, password)
    };

    if config == SyncTargetConfig::Disabled {
        return Err("backup.sync_not_configured".into());
    }

    let target_exists = match &config {
        SyncTargetConfig::Folder { directory_path, .. } => resolve_folder_file_path(directory_path)
            .map(|p| p.is_file())
            .unwrap_or(false),
        SyncTargetConfig::DirectWebdav { .. } | SyncTargetConfig::GoogleDriveWeb { .. } => true,
        SyncTargetConfig::Disabled => false,
    };

    if only_if_changed && target_exists && previous_fp.as_deref() == Some(current_fp.as_str()) {
        let state = app.state::<BrowserState>();
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db.as_ref().ok_or("backup.database_unavailable")?;
        let snap = snapshot(conn, &service.sync)?;
        return Ok(SyncPushResult {
            synced: false,
            skipped_unchanged: true,
            last_synced_at: snap.last_synced_at,
            state: snap,
        });
    }

    // A changed file keeps the one it replaces as a version; Drive keeps its own revisions.
    let keep_version = previous_fp.as_deref() != Some(current_fp.as_str());
    let io_result = match &config {
        SyncTargetConfig::Disabled => Err("backup.sync_not_configured".to_string()),
        SyncTargetConfig::GoogleDriveWeb { .. } => {
            gdrive_webview::push_document_via_webview(app, &document, password.as_deref()).await
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            let dir = directory_path.clone();
            let doc = document.clone();
            let password = password.clone();
            tauri::async_runtime::spawn_blocking(move || {
                resolve_folder_file_path(&dir).and_then(|file_path| {
                    if keep_version {
                        report_version_failure(crate::backup::sync_versions::archive_folder(
                            &file_path,
                        ));
                    }
                    files::write_with(&file_path, &doc, password.as_deref())
                })
            })
            .await
            .map_err(|e| e.to_string())?
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => {
            let secret = {
                let state = app.state::<BrowserState>();
                let db = state
                    .infrastructure()
                    .db()
                    .lock()
                    .map_err(|e| e.to_string())?;
                let conn = db.as_ref().ok_or("backup.database_unavailable")?;
                resolve_secret(conn, &service.sync)?
            };
            let url = endpoint_url.clone();
            let user = username.clone();
            let doc = document.clone();
            let password = password.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if keep_version {
                    report_version_failure(resolve_webdav_file_url(&url).and_then(|file_url| {
                        let request = webdav_requester(&user, secret.as_deref())?;
                        crate::backup::sync_versions::archive_webdav(&file_url, &request)
                    }));
                }
                webdav_put(&url, &user, secret.as_deref(), &doc, password.as_deref())
            })
            .await
            .map_err(|e| e.to_string())?
        }
    };

    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    let conn = db.as_ref().ok_or("backup.database_unavailable")?;
    if let Err(err) = io_result {
        record_error(&service.sync, &err);
        return Err(err);
    }
    let now = crate::state::tab_model::TabInfo::current_epoch_secs() as i64;
    clear_error_and_record_sync(conn, &service.sync, &current_fp, now)?;
    crate::backup::sync_options::record_device(conn, document.device.as_deref())?;
    let snap = snapshot(conn, &service.sync)?;
    Ok(SyncPushResult {
        synced: true,
        skipped_unchanged: false,
        last_synced_at: Some(now),
        state: snap,
    })
}

/// Downloads the file of the configured target, remembers which computer wrote it, and says whether
/// the target applies preferences on a direct pull.
pub(super) async fn read_remote(app: &AppHandle) -> Result<(BackupDocument, bool), String> {
    let backup_service = app.state::<service::BackupService>();
    let (config, secret) = {
        let state = app.state::<BrowserState>();
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db.as_ref().ok_or("backup.database_unavailable")?;
        let cfg = load_config(conn)?;
        let sec = resolve_secret(conn, &backup_service.sync)?;
        (cfg, sec)
    };
    let password = {
        let state = app.state::<BrowserState>();
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db.as_ref().ok_or("backup.database_unavailable")?;
        encryption::read_password(conn, &backup_service.sync.credentials)
    };

    let config_apply_prefs = match &config {
        SyncTargetConfig::GoogleDriveWeb {
            apply_preferences_on_direct_pull,
            ..
        }
        | SyncTargetConfig::Folder {
            apply_preferences_on_direct_pull,
            ..
        }
        | SyncTargetConfig::DirectWebdav {
            apply_preferences_on_direct_pull,
            ..
        } => *apply_preferences_on_direct_pull,
        SyncTargetConfig::Disabled => false,
    };

    let read_res = match &config {
        SyncTargetConfig::Disabled => Err("backup.sync_not_configured".to_string()),
        SyncTargetConfig::GoogleDriveWeb { .. } => {
            gdrive_webview::pull_document_via_webview(app, password.as_deref()).await
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            let dir = directory_path.clone();
            let password = password.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let file_path = resolve_folder_file_path(&dir)?;
                if !file_path.is_file() {
                    Err("backup.sync_file_not_found".to_string())
                } else {
                    files::read_with(&file_path, password.as_deref())
                }
            })
            .await
            .map_err(|e| e.to_string())?
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => {
            let url = endpoint_url.clone();
            let user = username.clone();
            let password = password.clone();
            tauri::async_runtime::spawn_blocking(move || {
                webdav_get(&url, &user, secret.as_deref(), password.as_deref())
            })
            .await
            .map_err(|e| e.to_string())?
        }
    };

    let doc = match read_res {
        Ok(doc) => {
            if let Ok(mut guard) = backup_service.sync.last_error.lock() {
                *guard = None;
            }
            let state = app.state::<BrowserState>();
            let db = state
                .infrastructure()
                .db()
                .lock()
                .map_err(|e| e.to_string())?;
            let conn = db.as_ref().ok_or("backup.database_unavailable")?;
            crate::backup::sync_options::record_device(conn, doc.device.as_deref())?;
            doc
        }
        Err(err) => {
            record_error(&backup_service.sync, &err);
            return Err(err);
        }
    };
    Ok((doc, config_apply_prefs))
}

/// A merge restricted to the groups this computer syncs.
pub(super) fn sync_restore_options(
    groups: &[crate::backup::model::RestoreGroup],
) -> crate::backup::model::RestoreOptions {
    crate::backup::model::RestoreOptions {
        groups: groups.to_vec(),
        mode: crate::backup::model::RestoreMode::Merge,
    }
}

/// Runs `work` with the profile database.
pub(super) fn with_db<T>(
    app: &AppHandle,
    work: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    let conn = db.as_ref().ok_or("backup.database_unavailable")?;
    work(conn)
}

/// Imports a downloaded document as a direct pull does, then records the merged state as synced.
pub(super) async fn apply_remote(
    app: &AppHandle,
    source_token: String,
    apply_prefs: bool,
    current_preferences: BackupPreferences,
) -> Result<(BackupImportResult, SyncStateSnapshot), String> {
    let backup_service = app.state::<service::BackupService>();
    let groups = with_db(app, |conn| Ok(crate::backup::sync_options::groups(conn)))?;
    let preview = service::preview_with(
        app,
        None,
        Some(source_token),
        current_preferences.clone(),
        sync_restore_options(&groups),
    )
    .await?;
    let result =
        service::import(app, preview.token, apply_prefs, current_preferences.clone()).await?;
    let synced_doc = service::capture(app, current_preferences).await?;
    let current_fp = crate::backup::sync_filter::fingerprint(&synced_doc, &groups)?;
    let now = crate::state::tab_model::TabInfo::current_epoch_secs() as i64;
    let snap = with_db(app, |conn| {
        clear_error_and_record_sync(conn, &backup_service.sync, &current_fp, now)?;
        snapshot(conn, &backup_service.sync)
    })?;
    Ok((result, snap))
}

pub async fn pull_sync(
    app: &AppHandle,
    current_preferences: BackupPreferences,
    direct_apply: bool,
    apply_preferences_override: Option<bool>,
) -> Result<SyncPullResponse, String> {
    let backup_service = app.state::<service::BackupService>();
    let (doc, config_apply_prefs) = read_remote(app).await?;

    let groups = with_db(app, |conn| Ok(crate::backup::sync_options::groups(conn)))?;
    let source_token = backup_service.select(doc)?;
    let preview = service::preview_with(
        app,
        None,
        Some(source_token.clone()),
        current_preferences.clone(),
        sync_restore_options(&groups),
    )
    .await?;

    if !direct_apply {
        let state = app.state::<BrowserState>();
        let db = state
            .infrastructure()
            .db()
            .lock()
            .map_err(|e| e.to_string())?;
        let conn = db.as_ref().ok_or("backup.database_unavailable")?;
        let snap = snapshot(conn, &backup_service.sync)?;
        return Ok(SyncPullResponse::Preview {
            source_token,
            preview: Box::new(preview),
            state: snap,
        });
    }

    let apply_prefs = apply_preferences_override.unwrap_or(config_apply_prefs);
    let result =
        service::import(app, preview.token, apply_prefs, current_preferences.clone()).await?;
    let synced_doc = service::capture(app, current_preferences).await?;
    let current_fp = crate::backup::sync_filter::fingerprint(&synced_doc, &groups)?;
    let now = crate::state::tab_model::TabInfo::current_epoch_secs() as i64;
    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    let conn = db.as_ref().ok_or("backup.database_unavailable")?;
    clear_error_and_record_sync(conn, &backup_service.sync, &current_fp, now)?;
    let snap = snapshot(conn, &backup_service.sync)?;
    Ok(SyncPullResponse::Imported {
        result: Box::new(result),
        state: snap,
    })
}
