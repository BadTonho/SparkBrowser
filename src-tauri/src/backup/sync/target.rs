//! Where the synced file lives: a folder or a WebDAV address, and reading and writing it there.
use super::*;
use crate::backup::{encryption, files, model::BackupDocument};
use crate::database::preferences_repo;
use rusqlite::Connection;
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn validate_webdav_url(raw: &str) -> Result<url::Url, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return Err("backup.sync_invalid_url".into());
    }
    let parsed = url::Url::parse(trimmed).map_err(|_| "backup.sync_invalid_url".to_string())?;
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.host_str().is_none() {
        return Err("backup.sync_invalid_url".into());
    }
    match parsed.scheme() {
        "https" => Ok(parsed),
        "http" => {
            let host = parsed.host_str().unwrap_or_default();
            if matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
                Ok(parsed)
            } else {
                Err("backup.sync_https_required".into())
            }
        }
        _ => Err("backup.sync_invalid_url".into()),
    }
}

pub fn resolve_webdav_file_url(raw: &str) -> Result<url::Url, String> {
    let mut url = validate_webdav_url(raw)?;
    let path = url.path().to_string();
    let lower = path.to_lowercase();
    if lower.ends_with(".spark-backup.json") || lower.ends_with(".veloce-backup.json") {
        return Ok(url);
    }
    let normalized = if path.ends_with('/') {
        format!("{path}{SYNC_FILE_NAME}")
    } else {
        format!("{path}/{SYNC_FILE_NAME}")
    };
    url.set_path(&normalized);
    Ok(url)
}

pub fn resolve_folder_file_path(directory_path: &str) -> Result<PathBuf, String> {
    let trimmed = directory_path.trim();
    if trimmed.is_empty() {
        return Err("backup.sync_folder_missing".into());
    }
    let dir = Path::new(trimmed);
    if !dir.is_dir() {
        return Err("backup.sync_folder_missing".into());
    }
    Ok(dir.join(SYNC_FILE_NAME))
}

/// The folder file to read: the current name, or the old one when only that exists.
pub fn resolve_folder_pull_path(directory_path: &str) -> Result<PathBuf, String> {
    let current = resolve_folder_file_path(directory_path)?;
    let legacy = current.with_file_name(LEGACY_SYNC_FILE_NAME);
    Ok(if !current.is_file() && legacy.is_file() {
        legacy
    } else {
        current
    })
}

/// The pre-rename twin of a directory-derived WebDAV file URL, if it is one.
pub(super) fn legacy_webdav_file_url(url: &url::Url) -> Option<url::Url> {
    let path = url.path();
    let base = path.strip_suffix(SYNC_FILE_NAME)?;
    let mut legacy = url.clone();
    legacy.set_path(&format!("{base}{LEGACY_SYNC_FILE_NAME}"));
    Some(legacy)
}

#[cfg(test)]
pub(in crate::backup) fn legacy_webdav_file_url_for_test(url: &url::Url) -> Option<url::Url> {
    legacy_webdav_file_url(url)
}

pub fn push_document_to_target(
    conn: &Connection,
    runtime: &SyncRuntime,
    document: &BackupDocument,
    only_if_changed: bool,
) -> Result<SyncPushResult, String> {
    let config = load_config(conn)?;
    if config == SyncTargetConfig::Disabled {
        return Err("backup.sync_not_configured".into());
    }

    let groups = crate::backup::sync_options::groups(conn);
    let mut filtered = document.clone();
    crate::backup::sync_filter::filter(&mut filtered, &groups);
    let document = &filtered;
    let current_fp = crate::backup::sync_filter::fingerprint(document, &groups)?;
    let previous_fp = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;

    let target_exists = match &config {
        SyncTargetConfig::Folder { directory_path, .. } => resolve_folder_file_path(directory_path)
            .map(|p| p.is_file())
            .unwrap_or(false),
        SyncTargetConfig::DirectWebdav { .. } | SyncTargetConfig::GoogleDriveWeb { .. } => true,
        SyncTargetConfig::Disabled => false,
    };

    if only_if_changed && target_exists && previous_fp.as_deref() == Some(current_fp.as_str()) {
        let state = snapshot(conn, runtime)?;
        return Ok(SyncPushResult {
            synced: false,
            skipped_unchanged: true,
            last_synced_at: state.last_synced_at,
            state,
        });
    }

    let password = encryption::write_password(conn, &runtime.credentials)?;
    let write_result = match &config {
        SyncTargetConfig::Disabled | SyncTargetConfig::GoogleDriveWeb { .. } => {
            Err("backup.sync_not_configured".to_string())
        }
        SyncTargetConfig::Folder { directory_path, .. } => resolve_folder_file_path(directory_path)
            .and_then(|file_path| files::write_with(&file_path, document, password.as_deref())),
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => {
            let secret = resolve_secret(conn, runtime)?;
            webdav_put(
                endpoint_url,
                username,
                secret.as_deref(),
                document,
                password.as_deref(),
            )
        }
    };

    if let Err(err) = write_result {
        record_error(runtime, &err);
        return Err(err);
    }

    let now = crate::state::tab_model::TabInfo::current_epoch_secs() as i64;
    clear_error_and_record_sync(conn, runtime, &current_fp, now)?;
    crate::backup::sync_options::record_device(conn, document.device.as_deref())?;
    let state = snapshot(conn, runtime)?;
    Ok(SyncPushResult {
        synced: true,
        skipped_unchanged: false,
        last_synced_at: Some(now),
        state,
    })
}

