//! Post-restore synchronization for extensions from a backup.
//! Store extensions are reinstalled asynchronously from the Chrome Web Store; unpacked extensions
//! never carry local disk paths in backups and are skipped cleanly.
use super::model::{BackupExtension, ExtensionBackupSource};
use std::collections::HashMap;
use tauri::AppHandle;

pub fn is_store_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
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
}
