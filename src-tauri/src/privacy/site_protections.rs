//! Per-site protection settings (Shields up/down, trackers, scripts, fingerprinting, cookies, forget on close).
use super::frame_host::FRAME_HOST;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_SITE_ENTRIES: usize = 500;

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookiePolicy {
    #[default]
    BlockThirdParty,
    AllowAll,
    BlockAll,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteProtection {
    #[serde(default = "default_true")]
    pub shields_up: bool,
    #[serde(default = "default_true")]
    pub block_trackers: bool,
    #[serde(default)]
    pub block_scripts: bool,
    #[serde(default = "default_true")]
    pub block_fingerprinting: bool,
    #[serde(default)]
    pub cookie_policy: CookiePolicy,
    #[serde(default)]
    pub forget_on_close: bool,
}

impl SiteProtection {
    /// Whether going to `next` changes the scripts that pages receive when they are loaded. The
    /// other choices are read by the native filters at each request.
    pub fn changes_page_scripts(&self, next: &Self) -> bool {
        self.shields_up != next.shields_up
            || self.block_trackers != next.block_trackers
            || self.block_fingerprinting != next.block_fingerprinting
    }
}

impl Default for SiteProtection {
    fn default() -> Self {
        Self {
            shields_up: true,
            block_trackers: true,
            block_scripts: false,
            block_fingerprinting: true,
            cookie_policy: CookiePolicy::BlockThirdParty,
            forget_on_close: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteProtections {
    #[serde(default)]
    pub sites: BTreeMap<String, SiteProtection>,
}

/// Normalizes a URL or host into a canonical site key (lowercase, without leading `www.`).
/// Returns `None` for non-HTTP(S) URLs or invalid hostnames.
pub fn normalize_site_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let host = if let Ok(parsed) = url::Url::parse(trimmed) {
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }
        parsed.host_str()?.to_ascii_lowercase()
    } else if trimmed.contains(':') {
        return None;
    } else {
        trimmed.split('/').next().unwrap_or("").to_ascii_lowercase()
    };
    let host = host.trim_end_matches('.');
    let canonical = host.strip_prefix("www.").unwrap_or(host);
    if canonical.is_empty()
        || canonical.len() > 253
        || !canonical
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    Some(canonical.to_string())
}

/// Returns the registrable-ish base domain for first-party vs third-party comparison.
fn base_domain(host: &str) -> &str {
    let host = host.trim_end_matches('.');
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() <= 2 {
        return host;
    }
    let last_two = [parts[parts.len() - 2], parts[parts.len() - 1]];
    let multi_tld = matches!(
        (last_two[0], last_two[1]),
        (
            "com" | "org" | "net" | "gov" | "edu" | "co",
            "br" | "uk" | "au" | "jp" | "nz" | "za"
        )
    );
    let keep = if multi_tld && parts.len() >= 3 { 3 } else { 2 };
    let start = host.len()
        - parts[parts.len() - keep..]
            .iter()
            .map(|p| p.len())
            .sum::<usize>()
        - (keep - 1);
    &host[start..]
}

pub fn is_third_party(target: &url::Url, owner: &url::Url) -> bool {
    let (Some(t), Some(o)) = (target.host_str(), owner.host_str()) else {
        return false;
    };
    !base_domain(&t.to_ascii_lowercase()).eq_ignore_ascii_case(base_domain(&o.to_ascii_lowercase()))
}

impl SiteProtections {
    pub fn get_for_host(&self, host: &str) -> SiteProtection {
        normalize_site_host(host)
            .and_then(|key| self.sites.get(&key).cloned())
            .unwrap_or_default()
    }

    pub fn get_for_url(&self, url: &url::Url) -> SiteProtection {
        if !matches!(url.scheme(), "http" | "https") {
            return SiteProtection::default();
        }
        url.host_str()
            .map(|h| self.get_for_host(h))
            .unwrap_or_default()
    }

    pub fn set_for_host(
        &mut self,
        raw_host: &str,
        value: SiteProtection,
    ) -> Result<String, String> {
        let key = normalize_site_host(raw_host).ok_or("Invalid site host")?;
        if value == SiteProtection::default() {
            self.sites.remove(&key);
        } else {
            if !self.sites.contains_key(&key) && self.sites.len() >= MAX_SITE_ENTRIES {
                return Err("Too many per-site protection rules".into());
            }
            self.sites.insert(key.clone(), value);
        }
        Ok(key)
    }

    pub fn should_forget(&self, raw_host: &str) -> bool {
        let p = self.get_for_host(raw_host);
        p.shields_up && p.forget_on_close
    }

    pub fn disabled_adblock_hosts(&self) -> Vec<String> {
        self.sites
            .iter()
            .filter(|(_, p)| !p.shields_up || !p.block_trackers)
            .map(|(host, _)| host.clone())
            .collect()
    }
}

/// Builds a lightweight document-start anti-fingerprinting script that respects per-site rules.
pub fn build_fingerprint_script(global_shield: bool, protections: &SiteProtections) -> String {
    if !global_shield {
        return String::new();
    }
    let disabled: Vec<&str> = protections
        .sites
        .iter()
        .filter(|(_, p)| !p.shields_up || !p.block_fingerprinting)
        .map(|(host, _)| host.as_str())
        .collect();
    let disabled_json = serde_json::to_string(&disabled).unwrap_or_else(|_| "[]".into());
    // A document whose site cannot be known (sandboxed or `data:` frames) is protected: its code
    // could otherwise read the real values and hand them to the page that made it.
    format!(
        "(() => {{\n  const disabled = new Set({disabled_json});\n  const host = ({FRAME_HOST}).toLowerCase().replace(/^www\\./, '');\n  if (disabled.has(host)) return;\n  {}\n}})();",
        include_str!("fingerprint_shield.js")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_script_finds_the_site_of_a_frame_and_protects_one_without_a_site() {
        let mut map = SiteProtections::default();
        map.set_for_host(
            "https://www.excepted.example/",
            SiteProtection {
                block_fingerprinting: false,
                ..Default::default()
            },
        )
        .unwrap();
        let script = build_fingerprint_script(true, &map);
        assert!(script.contains("const disabled = new Set([\"excepted.example\"]);"));
        // The inherited origin names the site when the address does not, and only a listed
        // site is left unprotected: an unknown one must not be.
        assert!(script.contains(&format!("const host = ({FRAME_HOST}).toLowerCase()")));
        assert!(script.contains("if (disabled.has(host)) return;"));
        assert!(!script.contains("!host"));
        assert!(build_fingerprint_script(false, &map).is_empty());
    }

    #[test]
    fn only_the_choices_carried_by_page_scripts_change_them() {
        let base = SiteProtection::default();
        for change in [
            |p: &mut SiteProtection| p.shields_up = false,
            |p: &mut SiteProtection| p.block_trackers = false,
            |p: &mut SiteProtection| p.block_fingerprinting = false,
        ] {
            let mut next = base.clone();
            change(&mut next);
            assert!(base.changes_page_scripts(&next));
            assert!(next.changes_page_scripts(&base));
        }
        let native_only = SiteProtection {
            block_scripts: true,
            cookie_policy: CookiePolicy::BlockAll,
            forget_on_close: true,
            ..base.clone()
        };
        assert!(!base.changes_page_scripts(&native_only));
    }

    #[test]
    fn normalizes_hosts_and_rejects_internal_urls() {
        assert_eq!(
            normalize_site_host("https://www.YouTube.com/watch?v=1"),
            Some("youtube.com".into())
        );
        assert_eq!(
            normalize_site_host("sub.example.com"),
            Some("sub.example.com".into())
        );
        assert_eq!(normalize_site_host("spark://newtab"), None);
        assert_eq!(normalize_site_host("about:blank"), None);
    }

    #[test]
    fn third_party_detection_respects_subdomains_and_country_tlds() {
        let yt = url::Url::parse("https://www.youtube.com/watch").unwrap();
        let m_yt = url::Url::parse("https://m.youtube.com/api").unwrap();
        let tracker = url::Url::parse("https://doubleclick.net/pixel").unwrap();
        assert!(!is_third_party(&m_yt, &yt));
        assert!(is_third_party(&tracker, &yt));

        let br1 = url::Url::parse("https://www.uol.com.br/").unwrap();
        let br2 = url::Url::parse("https://img.uol.com.br/a.png").unwrap();
        let br3 = url::Url::parse("https://other.com.br/t.js").unwrap();
        assert!(!is_third_party(&br2, &br1));
        assert!(is_third_party(&br3, &br1));
    }

    #[test]
    fn default_rules_are_pruned_and_custom_rules_persist() {
        let mut map = SiteProtections::default();
        let custom = SiteProtection {
            block_scripts: true,
            forget_on_close: true,
            ..Default::default()
        };
        assert_eq!(
            map.set_for_host("https://www.example.com/a", custom.clone()),
            Ok("example.com".into())
        );
        assert_eq!(map.get_for_host("example.com"), custom);
        assert!(map.should_forget("https://www.example.com/b"));

        assert_eq!(
            map.set_for_host("example.com", SiteProtection::default()),
            Ok("example.com".into())
        );
        assert!(map.sites.is_empty());
    }
}
