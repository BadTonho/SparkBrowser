//! What opening Spark does with a newer file on the target.
use super::*;
use crate::backup::{model::BackupPreferences, service};
use crate::database::preferences_repo;
use tauri::{AppHandle, Manager};

/// What to do with the file in the cloud when Spark opens, from three fingerprints: the file's, this
/// computer's data now, and the one recorded at the last send or apply.
#[derive(Debug, PartialEq, Eq)]
pub enum StartDecision {
    UpToDate,
    Apply,
    Review,
}

pub fn decide_on_start(remote: &str, local: &str, last_synced: Option<&str>) -> StartDecision {
    if last_synced == Some(remote) || remote == local {
        StartDecision::UpToDate
    } else if last_synced == Some(local) {
        StartDecision::Apply
    } else {
        StartDecision::Review
    }
}

/// When Spark opens: downloads the file in the cloud and applies it when only the cloud changed, or
/// prepares a review when this computer changed too. Does nothing when the option is off.
pub async fn sync_on_start(
    app: &AppHandle,
    current_preferences: BackupPreferences,
) -> Result<SyncStartResponse, String> {
    let backup_service = app.state::<service::BackupService>();
    let (enabled, last_fp) = with_db(app, |conn| {
        let options = crate::backup::sync_options::load(conn);
        let now = crate::state::tab_model::TabInfo::current_epoch_secs() as i64;
        let paused = options.paused_until.is_some_and(|until| until > now);
        let on =
            options.pull_on_start && !paused && load_config(conn)? != SyncTargetConfig::Disabled;
        Ok((
            on,
            preferences_repo::load(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?,
        ))
    })?;
    if !enabled {
        let state = with_db(app, |conn| snapshot(conn, &backup_service.sync))?;
        return Ok(SyncStartResponse::Skipped { state });
    }
    let (remote, apply_prefs) = match read_remote(app).await {
        Ok(found) => found,
        // Nothing in the cloud yet is not a failure: the first send creates it.
        Err(error) if error == "backup.sync_file_not_found" => {
            let state = with_db(app, |conn| {
                if let Ok(mut guard) = backup_service.sync.last_error.lock() {
                    *guard = None;
                }
                snapshot(conn, &backup_service.sync)
            })?;
            return Ok(SyncStartResponse::Empty { state });
        }
        Err(error) => return Err(error),
    };
    let groups = with_db(app, |conn| Ok(crate::backup::sync_options::groups(conn)))?;
    let remote_fp = crate::backup::sync_filter::fingerprint(&remote, &groups)?;
    let local = service::capture(app, current_preferences.clone()).await?;
    let local_fp = crate::backup::sync_filter::fingerprint(&local, &groups)?;
    match decide_on_start(&remote_fp, &local_fp, last_fp.as_deref()) {
        StartDecision::UpToDate => {
            let state = with_db(app, |conn| snapshot(conn, &backup_service.sync))?;
            Ok(SyncStartResponse::UpToDate {
                state,
                local_changed: local_fp != remote_fp,
            })
        }
        StartDecision::Apply => {
            let token = backup_service.select(remote)?;
            let (result, state) =
                apply_remote(app, token, apply_prefs, current_preferences).await?;
            Ok(SyncStartResponse::Applied {
                result: Box::new(result),
                state,
            })
        }
        StartDecision::Review => {
            let source_token = backup_service.select(remote)?;
            let preview =
                service::preview(app, None, Some(source_token.clone()), current_preferences)
                    .await?;
            let state = with_db(app, |conn| snapshot(conn, &backup_service.sync))?;
            Ok(SyncStartResponse::Review {
                source_token,
                preview: Box::new(preview),
                state,
            })
        }
    }
}

#[cfg(test)]
mod start_tests {
    use super::{decide_on_start, StartDecision};

    #[test]
    fn opening_applies_only_what_changed_in_the_cloud_alone() {
        // Nothing new in the cloud, or the cloud already holds this computer's data.
        assert_eq!(
            decide_on_start("a", "b", Some("a")),
            StartDecision::UpToDate
        );
        assert_eq!(
            decide_on_start("a", "a", Some("x")),
            StartDecision::UpToDate
        );
        // Another computer sent, and this one did not change since the last sync.
        assert_eq!(decide_on_start("b", "a", Some("a")), StartDecision::Apply);
        // Both changed, or nothing was ever synced here: the person reviews first.
        assert_eq!(decide_on_start("b", "c", Some("a")), StartDecision::Review);
        assert_eq!(decide_on_start("b", "c", None), StartDecision::Review);
    }
}
