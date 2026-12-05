use crate::{
    database::{
        bookmarks_repo::BookmarkData, notes_repo::PageNote, saved_sessions_repo::SavedSession,
        site_search_repo::SiteSearchShortcut,
    },
    state::{split_layout::SplitLayout, tab_model::TabInfo, workspace_model::WorkspaceItem},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_BYTES: u64 = 32 * 1024 * 1024;
pub const FORMAT: &str = "spark-backup";
/// Format tag of files written before the app was renamed; still accepted when reading.
pub const LEGACY_FORMAT: &str = "veloce-backup";
pub fn is_backup_format(tag: &str) -> bool {
    tag == FORMAT || tag == LEGACY_FORMAT
}
/// Format 8 adds appearance/wallpaper preferences, per-site privacy protections, and recent history;
/// versions 1–7 stay readable.
pub const CURRENT_VERSION: u32 = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupAppearance {
    pub theme: String,
    pub palette: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_accent: Option<String>,
    pub window_style: String,
    pub glass_variant: String,
    pub modal_opacity: f64,
    pub modal_blur: u8,
    pub themed_browser_bars: bool,
    pub toolbar_location: String,
    pub compact_toolbar: bool,
    pub wide_address_bar: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titlebar_action_order: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown_titlebar_actions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupHistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExtensionBackupSource {
    Store { store_id: String },
    Unpacked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub source: ExtensionBackupSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupVaultEntry {
    pub id: String,
    pub blob: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupVaultRecord {
    pub id: String,
    pub kind: String,
    pub blob: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupVault {
    pub header: String,
    pub auto_lock_minutes: u32,
    #[serde(default)]
    pub require_hello: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<BackupVaultEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<BackupVaultRecord>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupPreferences {
    #[serde(default)]
    pub auto_skip_ads_enabled: bool,
    #[serde(default)]
    pub pip_window_shadow: bool,
    #[serde(default)]
    pub workspace_isolation: bool,
    #[serde(default = "default_settings_display")]
    pub settings_display: String,
    pub tab_layout: String,
    pub show_bookmarks_bar: bool,
    pub overlay_blur_px: u8,
    pub workspace_switcher_display: String,
    pub default_search_engine: String,
    pub auto_hibernate_mode: serde_json::Value,
    pub resident_limit: usize,
    #[serde(default)]
    pub hibernation_exemptions: Vec<String>,
    #[serde(default = "default_ask_download_destination")]
    pub ask_download_destination: bool,
    pub language: String,
    pub keyboard_shortcuts: BTreeMap<String, Vec<ShortcutBinding>>,
    #[serde(default)]
    pub site_zoom: Vec<crate::database::site_zoom_repo::SiteZoom>,
    pub update_channel: crate::updates::model::UpdateChannel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<BackupAppearance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wallpaper_presets: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_wallpaper: Option<String>,
}
fn default_ask_download_destination() -> bool {
    true
}
fn default_settings_display() -> String {
    "popup".into()
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutBinding {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupTab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub workspace_id: String,
    pub is_pinned: bool,
    pub is_active: bool,
}
impl From<&TabInfo> for BackupTab {
    fn from(tab: &TabInfo) -> Self {
        Self {
            id: tab.id.clone(),
            title: tab.title.clone(),
            url: tab.url.clone(),
            workspace_id: tab.workspace_id.clone(),
            is_pinned: tab.is_pinned,
            is_active: tab.is_active,
        }
    }
}
impl BackupTab {
    pub fn tab(&self) -> TabInfo {
        let mut tab = TabInfo::new(
            self.id.clone(),
            self.url.clone(),
            self.workspace_id.clone(),
            self.is_active,
        );
        tab.title = self.title.clone();
        tab.is_pinned = self.is_pinned;
        tab.is_hibernated = !self.is_active;
        tab
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupData {
    pub bookmarks: BookmarkData,
    pub workspaces: Vec<WorkspaceItem>,
    pub sessions: Vec<SavedSession>,
    pub notes: Vec<PageNote>,
    pub site_search: Vec<SiteSearchShortcut>,
    pub tabs: Vec<BackupTab>,
    pub split_layouts: Vec<SplitLayout>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub site_protections: BTreeMap<String, crate::privacy::site_protections::SiteProtection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<BackupHistoryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<BackupExtension>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<BackupVault>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupDocument {
    pub format: String,
    pub version: u32,
    pub created_at: i64,
    /// The computer that wrote the file (format 7). Not part of the fingerprint: the same data
    /// sent from two computers is the same backup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub data: BackupData,
    pub preferences: BackupPreferences,
}
#[derive(Clone, Serialize)]
pub struct BackupConflict {
    pub kind: String,
    pub key: String,
    pub reason: String,
}
/// What a restore touches. Workspaces own their tabs and split layouts; bookmarks own their folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreGroup {
    Workspaces,
    Bookmarks,
    Sessions,
    Notes,
    SiteSearch,
    Privacy,
    History,
    Extensions,
    Vault,
    Settings,
    Shortcuts,
}
impl RestoreGroup {
    pub const ALL: [Self; 11] = [
        Self::Workspaces,
        Self::Bookmarks,
        Self::Sessions,
        Self::Notes,
        Self::SiteSearch,
        Self::Privacy,
        Self::History,
        Self::Extensions,
        Self::Vault,
        Self::Settings,
        Self::Shortcuts,
    ];
    pub const DATA: [Self; 9] = [
        Self::Workspaces,
        Self::Bookmarks,
        Self::Sessions,
        Self::Notes,
        Self::SiteSearch,
        Self::Privacy,
        Self::History,
        Self::Extensions,
        Self::Vault,
    ];
    /// What sync sends when nothing was chosen: everything but the password vault, which leaves the
    /// computer only when the person chooses it (see `vault_policy`).
    pub const SYNC_DEFAULT: [Self; 10] = [
        Self::Workspaces,
        Self::Bookmarks,
        Self::Sessions,
        Self::Notes,
        Self::SiteSearch,
        Self::Privacy,
        Self::History,
        Self::Extensions,
        Self::Settings,
        Self::Shortcuts,
    ];
    /// Workspaces stay merge-only: replacing them would tear down live tabs and webviews.
    pub const REPLACEABLE: [Self; 8] = [
        Self::Bookmarks,
        Self::Sessions,
        Self::Notes,
        Self::SiteSearch,
        Self::Privacy,
        Self::History,
        Self::Extensions,
        Self::Vault,
    ];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreMode {
    #[default]
    Merge,
    Replace,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreOptions {
    pub groups: Vec<RestoreGroup>,
    #[serde(default)]
    pub mode: RestoreMode,
}
impl Default for RestoreOptions {
    fn default() -> Self {
        Self {
            groups: RestoreGroup::ALL.to_vec(),
            mode: RestoreMode::Merge,
        }
    }
}
impl RestoreOptions {
    pub fn has(&self, group: RestoreGroup) -> bool {
        self.groups.contains(&group)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.groups.is_empty() {
            return Err("backup.nothing_selected".into());
        }
        let mut seen = std::collections::HashSet::new();
        if !self.groups.iter().all(|group| seen.insert(*group)) {
            return Err("backup.invalid_selection".into());
        }
        Ok(())
    }
    /// Preferences to queue: the backup's values for picked groups, current values for the rest.
    pub fn preferences(
        &self,
        current: &BackupPreferences,
        incoming: &BackupPreferences,
    ) -> Option<BackupPreferences> {
        let (settings, shortcuts) = (
            self.has(RestoreGroup::Settings),
            self.has(RestoreGroup::Shortcuts),
        );
        match (settings, shortcuts) {
            (false, false) => None,
            (true, true) => Some(incoming.clone()),
            (true, false) => {
                let mut mixed = incoming.clone();
                mixed.keyboard_shortcuts = current.keyboard_shortcuts.clone();
                Some(mixed)
            }
            (false, true) => {
                let mut mixed = current.clone();
                mixed.keyboard_shortcuts = incoming.keyboard_shortcuts.clone();
                Some(mixed)
            }
        }
    }
}
#[derive(Clone, Serialize)]
pub struct BackupPreview {
    pub token: String,
    /// Backup creation time (epoch seconds) and its format version.
    pub created_at: i64,
    pub version: u32,
    pub mode: RestoreMode,
    pub groups: Vec<RestoreGroup>,
    pub counts: BTreeMap<String, usize>,
    pub added: BTreeMap<String, usize>,
    /// Local rows that replace mode will delete, per kind.
    pub removed: BTreeMap<String, usize>,
    pub skipped: Vec<BackupConflict>,
    pub preferences: BackupPreferences,
}
#[derive(Clone, Serialize)]
pub struct PreferenceTask {
    pub id: String,
    pub preferences: BackupPreferences,
    pub error: Option<String>,
}
#[derive(Serialize)]
pub struct BackupImportResult {
    pub added: BTreeMap<String, usize>,
    pub removed: BTreeMap<String, usize>,
    /// Groups whose local rows were replaced by this import.
    pub replaced: Vec<RestoreGroup>,
    /// Local history entry holding the pre-replace state, when one was taken.
    pub safety_snapshot: Option<String>,
    pub skipped: Vec<BackupConflict>,
    pub pending_preferences: Option<PreferenceTask>,
    pub snapshot: crate::state::browser_state::TabSnapshot,
    pub workspaces: Vec<WorkspaceItem>,
}
