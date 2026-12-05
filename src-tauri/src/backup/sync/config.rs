//! The sync target saved in the profile, its secret and the state Settings shows.
use super::*;
use crate::backup::gdrive_webview;
use crate::database::preferences_repo;
use rusqlite::Connection;

pub fn load_config(conn: &Connection) -> Result<SyncTargetConfig, String> {
    let Some(raw) = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_CONFIG_KEY)? else {
        return Ok(SyncTargetConfig::Disabled);
    };
    serde_json::from_str(&raw).map_err(|_| "backup.sync_invalid_config".into())
}

pub fn resolve_secret(conn: &Connection, runtime: &SyncRuntime) -> Result<Option<String>, String> {
    // Remove legacy plaintext even if the OS store is unavailable. Keep it only
    // in this process so a locked keyring never causes another plaintext write.
    if let Some(legacy) = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_SECRET_KEY)? {
        *runtime.session_secret.lock().map_err(|e| e.to_string())? = Some(legacy.clone());
        remove_legacy_secret(conn)?;
        runtime
            .credentials
            .write(&crate::backup::credentials::key(conn), &legacy)?;
        preferences_repo::store(conn, preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY, "true")?;
    }
    if let Some(secret) = runtime
        .session_secret
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
    {
        if !secret.is_empty() {
            return Ok(Some(secret));
        }
    }
    if preferences_repo::load_bool(conn, preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY)? {
        runtime
            .credentials
            .read(&crate::backup::credentials::key(conn))
    } else {
        Ok(None)
    }
}

pub(super) fn forget_secret(conn: &Connection, runtime: &SyncRuntime) -> Result<(), String> {
    if preferences_repo::load_bool(conn, preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY)? {
        runtime
            .credentials
            .delete(&crate::backup::credentials::key(conn))?;
    }
    preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY)?;
    remove_legacy_secret(conn)
}

pub(super) fn remove_legacy_secret(conn: &Connection) -> Result<(), String> {
    if preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_SECRET_KEY)?.is_none() {
        return Ok(());
    }
    conn.pragma_update(None, "secure_delete", true)
        .map_err(|e| e.to_string())?;
    preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_SECRET_KEY)?;
    // Startup migration owns the connection: overwrite the deleted cell in the
    // main database and discard historical WAL frames before accepting tabs.
    if conn.is_autocommit() {
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn snapshot(conn: &Connection, runtime: &SyncRuntime) -> Result<SyncStateSnapshot, String> {
    let config = load_config(conn).unwrap_or(SyncTargetConfig::Disabled);
    let has_secret = match &config {
        SyncTargetConfig::DirectWebdav { .. } => {
            runtime
                .session_secret
                .lock()
                .map_err(|e| e.to_string())?
                .is_some()
                || preferences_repo::load_bool(conn, preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY)?
        }
        _ => false,
    };
    let connected_account = match &config {
        // A remembered e-mail without the link (a profile saved by an older build) is not a
        // connection: showing it would hide that the account still has to be chosen once.
        SyncTargetConfig::GoogleDriveWeb { .. } if !gdrive_webview::session::is_bound(conn) => None,
        SyncTargetConfig::GoogleDriveWeb { .. } => runtime
            .gdrive
            .connected_email
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(|| {
                preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_GDRIVE_EMAIL_KEY)
                    .ok()
                    .flatten()
            })
            .filter(|s| !s.is_empty()),
        _ => None,
    };
    let last_synced_at = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_LAST_AT_KEY)?
        .and_then(|v| v.parse::<i64>().ok());
    let last_error = runtime
        .last_error
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    Ok(SyncStateSnapshot {
        config,
        has_secret,
        connected_account,
        last_synced_at,
        last_error,
        options: crate::backup::sync_options::load(conn),
        this_device: crate::backup::device::name(),
        last_device: crate::backup::sync_options::last_device(conn),
    })
}

