//! An explicitly selected, persistent cookie profile and Google account index.
use super::*;
use crate::window::workspace_data::ContentProfile;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const KEY: &str = "backup_sync_google_session_v2";
const LOGIN: &str = "backup.sync_gdrive_login_required";
/// The code the interface understands, plus which check failed. One code covers many causes, so the
/// reason after the colon is what tells them apart in the technical details.
pub(super) fn login(reason: &str) -> String {
    format!("{LOGIN}: {reason}")
}

#[derive(Clone, Serialize, Deserialize)]
struct Binding {
    #[serde(default)]
    directory: Option<PathBuf>,
    #[serde(default)]
    named_profile: Option<[u8; 16]>,
    authuser: String,
    email: Option<String>,
}

impl Binding {
    fn from_profile(profile: ContentProfile, authuser: String) -> Self {
        match profile {
            ContentProfile::Default => Self {
                directory: None,
                named_profile: None,
                authuser,
                email: None,
            },
            ContentProfile::Directory(dir) => Self {
                directory: Some(dir),
                named_profile: None,
                authuser,
                email: None,
            },
            ContentProfile::Named(id) => Self {
                directory: None,
                named_profile: Some(id),
                authuser,
                email: None,
            },
        }
    }

    fn profile(&self) -> ContentProfile {
        if let Some(id) = self.named_profile {
            ContentProfile::Named(id)
        } else if let Some(dir) = &self.directory {
            ContentProfile::Directory(dir.clone())
        } else {
            ContentProfile::Default
        }
    }

    fn accept_email(&mut self, email: Option<&str>) -> Result<(), String> {
        let email = email
            .filter(|value| !value.is_empty())
            .ok_or_else(|| login("account-email-not-detected"))?;
        if self
            .email
            .as_deref()
            .is_some_and(|expected| !expected.eq_ignore_ascii_case(email))
        {
            return Err(login("account-email-changed"));
        }
        self.email = Some(email.to_owned());
        Ok(())
    }
}

fn select_profile_view(
    tabs: Vec<crate::state::tab_model::TabInfo>,
    expected: &ContentProfile,
    mut profile: impl FnMut(&str) -> Result<ContentProfile, String>,
    mut resident: impl FnMut(&str) -> bool,
) -> Option<String> {
    tabs.into_iter()
        .find(|tab| {
            !tab.is_ephemeral
                && resident(&tab.id)
                && profile(&tab.id).is_ok_and(|actual| &actual == expected)
        })
        .map(|tab| tab.id)
}

/// Called only when the shell supplies the tab opened by account selection.
/// The caller serializes tab operations so the profile cannot change here.
pub(crate) fn bind(app: &AppHandle, id: &str) -> Result<(), String> {
    let state = app.state::<BrowserState>();
    let tab = state
        .snapshot_tabs()
        .into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| login("tab-not-found"))?;
    let authuser = selected_account(&tab)?;
    if app
        .get_webview(&crate::state::tab_model::webview_label_for_tab(id))
        .is_none()
    {
        return Err(login("tab-webview-missing"));
    }
    let binding = Binding::from_profile(
        crate::window::workspace_data::content_directory(app, id)?,
        authuser,
    );
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    let conn = db.as_ref().ok_or_else(|| login("database-unavailable"))?;
    preferences_repo::store(
        conn,
        KEY,
        &serde_json::to_string(&binding).map_err(|_| login("binding-not-saved"))?,
    )?;
    preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_GDRIVE_EMAIL_KEY)?;
    preferences_repo::remove(conn, preferences_repo::BACKUP_SYNC_FINGERPRINT_KEY)?;
    let service = app.state::<BackupService>();
    *service
        .sync
        .gdrive
        .connected_email
        .lock()
        .map_err(|_| login("state-unavailable"))? = None;
    Ok(())
}

fn selected_account(tab: &crate::state::tab_model::TabInfo) -> Result<String, String> {
    let url = Url::parse(&tab.url).map_err(|_| login("tab-url-invalid"))?;
    if tab.is_ephemeral
        || url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(login("tab-is-not-a-drive-page"));
    }
    extract_authuser_from_url(url.as_str()).ok_or_else(|| login("account-index-not-found"))
}

