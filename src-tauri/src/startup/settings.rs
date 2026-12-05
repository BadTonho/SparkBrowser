//! The settings saved in the profile that services read once at start-up: autofill, downloads,
//! backup secrets, privacy protections, history retention, error reports and the taskbar.
use crate::database::{history_repo, preferences_repo};
use crate::state::browser_state::BrowserState;
use crate::{auto_report, autofill, backup, downloads, privacy, taskbar};
use rusqlite::Connection;
use tauri::{AppHandle, Manager};

pub fn apply(app: &AppHandle, conn: &Connection) -> std::io::Result<()> {
    let state = app.state::<BrowserState>();
    app.state::<autofill::AutofillService>()
        .apply(autofill::load_settings(conn).map_err(std::io::Error::other)?);
    app.state::<downloads::location::DownloadLocation>()
        .load(conn)
        .map_err(std::io::Error::other)?;
    app.state::<downloads::security::Policy>().load(conn);
    apply_backup_secrets(app, conn)?;
    if let Some(settings) = tracking_settings(conn, preferences_repo::TRACKING_CLEANING_KEY) {
        state
            .policies()
            .set_tracking_settings(settings)
            .map_err(|_| std::io::Error::other("Tracking settings unavailable"))?;
    }
    if let Some(settings) = tracking_settings(conn, preferences_repo::GPC_KEY) {
        state
            .policies()
            .set_gpc_settings(settings)
            .map_err(|_| std::io::Error::other("GPC settings unavailable"))?;
    }
    if let Some(settings) = tracking_settings(conn, preferences_repo::SHIELD_EXCEPTIONS_KEY) {
        state
            .policies()
            .set_shield_settings(settings)
            .map_err(|_| std::io::Error::other("Shield settings unavailable"))?;
    }
    if let Some(site_protections) =
        preferences_repo::load(conn, preferences_repo::SITE_PROTECTIONS_KEY)
            .ok()
            .flatten()
            .and_then(|value| {
                serde_json::from_str::<privacy::site_protections::SiteProtections>(&value).ok()
            })
    {
        state
            .policies()
            .set_site_protections(site_protections)
            .map_err(|_| std::io::Error::other("Site protections unavailable"))?;
    }
    state.policies().set_workspace_isolation(
        preferences_repo::load_bool(conn, preferences_repo::WORKSPACE_ISOLATION_KEY)
            .unwrap_or(false),
    );
    let history_retention = history_repo::HistoryRetention::from_preference(
        preferences_repo::load(conn, preferences_repo::HISTORY_RETENTION_KEY)
            .ok()
            .flatten(),
    );
    state
        .policies()
        .set_history_retention_months(history_retention.state_value());
    auto_report::start(
        app,
        preferences_repo::load_bool(conn, preferences_repo::AUTO_ERROR_REPORT_KEY).unwrap_or(false),
    );
    app.state::<taskbar::TaskbarService>()
        .set_sites_enabled(!is_off(conn, preferences_repo::TASKBAR_SITES_KEY));
    state.policies().set_allow_popups(
        preferences_repo::load_bool(conn, preferences_repo::ALLOW_POPUPS_KEY).unwrap_or(false),
    );
    state.policies().https_only().set_enabled(
        preferences_repo::load_bool(conn, preferences_repo::HTTPS_ONLY_KEY).unwrap_or(false),
    );
    state
        .policies()
        .set_smart_screen_enabled(!is_off(conn, preferences_repo::SMART_SCREEN_KEY));
    history_repo::prune_expired(
        conn,
        history_retention,
        history_repo::current_unix_timestamp(),
    )
    .map_err(std::io::Error::other)
}

/// Moves secrets saved under the pre-rename names, and notes when the sync secret cannot be read
/// from the system's secure storage, so Settings can say so.
fn apply_backup_secrets(app: &AppHandle, conn: &Connection) -> std::io::Result<()> {
    let service = app.state::<backup::service::BackupService>();
    // Secrets saved under the pre-rename names follow the profile; a locked keyring just retries next start.
    crate::error_log::ignored(backup::migrate_legacy_secrets(
        conn,
        &service.sync.credentials,
    ));
    let legacy_credential = preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_SECRET_KEY)
        .map_err(std::io::Error::other)?
        .is_some();
    if legacy_credential && backup::sync::resolve_secret(conn, &service.sync).is_err() {
        *service
            .sync
            .last_error
            .lock()
            .map_err(|_| std::io::Error::other("Sync state unavailable"))? =
            Some("backup.sync_secure_storage_failed".into());
    }
    Ok(())
}

/// Tracking-parameter settings saved under `key`, if they are there and valid.
fn tracking_settings(
    conn: &Connection,
    key: &str,
) -> Option<privacy::tracking_parameters::TrackingSettings> {
    preferences_repo::load(conn, key)
        .ok()
        .flatten()
        .and_then(|value| {
            serde_json::from_str::<privacy::tracking_parameters::TrackingSettings>(&value).ok()
        })
        .and_then(|settings| settings.validate().ok())
}

/// Whether a setting that is on unless turned off was saved as `false`.
fn is_off(conn: &Connection, key: &str) -> bool {
    preferences_repo::load(conn, key).ok().flatten().as_deref() == Some("false")
}
