use crate::sync::Mutex;
use std::{collections::HashMap, path::PathBuf};

/// Actual profile associated with each resident document, independent of workspace metadata.
#[derive(Default)]
pub(crate) struct ContentProfiles(Mutex<HashMap<String, Option<PathBuf>>>);
impl ContentProfiles {
    pub(crate) fn matches(&self, label: &str, profile: &Option<PathBuf>) -> Result<bool, String> {
        Ok(self.0.lock().map_err(|e| e.to_string())?.get(label) == Some(profile))
    }
    pub(crate) fn remember(&self, label: &str, profile: Option<PathBuf>) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .insert(label.into(), profile);
        Ok(())
    }
    /// One document label for each distinct profile, with that profile, in a stable order.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn one_label_per_profile(&self) -> Result<Vec<(String, Option<PathBuf>)>, String> {
        let mut by_profile: HashMap<Option<PathBuf>, String> = HashMap::new();
        for (label, profile) in self.0.lock().map_err(|e| e.to_string())?.iter() {
            let kept = by_profile
                .entry(profile.clone())
                .or_insert_with(|| label.clone());
            if label < kept {
                kept.clone_from(label);
            }
        }
        let mut labels: Vec<_> = by_profile
            .into_iter()
            .map(|(profile, label)| (label, profile))
            .collect();
        labels.sort();
        Ok(labels)
    }
    pub(crate) fn forget(&self, label: &str) -> Result<(), String> {
        self.0.lock().map_err(|e| e.to_string())?.remove(label);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_changes_and_unknown_documents_require_recreation() {
        let profiles = ContentProfiles::default();
        assert!(!profiles.matches("tab", &None).unwrap());
        profiles.remember("tab", None).unwrap();
        assert!(profiles.matches("tab", &None).unwrap());
        let account = Some(PathBuf::from("accounts/fixture"));
        assert!(!profiles.matches("tab", &account).unwrap());
        profiles.remember("tab", account.clone()).unwrap();
        assert!(profiles.matches("tab", &account).unwrap());
        assert!(!profiles
            .matches("tab", &Some(PathBuf::from("workspaces/other")))
            .unwrap());
        profiles.remember("other-tab", None).unwrap();
        profiles.remember("same-account", account.clone()).unwrap();
        assert_eq!(
            profiles.one_label_per_profile().unwrap(),
            vec![
                ("other-tab".to_string(), None),
                ("same-account".to_string(), account.clone()),
            ]
        );
        profiles.forget("tab").unwrap();
        assert!(!profiles.matches("tab", &account).unwrap());
    }
}
