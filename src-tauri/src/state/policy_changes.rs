use super::{browser_state::BrowserState, tab_checkpoint::TabCheckpoint};
use crate::database::preferences_repo::{self, ADBLOCK_SHIELD_KEY, AUTO_SKIP_ADS_KEY};

impl BrowserState {
    pub(crate) fn load_protection_preferences(&self, conn: &rusqlite::Connection) {
        match preferences_repo::load(conn, ADBLOCK_SHIELD_KEY) {
            Ok(saved) => crate::error_log::ignored(
                self.policies()
                    .set_shield_enabled(saved.as_deref() != Some("false")),
            ),
            Err(error) => {
                crate::error_log::warn(&format!("Could not load Adblock preference: {error}"))
            }
        }
        match preferences_repo::load_bool(conn, AUTO_SKIP_ADS_KEY) {
            Ok(enabled) => self.policies().set_auto_skip_ads_enabled(enabled),
            Err(error) => {
                crate::error_log::warn(&format!("Could not load Auto skip ads preference: {error}"))
            }
        }
    }

    /// A failed preference write must not leave session fallback metadata committed.
    pub(crate) fn commit_content_policy(
        &self,
        key: &str,
        encoded: &str,
        shield_enabled: bool,
    ) -> Result<(), String> {
        TabCheckpoint::commit_transaction(
            self,
            None,
            || self.prepare_content_reset(shield_enabled),
            |conn| crate::database::preferences_repo::store(conn, key, encoded),
        )
    }
}
