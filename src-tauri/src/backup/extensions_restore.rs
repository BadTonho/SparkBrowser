//! Post-restore synchronization for extensions from a backup.
//! Store extensions are reinstalled asynchronously from the Chrome Web Store; unpacked extensions
//! never carry local disk paths in backups and are skipped cleanly.
use super::model::{BackupExtension, ExtensionBackupSource};
use std::collections::HashMap;
use tauri::AppHandle;

pub fn is_store_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The Chrome Web Store id of an installed extension, from its managed folder name. Engine ids of
/// unpacked extensions use the same letters, so the id alone cannot tell a store extension apart.
pub fn store_id_of_path(path: &str) -> Option<String> {
    let name = std::path::Path::new(path).file_name()?.to_str()?;
    is_store_id(name).then(|| name.to_string())
}

/// Applies extension restore actions in the background after a backup commit so network downloads
/// never block the database transaction or UI thread.
pub fn spawn_restore(
    app: AppHandle,
    desired: Vec<BackupExtension>,
    existing: HashMap<String, bool>,
) {
    if desired.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        for ext in desired {
            if let Some(&currently_enabled) = existing.get(&ext.id) {
                if currently_enabled != ext.enabled {
                    if let Err(error) =
                        crate::extensions::toggle_extension(&app, &ext.id, ext.enabled).await
                    {
                        crate::error_log::warn(&format!(
                            "backup extension toggle failed for {}: {error}",
                            ext.id
                        ));
                    }
                }
                continue;
            }
            match ext.source {
                ExtensionBackupSource::Store { store_id } if is_store_id(&store_id) => {
                    let url = format!("https://chromewebstore.google.com/detail/spark/{store_id}");
                    match crate::extensions::install_from_webstore(&app, &url).await {
                        Ok(installed) => {
                            if !ext.enabled {
                                if let Err(error) =
                                    crate::extensions::toggle_extension(&app, &installed.id, false)
                                        .await
                                {
                                    crate::error_log::warn(&format!(
                                        "backup extension disable failed for {}: {error}",
                                        installed.id
                                    ));
                                }
                            }
                        }
                        Err(error) => {
                            crate::error_log::warn(&format!(
                                "backup extension reinstall failed for {store_id}: {error}"
                            ));
                        }
                    }
                }
                _ => {
                    // Unpacked extensions have no portable store ID and stay manual by design.
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::is_store_id;

    #[test]
    fn recognizes_chrome_web_store_ids() {
        assert!(is_store_id("cjpalhdlnbpafiamejdnhcphjbkeiagm"));
        assert!(!is_store_id("ext-0123456789abcdef"));
        assert!(!is_store_id("cjpalhdlnbpafiamejdnhcphjbkeiagz"));
        assert!(!is_store_id("short"));
    }

    #[test]
    fn only_store_folders_give_a_store_id() {
        use super::store_id_of_path;
        let store = std::path::Path::new("data")
            .join("extensions")
            .join("cjpalhdlnbpafiamejdnhcphjbkeiagm");
        assert_eq!(
            store_id_of_path(&store.to_string_lossy()).as_deref(),
            Some("cjpalhdlnbpafiamejdnhcphjbkeiagm")
        );
        assert_eq!(store_id_of_path("data/extensions/local-0123abcd"), None);
        assert_eq!(store_id_of_path("data/extensions/ext-0123abcd"), None);
    }
}