pub fn pull_document_from_target(
    conn: &Connection,
    runtime: &SyncRuntime,
) -> Result<BackupDocument, String> {
    let config = load_config(conn)?;
    let password = encryption::read_password(conn, &runtime.credentials);
    let read_result = match &config {
        SyncTargetConfig::Disabled | SyncTargetConfig::GoogleDriveWeb { .. } => {
            Err("backup.sync_not_configured".to_string())
        }
        SyncTargetConfig::Folder { directory_path, .. } => {
            let file_path = resolve_folder_pull_path(directory_path)?;
            if !file_path.is_file() {
                Err("backup.sync_file_not_found".to_string())
            } else {
                files::read_with(&file_path, password.as_deref())
            }
        }
        SyncTargetConfig::DirectWebdav {
            endpoint_url,
            username,
            ..
        } => {
            let secret = resolve_secret(conn, runtime)?;
            webdav_get(
                endpoint_url,
                username,
                secret.as_deref(),
                password.as_deref(),
            )
        }
    };

    match read_result {
        Ok(doc) => {
            if let Ok(mut guard) = runtime.last_error.lock() {
                *guard = None;
            }
            Ok(doc)
        }
        Err(err) => {
            record_error(runtime, &err);
            Err(err)
        }
    }
}

pub(super) fn build_http_client() -> Result<reqwest::blocking::Client, String> {
    crate::network::http::blocking_client()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("backup.sync_network_failed: {e}"))
}

pub(super) fn apply_auth(
    request: reqwest::blocking::RequestBuilder,
    username: &str,
    secret: Option<&str>,
) -> reqwest::blocking::RequestBuilder {
    let user = username.trim();
    match (user.is_empty(), secret.filter(|s| !s.is_empty())) {
        (false, Some(pass)) => request.basic_auth(user, Some(pass)),
        (false, None) => request.basic_auth(user, None::<&str>),
        (true, Some(token)) => request.bearer_auth(token),
        (true, None) => request,
    }
}

/// A request builder for the WebDAV target, with its authentication.
pub(super) fn webdav_requester(
    username: &str,
    secret: Option<&str>,
) -> Result<impl Fn(reqwest::Method, url::Url) -> reqwest::blocking::RequestBuilder, String> {
    let client = build_http_client()?;
    let user = username.to_string();
    let secret = secret.map(str::to_string);
    Ok(move |method, url| apply_auth(client.request(method, url), &user, secret.as_deref()))
}

/// Keeping a version never stops a send: a failure is logged and the send goes on.
pub(super) fn report_version_failure(result: Result<(), String>) {
    if let Err(error) = result {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "backup",
            "the replaced sync file could not be kept as a version",
            &error,
        );
    }
}

pub fn webdav_put(
    endpoint_url: &str,
    username: &str,
    secret: Option<&str>,
    document: &BackupDocument,
    password: Option<&str>,
) -> Result<(), String> {
    let bytes = files::encode(document, password)?;
    let url = resolve_webdav_file_url(endpoint_url)?;
    let client = build_http_client()?;
    let request = apply_auth(
        client
            .put(url)
            .header("Content-Type", "application/json")
            .body(bytes),
        username,
        secret,
    );
    let response = request
        .send()
        .map_err(|e| format!("backup.sync_network_failed: {e}"))?;
    if response.status().as_u16() == 401 || response.status().as_u16() == 403 {
        return Err("backup.sync_auth_failed".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "backup.sync_network_failed: HTTP {}",
            response.status().as_u16()
        ));
    }
    Ok(())
}

pub fn webdav_get(
    endpoint_url: &str,
    username: &str,
    secret: Option<&str>,
    password: Option<&str>,
) -> Result<BackupDocument, String> {
    let url = resolve_webdav_file_url(endpoint_url)?;
    match webdav_get_url(url.clone(), username, secret, password) {
        Err(error) if error == "backup.sync_file_not_found" => match legacy_webdav_file_url(&url) {
            Some(legacy) => webdav_get_url(legacy, username, secret, password),
            None => Err(error),
        },
        other => other,
    }
}

pub(super) fn webdav_get_url(
    url: url::Url,
    username: &str,
    secret: Option<&str>,
    password: Option<&str>,
) -> Result<BackupDocument, String> {
    let client = build_http_client()?;
    let request = apply_auth(
        client.get(url).header("Accept", "application/json"),
        username,
        secret,
    );
    let response = request
        .send()
        .map_err(|e| format!("backup.sync_network_failed: {e}"))?;
    if response.status().as_u16() == 401 || response.status().as_u16() == 403 {
        return Err("backup.sync_auth_failed".into());
    }
    if response.status().as_u16() == 404 {
        return Err("backup.sync_file_not_found".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "backup.sync_network_failed: HTTP {}",
            response.status().as_u16()
        ));
    }
    let mut bytes = Vec::new();
    response
        .take(files::MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("backup.sync_network_failed: {e}"))?;
    files::decode_with(&bytes, password)
}
