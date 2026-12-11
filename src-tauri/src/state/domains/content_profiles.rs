use crate::sync::Mutex;
use crate::window::workspace_data::ContentProfile;
use std::collections::HashMap;

/// Actual profile associated with each resident document, independent of workspace metadata.
#[derive(Default)]
pub(crate) struct ContentProfiles(Mutex<HashMap<String, ContentProfile>>);
impl ContentProfiles {
    pub(crate) fn matches(&self, label: &str, profile: &ContentProfile) -> Result<bool, String> {
        Ok(self.0.lock().map_err(|e| e.to_string())?.get(label) == Some(profile))
    }
    pub(crate) fn remember(&self, label: &str, profile: ContentProfile) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .insert(label.into(), profile);
        Ok(())
    }
    /// One document label for each distinct profile, with that profile, in a stable order.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn one_label_per_profile(&self) -> Result<Vec<(String, ContentProfile)>, String> {
        let mut by_profile: HashMap<ContentProfile, String> = HashMap::new();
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
    use std::path::PathBuf;

    #[test]
    fn profile_changes_and_unknown_documents_require_recreation() {
        let profiles = ContentProfiles::default();
        assert!(!profiles.matches("tab", &ContentProfile::Default).unwrap());
        profiles.remember("tab", ContentProfile::Default).unwrap();
        assert!(profiles.matches("tab", &ContentProfile::Default).unwrap());
        let account = ContentProfile::Directory(PathBuf::from("accounts/fixture"));
        assert!(!profiles.matches("tab", &account).unwrap());
        profiles.remember("tab", account.clone()).unwrap();
        assert!(profiles.matches("tab", &account).unwrap());
        let named = ContentProfile::Named([7u8; 16]);
        assert!(!profiles.matches("tab", &named).unwrap());
        profiles
            .remember("other-tab", ContentProfile::Default)
            .unwrap();
        profiles.remember("same-account", account.clone()).unwrap();
        profiles.remember("named-tab", named.clone()).unwrap();
        assert_eq!(
            profiles.one_label_per_profile().unwrap(),
            vec![
                ("named-tab".to_string(), named),
                ("other-tab".to_string(), ContentProfile::Default),
                ("same-account".to_string(), account.clone()),
            ]
        );
        profiles.forget("tab").unwrap();
        assert!(!profiles.matches("tab", &account).unwrap());
    }
}
