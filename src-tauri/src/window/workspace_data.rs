//! Opt-in per-workspace and per-account-container data isolation for content WebViews.
//!
//! - On **Windows**, new isolated workspaces, account containers and Google Drive sync use
//!   WebView2 Multi-Profile (`ContentProfile::Named`), sharing a single Chromium Browser/GPU/Network
//!   process tree while keeping cookies, storage, permissions and extensions isolated per profile.
//!   Existing legacy folders on disk (`webview-workspaces/<id>`, `webview-accounts/<id>`) stay on
//!   `ContentProfile::Directory` so existing sessions are never lost.
//! - **Ephemeral tabs** always use a temporary `ContentProfile::Directory` so closing the tab
//!   physically removes its folder immediately.
//! - On **Linux**, every isolated workspace/container continues to use `ContentProfile::Directory`.

use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub const WORKSPACE_DATA_DIR: &str = "webview-workspaces";
pub const ACCOUNT_DATA_DIR: &str = "webview-accounts";
const MAX_VERBATIM_ID_BYTES: usize = 48;

/// How a content WebView isolates its browsing data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContentProfile {
    /// Default browser profile.
    #[default]
    Default,
    /// Dedicated user data folder (Linux, ephemeral tabs, and legacy Windows folders).
    Directory(PathBuf),
    /// Named WebView2 profile inside the shared browser environment (Windows Multi-Profile).
    Named([u8; 16]),
}

impl ContentProfile {
    /// Applies this profile to a Tauri `WebviewBuilder`.
    pub fn apply<R: tauri::Runtime>(
        self,
        builder: tauri::webview::WebviewBuilder<R>,
    ) -> tauri::webview::WebviewBuilder<R> {
        match self {
            ContentProfile::Default => builder,
            ContentProfile::Directory(dir) => builder.data_directory(dir),
            ContentProfile::Named(id) => builder.data_store_identifier(id),
        }
    }
}

/// Deterministic 16-byte WebView2 profile identifier for a domain-scoped key.
fn derive_profile_id(domain: &str, key: &str) -> [u8; 16] {
    let mut hasher = Sha256::new();
    hasher.update(domain.as_bytes());
    hasher.update(b":");
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let mut id = [0u8; 16];
    id.copy_from_slice(&digest[..16]);
    id
}

pub fn workspace_profile_id(workspace_id: &str) -> [u8; 16] {
    derive_profile_id("spark-ws", workspace_id)
}

pub fn account_profile_id(container_id: &str) -> [u8; 16] {
    derive_profile_id("spark-acct", container_id)
}

/// Formats a 16-byte profile identifier into the WebView2 `SetProfileName` string (`sp-<32 hex>`).
/// Matches the formatting in `tauri-runtime-wry`'s Windows Multi-Profile patch.
pub fn profile_name(id: [u8; 16]) -> String {
    let mut name = String::with_capacity(35);
    name.push_str("sp-");
    for byte in id {
        use std::fmt::Write;
        let _ = write!(&mut name, "{byte:02x}");
    }
    name
}

/// Resolves whether a legacy directory should be kept (`Directory`) or a Windows Multi-Profile
/// (`Named`) should be used. Existing folders on disk stay on `Directory` so logins are preserved.
fn resolve_persistent_profile(legacy_folder: PathBuf, named_id: [u8; 16]) -> ContentProfile {
    #[cfg(windows)]
    {
        if legacy_folder.is_dir() {
            ContentProfile::Directory(legacy_folder)
        } else {
            ContentProfile::Named(named_id)
        }
    }
    #[cfg(not(windows))]
    {
        let _ = named_id;
        ContentProfile::Directory(legacy_folder)
    }
}

/// A workspace id may only act as a folder name when it already is one.
pub fn is_verbatim_id(workspace_id: &str) -> bool {
    let bytes = workspace_id.as_bytes();
    !workspace_id.is_empty()
        && bytes.len() <= MAX_VERBATIM_ID_BYTES
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-' || *byte == b'_'
        })
        && !workspace_id.ends_with('-')
        && !matches!(
            workspace_id,
            "con"
                | "prn"
                | "aux"
                | "nul"
                | "com1"
                | "com2"
                | "com3"
                | "com4"
                | "com5"
                | "com6"
                | "com7"
                | "com8"
                | "com9"
                | "lpt1"
                | "lpt2"
                | "lpt3"
                | "lpt4"
                | "lpt5"
                | "lpt6"
                | "lpt7"
                | "lpt8"
                | "lpt9"
        )
}