fn load(app: &AppHandle) -> Result<Binding, String> {
    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    let raw = preferences_repo::load(
        db.as_ref().ok_or_else(|| login("database-unavailable"))?,
        KEY,
    )?
    .ok_or_else(|| login("account-not-linked"))?;
    serde_json::from_str(&raw).map_err(|_| login("binding-unreadable"))
}

pub(super) fn resolve_gdrive_session_context(
    app: &AppHandle,
) -> Result<(ContentProfile, String, Option<String>), String> {
    let binding = load(app)?;
    let expected = binding.profile();
    let state = app.state::<BrowserState>();
    // Any resident view in the *same* persistent profile has the same cookie
    // manager. Never switch to an active tab in another profile or to main.
    let id = select_profile_view(
        state.snapshot_tabs(),
        &expected,
        |id| crate::window::workspace_data::content_directory(app, id),
        |id| {
            app.get_webview(&crate::state::tab_model::webview_label_for_tab(id))
                .is_some()
        },
    );
    Ok((expected, binding.authuser, id))
}

/// An account index can be reassigned after Google login/logout. Verify the
/// actual identity before every upload/download, and pin the first identity.
pub(super) fn verify_email(app: &AppHandle, email: Option<&str>) -> Result<(), String> {
    let mut binding = load(app)?;
    binding.accept_email(email)?;
    let state = app.state::<BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    preferences_repo::store(
        db.as_ref().ok_or_else(|| login("database-unavailable"))?,
        KEY,
        &serde_json::to_string(&binding).map_err(|_| login("binding-not-saved"))?,
    )
}

/// Whether the explicit profile/account link exists. Older builds stored only an e-mail and an
/// account index, which is not enough to sync.
pub(crate) fn is_bound(conn: &rusqlite::Connection) -> bool {
    preferences_repo::load(conn, KEY).ok().flatten().is_some()
}

pub(crate) fn clear(conn: &rusqlite::Connection) -> Result<(), String> {
    preferences_repo::remove(conn, KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_selection_never_falls_back_to_another_identity_or_disposable_tab() {
        use crate::state::tab_model::TabInfo;
        let mut tabs: Vec<_> = ["other", "private", "selected"]
            .into_iter()
            .map(|id| {
                TabInfo::new(
                    id.into(),
                    "https://example.test/".into(),
                    "ws-personal".into(),
                    id == "other",
                )
            })
            .collect();
        tabs[1].is_ephemeral = true;
        let chosen = ContentProfile::Directory(PathBuf::from("selected-profile"));
        let profile = |id: &str| {
            Ok(if id == "other" {
                ContentProfile::Default
            } else {
                chosen.clone()
            })
        };
        assert_eq!(
            select_profile_view(tabs.clone(), &chosen, profile, |_| true).as_deref(),
            Some("selected")
        );
        assert!(
            select_profile_view(tabs.clone(), &chosen, profile, |id| id != "selected").is_none()
        );
        assert!(
            select_profile_view(tabs, &chosen, |_| Err("unavailable".into()), |_| true).is_none()
        );
        let mut binding = Binding::from_profile(chosen, "0".into());
        assert!(binding.accept_email(None).is_err());
        binding.accept_email(Some("fixture@example.test")).unwrap();
        assert!(binding.accept_email(Some("other@example.test")).is_err());
        assert_eq!(binding.email.as_deref(), Some("fixture@example.test"));
        binding.accept_email(Some("FIXTURE@example.test")).unwrap();
    }
    #[test]
    fn account_selection_requires_a_persistent_https_drive_tab() {
        let mut tab = crate::state::tab_model::TabInfo::new(
            "tab-1".into(),
            "https://drive.google.com/drive/u/2/my-drive".into(),
            "ws-personal".into(),
            true,
        );
        assert_eq!(selected_account(&tab).unwrap(), "2");
        tab.is_ephemeral = true;
        assert!(selected_account(&tab).is_err());
        tab.is_ephemeral = false;
        for url in [
            "https://example.test/?next=drive.google.com",
            "http://drive.google.com/drive/u/2/my-drive",
            "https://drive.google.com:444/drive/u/2/my-drive",
            "https://user@drive.google.com/drive/u/2/my-drive",
        ] {
            tab.url = url.into();
            assert!(selected_account(&tab).is_err());
        }
    }
}
