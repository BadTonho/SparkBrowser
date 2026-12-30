use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShutdownPurpose {
    #[default]
    Exit,
    InstallUpdate,
    RestartRuntime,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ShutdownRisk {
    pub id: String,
    pub title: String,
    pub url: String,
    pub form: bool,
    pub media: bool,
    pub native_download: bool,
}
/// A page download that closing would lose, named so the review can say which file.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ShutdownDownload {
    pub id: String,
    pub file_name: String,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct ShutdownReview {
    pub revision: u64,
    pub tabs: Vec<ShutdownRisk>,
    pub downloads: Vec<String>,
    pub native_downloads: Vec<ShutdownDownload>,
}
impl ShutdownReview {
    pub fn has_risks(&self) -> bool {
        !self.tabs.is_empty() || !self.downloads.is_empty() || !self.native_downloads.is_empty()
    }
    /// True when every risk in `current` was already present in this approved review.
    /// If activity shrinks (for example, media pauses while the dialog is open), closing may
    /// proceed without forcing another review round.
    pub fn covers(&self, current: &Self) -> bool {
        let tabs_covered = current.tabs.iter().all(|tab| {
            self.tabs.iter().any(|approved| {
                approved.id == tab.id
                    && approved.url == tab.url
                    && (!tab.form || approved.form)
                    && (!tab.media || approved.media)
                    && (!tab.native_download || approved.native_download)
            })
        });
        let downloads_covered = current
            .downloads
            .iter()
            .all(|dl| self.downloads.iter().any(|approved| approved == dl));
        let native_covered = current
            .native_downloads
            .iter()
            .all(|dl| self.native_downloads.iter().any(|approved| approved == dl));
        tabs_covered && downloads_covered && native_covered
    }
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct ShutdownState {
    #[serde(skip)]
    pub pending_windows: std::collections::HashSet<String>,
    pub purpose: ShutdownPurpose,
    pub revision: u64,
    pub phase: String,
    pub attempt: Option<String>,
    pub update_version: Option<String>,
    pub review: Option<ShutdownReview>,
    pub error: Option<String>,
}

impl ShutdownState {
    pub fn acknowledge(&mut self, attempt: &str, window: &str) -> Result<bool, String> {
        if self.phase != "flushing"
            || self.attempt.as_deref() != Some(attempt)
            || !self.pending_windows.remove(window)
        {
            return Err("shutdown.stale_attempt".into());
        }
        Ok(self.pending_windows.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_window_must_save_once_for_this_attempt() {
        let mut state = ShutdownState {
            phase: "flushing".into(),
            attempt: Some("new".into()),
            pending_windows: ["main".into(), "window-2".into()].into(),
            ..Default::default()
        };
        assert!(!state.acknowledge("new", "main").unwrap());
        assert!(state.acknowledge("new", "main").is_err());
        assert!(state.acknowledge("old", "window-2").is_err());
        assert!(state.acknowledge("new", "window-2").unwrap());
    }

    fn risk(id: &str, url: &str, form: bool, media: bool, native_download: bool) -> ShutdownRisk {
        ShutdownRisk {
            id: id.into(),
            title: id.into(),
            url: url.into(),
            form,
            media,
            native_download,
        }
    }

    #[test]
    fn approved_review_covers_equal_or_reduced_activity_but_rejects_new_risks() {
        let approved = ShutdownReview {
            revision: 2,
            tabs: vec![risk("t1", "https://video.test", false, true, false)],
            downloads: vec!["dl-1".into()],
            native_downloads: vec![ShutdownDownload {
                id: "n1".into(),
                file_name: "archive.zip".into(),
            }],
        };

        // Identical activity is covered.
        assert!(approved.covers(&approved));
        // Activity that paused or finished before commit is still covered (never bounces back to an empty review).
        assert!(approved.covers(&ShutdownReview::default()));
        // A new risk flag on the same tab requires a fresh review.
        let escalated = ShutdownReview {
            tabs: vec![risk("t1", "https://video.test", true, true, false)],
            ..Default::default()
        };
        assert!(!approved.covers(&escalated));
        // A new tab or download requires a fresh review.
        let new_tab = ShutdownReview {
            tabs: vec![risk("t2", "https://other.test", false, true, false)],
            ..Default::default()
        };
        assert!(!approved.covers(&new_tab));
        let new_dl = ShutdownReview {
            downloads: vec!["dl-1".into(), "dl-2".into()],
            ..Default::default()
        };
        assert!(!approved.covers(&new_dl));
    }
}