/// Preserve legacy lowercase folders; case-sensitive or host-dependent ids
/// hash in full so different database identities never collapse on disk.
pub fn folder_name(workspace_id: &str) -> String {
    if is_verbatim_id(workspace_id) {
        workspace_id.to_owned()
    } else {
        format!("h-{:x}", Sha256::digest(workspace_id.as_bytes()))
    }
}

fn enabled(app: &AppHandle) -> bool {
    app.state::<crate::state::browser_state::BrowserState>()
        .policies()
        .workspace_isolation()
}

/// Returns the per-workspace profile while isolation stays enabled.
pub fn workspace_profile(app: &AppHandle, workspace_id: &str) -> Result<ContentProfile, String> {
    if !enabled(app) {
        return Ok(ContentProfile::Default);
    }
    let legacy = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Failed to resolve the workspace data root: {e}"))?
        .join(WORKSPACE_DATA_DIR)
        .join(folder_name(workspace_id));
    Ok(resolve_persistent_profile(
        legacy,
        workspace_profile_id(workspace_id),
    ))
}

/// Content profile for a tab's WebView. Unknown tabs fall back to the active workspace so creation
/// can still proceed inside a scoped profile.
pub fn content_directory(app: &AppHandle, tab_id: &str) -> Result<ContentProfile, String> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    {
        let tabs = state
            .session()
            .tabs()
            .lock()
            .map_err(|_| "Tab state unavailable")?;
        if let Some(tab) = tabs.iter().find(|tab| tab.id == tab_id) {
            if tab.is_ephemeral {
                return crate::window::ephemeral::ephemeral_directory(app, tab_id)
                    .map(ContentProfile::Directory);
            }
            if let Some(id) = &tab.container_id {
                if !crate::database::account_containers_repo::valid_id(id) {
                    return Err("Invalid account container ID".into());
                }
                let db = state
                    .infrastructure()
                    .db()
                    .lock()
                    .map_err(|e| e.to_string())?;
                let conn = db.as_ref().ok_or("Database unavailable")?;
                let available: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM account_containers WHERE id=?1 AND deleting=0)",
                        [id],
                        |row| row.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                if !available {
                    return Err("Account container unavailable".into());
                }
                let legacy = app
                    .path()
                    .app_local_data_dir()
                    .map_err(|e| e.to_string())?
                    .join(ACCOUNT_DATA_DIR)
                    .join(id);
                return Ok(resolve_persistent_profile(legacy, account_profile_id(id)));
            }
        }
    }
    if !enabled(app) {
        return Ok(ContentProfile::Default);
    }
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let workspace_id = state
        .session()
        .tabs()
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|tab| tab.id == tab_id)
        .map(|tab| tab.workspace_id.clone())
        .or_else(|| {
            state
                .session()
                .active_workspace_id()
                .lock()
                .ok()
                .map(|id| id.clone())
        })
        .ok_or_else(|| "Workspace unavailable".to_string())?;
    workspace_profile(app, &workspace_id)
}

