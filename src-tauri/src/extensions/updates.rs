//! Automatic updates of Chrome Web Store extensions, as Chrome does them: a minute after start-up and
//! then every few hours, the store's update service is asked whether each store extension has a
//! newer version for the engine's Chromium version. A newer one is downloaded, verified and put in
//! place of the installed copy (see `store_install`), keeping the extension on or off as it was.
use crate::database::extensions_repo;
use std::time::Duration;
use tauri::AppHandle;

const FIRST_CHECK_AFTER: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(5 * 60 * 60);
/// Preference that turns the automatic checks off. They are on unless it holds `false`.
const AUTO_UPDATE_KEY: &str = "extensions_auto_update";

/// Whether store extensions are checked for updates by themselves (on by default, as in Chrome).
pub fn auto_update(conn: &rusqlite::Connection) -> Result<bool, String> {
    Ok(crate::database::preferences_repo::load(conn, AUTO_UPDATE_KEY)?.as_deref() != Some("false"))
}

/// Turns the automatic update checks on or off. The checks send the store the ids and versions of
/// the store extensions installed, as Chrome does.
pub fn set_auto_update(conn: &rusqlite::Connection, enabled: bool) -> Result<(), String> {
    crate::database::preferences_repo::store(
        conn,
        AUTO_UPDATE_KEY,
        if enabled { "true" } else { "false" },
    )
}

/// The version in the store's answer when it offers an update: its `<updatecheck>` element has
/// `status="ok"` and a `version`. `noupdate` and errors give `None`.
pub fn offered_version(response: &str) -> Option<String> {
    let start = response.find("<updatecheck")?;
    let element = &response[start..start + response[start..].find('>')?];
    let attribute = |name: &str| {
        let marker = format!(" {name}=\"");
        let at = element.find(&marker)? + marker.len();
        Some(element[at..at + element[at..].find('"')?].to_string())
    };
    (attribute("status")? == "ok")
        .then(|| attribute("version"))
        .flatten()
}

/// Asks the store whether extension `id` at `version` has an update for the engine's Chromium.
fn check(id: &str, version: &str) -> Result<Option<String>, String> {
    let engine = super::crx::engine_version().unwrap_or_else(|| "130.0.0.0".into());
    let url = format!(
        "https://clients2.google.com/service/update2/crx?prodversion={engine}&acceptformat=crx3&x=id%3D{id}%26v%3D{version}%26uc"
    );
    let response = crate::network::http::blocking_client()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.text())
        .map_err(|e| format!("The update check failed: {e}"))?;
    Ok(offered_version(&response).filter(|offered| {
        super::crx::version_at_least(offered, version) == Some(true) && offered != version
    }))
}

/// Checks every store extension once and installs the updates found. Returns how many were updated.
pub async fn update_all(app: &AppHandle) -> Result<usize, String> {
    super::ensure_supported()?;
    let store: Vec<(String, String, bool)> = super::with_database(app, extensions_repo::get_all)?
        .into_iter()
        .filter_map(|record| {
            record
                .store_id
                .map(|id| (id, record.version, record.enabled))
        })
        .collect();
    let mut updated = 0;
    for (id, version, enabled) in store {
        let (check_id, check_version) = (id.clone(), version.clone());
        let offered = match super::io::run(move || check(&check_id, &check_version)).await {
            Ok(Some(offered)) => offered,
            Ok(None) => continue,
            Err(error) => {
                crate::error_log::report(
                    crate::error_log::Level::Info,
                    "extensions",
                    &format!("Could not check {id} for updates"),
                    &error,
                );
                continue;
            }
        };
        let _operation = super::operation_lock().await;
        match super::store_install(app, &id, enabled).await {
            Ok(_) => {
                updated += 1;
                crate::error_log::report(
                    crate::error_log::Level::Info,
                    "extensions",
                    &format!("Extension {id} updated from {version} to {offered}"),
                    "",
                );
            }
            Err(error) => crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                &format!(
                    "Extension {id} could not be updated to {offered}; the installed copy stays"
                ),
                &error,
            ),
        }
    }
    Ok(updated)
}

/// Starts the periodic update checks.
pub fn start(app: AppHandle) {
    if super::ensure_supported().is_err() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            let wanted = super::with_database(&app, auto_update).unwrap_or_else(|error| {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "extensions",
                    "Whether extensions update by themselves could not be read; they are checked",
                    &error,
                );
                true
            });
            if !wanted {
                tokio::time::sleep(CHECK_EVERY).await;
                continue;
            }
            if let Err(error) = update_all(&app).await {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "extensions",
                    "The extension update check could not run",
                    &error,
                );
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_are_on_until_turned_off() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::database::preferences_repo::initialize_preferences_table(&conn).unwrap();
        assert!(auto_update(&conn).unwrap());
        set_auto_update(&conn, false).unwrap();
        assert!(!auto_update(&conn).unwrap());
        set_auto_update(&conn, true).unwrap();
        assert!(auto_update(&conn).unwrap());
    }

    #[test]
    fn reads_the_version_the_store_offers() {
        let update = r#"<?xml version="1.0" encoding="UTF-8"?><gupdate xmlns="http://www.google.com/update2/response" protocol="2.0" server="prod"><daystart elapsed_days="7000"/><app appid="cjpalhdlnbpafiamejdnhcphjbkeiagm" cohort="1::" status="ok"><updatecheck codebase="https://clients2.googleusercontent.com/crx/blobs/x.crx" fp="1.abc" hash_sha256="abc" protected="0" size="4000000" status="ok" version="1.62.0"/></app></gupdate>"#;
        assert_eq!(offered_version(update).as_deref(), Some("1.62.0"));
        let none = r#"<gupdate><app appid="x" status="ok"><updatecheck status="noupdate"/></app></gupdate>"#;
        assert_eq!(offered_version(none), None);
        assert_eq!(offered_version("<html>error</html>"), None);
    }

    /// Asks the real store about an old version of uBlock Origin Lite (needs the network).
    #[test]
    #[ignore]
    fn the_real_store_offers_an_update_for_an_old_version() {
        let offered = check("ddkjiahejlhfcafbddmgiahcphecmpfh", "0.0.1").unwrap();
        assert!(offered.is_some(), "an update is offered");
        let latest = offered.unwrap();
        assert_eq!(
            check("ddkjiahejlhfcafbddmgiahcphecmpfh", &latest).unwrap(),
            None
        );
    }
}
