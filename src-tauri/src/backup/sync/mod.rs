//! Sync of the backup with a folder, a WebDAV server or Google Drive: the target and its state.
mod config;
mod run;
mod start;
mod target;
mod versions;

pub use config::*;
pub use run::*;
pub use start::*;
#[cfg(test)]
pub(in crate::backup) use target::legacy_webdav_file_url_for_test;
pub use target::*;
pub use versions::*;

use crate::backup::{
    gdrive_webview,
    model::{BackupDocument, BackupImportResult, BackupPreview},
    service,
};
use crate::sync::Mutex;
use serde::{Deserialize, Serialize};

pub const SYNC_FILE_NAME: &str = "browser.spark-backup.json";

/// Name used before the rename. Pulls fall back to it so an existing backup is not orphaned.
pub const LEGACY_SYNC_FILE_NAME: &str = "browser.veloce-backup.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SyncTargetConfig {
    #[default]
    Disabled,
    GoogleDriveWeb {
        auto_save: bool,
        #[serde(default)]
        apply_preferences_on_direct_pull: bool,
    },
    Folder {
        directory_path: String,
        auto_save: bool,
        #[serde(default)]
        apply_preferences_on_direct_pull: bool,
    },
    DirectWebdav {
        endpoint_url: String,
        username: String,
        remember_secret: bool,
        auto_save: bool,
        #[serde(default)]
        apply_preferences_on_direct_pull: bool,
        /// Set when the target was made by signing in to Nextcloud: the server it belongs to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nextcloud_server: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncStateSnapshot {
    pub config: SyncTargetConfig,
    pub has_secret: bool,
    pub connected_account: Option<String>,
    pub last_synced_at: Option<i64>,
    pub last_error: Option<String>,
    /// How often the automatic sync runs and whether it is paused.
    pub options: crate::backup::sync_options::SyncOptions,
    /// The name of this computer, as written into the files it sends.
    pub this_device: String,
    /// The computer that wrote the file in the cloud, as last seen by a send or a download.
    pub last_device: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncPushResult {
    pub synced: bool,
    pub skipped_unchanged: bool,
    pub last_synced_at: Option<i64>,
    pub state: SyncStateSnapshot,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncPullResponse {
    Preview {
        source_token: String,
        preview: Box<BackupPreview>,
        state: SyncStateSnapshot,
    },
    Imported {
        result: Box<BackupImportResult>,
        state: SyncStateSnapshot,
    },
}

/// What the check made when Spark opened.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncStartResponse {
    /// The option is off, sync is off or paused: nothing was downloaded.
    Skipped { state: SyncStateSnapshot },
    /// A successful read proved the remote file does not exist.
    Empty { state: SyncStateSnapshot },
    /// The file in the cloud is the one this computer last sent or applied.
    UpToDate {
        state: SyncStateSnapshot,
        local_changed: bool,
    },
    /// Only the cloud changed: its file was applied.
    Applied {
        result: Box<BackupImportResult>,
        state: SyncStateSnapshot,
    },
    /// This computer and the cloud both changed: the person reviews before anything is applied.
    Review {
        source_token: String,
        preview: Box<BackupPreview>,
        state: SyncStateSnapshot,
    },
}

#[derive(Default)]
pub struct SyncRuntime {
    pub credentials: std::sync::Arc<crate::backup::credentials::Credentials>,
    pub session_secret: Mutex<Option<String>>,
    pub last_error: Mutex<Option<String>>,
    pub gdrive: gdrive_webview::GDriveWebRuntime,
}

pub fn fingerprint_hex(doc: &BackupDocument) -> Result<String, String> {
    let bytes = service::fingerprint(&doc.data, &doc.preferences)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