/// Schedules deletion of a named WebView2 profile via `ICoreWebView2Profile8::Delete()` when a
/// resident view of that profile is open, or removes its closed `EBWebView/<name>` directory on
/// a best-effort basis.
pub fn delete_named_profile(app: &AppHandle, id: [u8; 16]) {
    #[cfg(windows)]
    {
        use crate::isolate::PlatformAccess as _;
        let target = ContentProfile::Named(id);
        let name = profile_name(id);
        let resident = app
            .try_state::<crate::state::browser_state::BrowserState>()
            .and_then(|state| {
                state
                    .surfaces()
                    .content_profiles()
                    .one_label_per_profile()
                    .ok()
            })
            .and_then(|entries| {
                entries
                    .into_iter()
                    .find(|(_, profile)| *profile == target)
                    .and_then(|(label, _)| app.get_webview(&label))
            });
        if let Some(view) = resident {
            let name_for_log = name.clone();
            crate::error_log::ignored(view.with_webview_isolated(move |platform| {
                use webview2_com::Microsoft::Web::WebView2::Win32::{
                    ICoreWebView2Profile8, ICoreWebView2_13,
                };
                use windows_core::Interface;

                let result = unsafe { platform.controller().CoreWebView2() }
                    .and_then(|core| core.cast::<ICoreWebView2_13>())
                    .and_then(|core13| unsafe { core13.Profile() })
                    .and_then(|profile| profile.cast::<ICoreWebView2Profile8>())
                    .and_then(|profile8| unsafe { profile8.Delete() });
                if let Err(error) = result {
                    crate::error_log::warn(&format!(
                        "Could not schedule WebView2 named profile deletion for {name_for_log}: {error}"
                    ));
                }
            }));
            return;
        }
        if let Ok(root) = app.path().app_local_data_dir() {
            let folder = root.join("EBWebView").join(&name);
            if folder.is_dir() {
                if let Err(error) = std::fs::remove_dir_all(&folder) {
                    crate::error_log::warn(&format!(
                        "Could not remove closed WebView2 named profile folder {name}: {error}"
                    ));
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (app, id);
}

/// Removes a deleted workspace's data folder and/or named WebView2 profile when nothing uses it.
/// Live WebViews keep their files; the attempt is best effort by design.
pub fn remove(app: &AppHandle, workspace_id: &str) {
    if !enabled(app) {
        return;
    }
    if let Ok(root) = app.path().app_local_data_dir() {
        let folder = root
            .join(WORKSPACE_DATA_DIR)
            .join(folder_name(workspace_id));
        if folder.is_dir() {
            if let Err(error) = std::fs::remove_dir_all(&folder) {
                crate::error_log::warn(&format!("Failed to remove workspace data folder: {error}"));
            }
        }
    }
    delete_named_profile(app, workspace_profile_id(workspace_id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercase_ids_stay_verbatim_and_case_variants_are_isolated() {
        assert_eq!(folder_name("ws-personal"), "ws-personal");
        assert_eq!(folder_name("ws-custom-123"), "ws-custom-123");
        assert_ne!(folder_name("WS-Custom-123"), folder_name("ws-custom-123"));
        assert_ne!(folder_name("ws-Teste"), folder_name("ws-teste"));
    }

    #[test]
    fn traversal_and_separators_never_reach_a_verbatim_folder() {
        for id in [
            "",
            "..",
            "../cookies",
            "a/b",
            "a\\b",
            "a b",
            "é",
            "ws-a/../x",
            "con",
            "COM1",
        ] {
            assert!(!is_verbatim_id(id), "{id} must not be verbatim");
            let name = folder_name(id);
            assert!(
                name.starts_with("h-")
                    && name.len() == 66
                    && name[2..].bytes().all(|byte| byte.is_ascii_hexdigit()),
                "{name} must hash: {name}"
            );
        }
    }

    #[test]
    fn different_ids_never_share_a_folder() {
        let names: Vec<String> = ["a/b", "a b", "a:b"]
            .iter()
            .map(|id| folder_name(id))
            .collect();
        assert_eq!(
            names.len(),
            names.iter().collect::<std::collections::HashSet<_>>().len()
        );
    }

    #[test]
    fn oversized_ids_hash_instead_of_truncating() {
        let long = "ws-".to_string() + &"a".repeat(64);
        assert!(!is_verbatim_id(&long));
        let name = folder_name(&long);
        assert_eq!(name.len(), 66);
        // The digest is deterministic and never approximates another id.
        assert_eq!(folder_name(&long.clone()), name);
        assert_ne!(folder_name(&(long.clone() + "suffix")), name);
    }

    #[test]
    fn named_profile_ids_are_domain_separated_and_valid_webview2_names() {
        let ws = workspace_profile_id("same-id");
        let acct = account_profile_id("same-id");
        assert_ne!(ws, acct);
        for id in [ws, acct] {
            let formatted = profile_name(id);
            assert!(formatted.starts_with("sp-"));
            assert_eq!(formatted.len(), 35);
            assert!(formatted
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
        }
    }

    #[test]
    fn existing_legacy_folder_stays_on_directory_while_new_profile_uses_named_on_windows() {
        let temp = tempfile::tempdir().unwrap();
        let existing = temp.path().join("existing");
        std::fs::create_dir_all(&existing).unwrap();
        let missing = temp.path().join("new-profile");
        let id = workspace_profile_id("work");

        assert_eq!(
            resolve_persistent_profile(existing.clone(), id),
            ContentProfile::Directory(existing)
        );
        #[cfg(windows)]
        assert_eq!(
            resolve_persistent_profile(missing, id),
            ContentProfile::Named(id)
        );
        #[cfg(not(windows))]
        assert_eq!(
            resolve_persistent_profile(missing.clone(), id),
            ContentProfile::Directory(missing)
        );
    }
}