pub fn save_config(
    conn: &Connection,
    runtime: &SyncRuntime,
    config: SyncTargetConfig,
    secret: Option<String>,
) -> Result<SyncStateSnapshot, String> {
    match &config {
        SyncTargetConfig::Disabled => {
            gdrive_webview::session::clear(conn)?;
            *runtime.session_secret.lock().map_err(|e| e.to_string())? = None;
            if let Ok(mut email) = runtime.gdrive.connected_email.lock() {
                *email = None;
            }
            forget_secret(conn, runtime)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_GDRIVE_EMAIL_KEY)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_GDRIVE_AUTHUSER_KEY)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_LAST_DEVICE_KEY)?;
        }
        SyncTargetConfig::GoogleDriveWeb { .. } => {
            *runtime.session_secret.lock().map_err(|e| e.to_string())? = None;
            forget_secret(conn, runtime)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            let _ = resolve_folder_file_path(directory_path)?;
            *runtime.session_secret.lock().map_err(|e| e.to_string())? = None;
            forget_secret(conn, runtime)?;
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            remember_secret,
            nextcloud_server,
            ..
        } => {
            let _ = resolve_webdav_file_url(endpoint_url)?;
            if username.chars().count() > 256 {
                return Err("backup.sync_invalid_config".into());
            }
            if let Some(server) = nextcloud_server {
                let server = crate::backup::nextcloud::normalize_server(server)
                    .map_err(|_| "backup.sync_invalid_config".to_string())?;
                let endpoint = validate_webdav_url(endpoint_url)?;
                if server.host_str() != endpoint.host_str() {
                    return Err("backup.sync_invalid_config".into());
                }
            }
            let same_target = matches!(load_config(conn)?, SyncTargetConfig::DirectWebdav { endpoint_url: old_url, username: old_user, .. } if old_url == *endpoint_url && old_user == *username);
            let effective_secret = match secret {
                Some(value) if !value.is_empty() => Some(value),
                _ if same_target => resolve_secret(conn, runtime)?,
                _ => None,
            };
            if let Some(secret_value) = effective_secret {
                if secret_value.len() > 4096 {
                    return Err("backup.sync_invalid_config".into());
                }
                if *remember_secret {
                    runtime
                        .credentials
                        .write(&crate::backup::credentials::key(conn), &secret_value)?;
                    preferences_repo::store(
                        conn,
                        preferences_repo::BACKUP_SYNC_CREDENTIAL_KEY,
                        "true",
                    )?;
                } else {
                    forget_secret(conn, runtime)?;
                }
                *runtime.session_secret.lock().map_err(|e| e.to_string())? = Some(secret_value);
            } else {
                forget_secret(conn, runtime)?;
                *runtime.session_secret.lock().map_err(|e| e.to_string())? = None;
            }
            preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
        }
    }

    let serialized = serde_json::to_string(&config).map_err(|e| e.to_string())?;
    preferences_repo::store(conn, preferences_repo::BACKUP_SYNC_CONFIG_KEY, &serialized)?;
    *runtime.last_error.lock().map_err(|e| e.to_string())? = None;
    snapshot(conn, runtime)
}

pub(super) fn record_error(runtime: &SyncRuntime, err: &str) {
    if let Ok(mut guard) = runtime.last_error.lock() {
        *guard = Some(err.to_string());
    }
}

pub(super) fn clear_error_and_record_sync(
    conn: &Connection,
    runtime: &SyncRuntime,
    fingerprint: &str,
    timestamp: i64,
) -> Result<(), String> {
    preferences_repo::store(
        conn,
        preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY,
        fingerprint,
    )?;
    preferences_repo::store(
        conn,
        preferences_repo::BACKUP_SYNC_LAST_AT_KEY,
        &timestamp.to_string(),
    )?;
    if let Ok(mut guard) = runtime.last_error.lock() {
        *guard = None;
    }
    Ok(())
}
