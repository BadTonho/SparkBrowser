//! Which Lumen release to download. The list comes from GitHub and only chooses: what is installed
//! depends on the signature of the file (`bundle.rs`).
use super::bundle::{Version, MAX_BUNDLE_BYTES};
use serde::{Deserialize, Serialize};

pub const RELEASES_URL: &str =
    "https://api.github.com/repos/TonhoStudios/lumen/releases?per_page=30";
const DOWNLOAD_PREFIX: &str = "https://github.com/TonhoStudios/lumen/releases/download/";
pub const MAX_LIST_BYTES: usize = 4 * 1024 * 1024;

#[cfg(all(windows, target_arch = "x86_64"))]
pub const ASSET: Option<&str> = Some("windows-x64-update.lup");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const ASSET: Option<&str> = Some("linux-x64-update.lup");
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
pub const ASSET: Option<&str> = None;

/// Stable ignores what GitHub marks as a pre-release. Beta takes the newest of both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub version: Version,
    pub url: String,
    pub bytes: u64,
}

/// The newest release of `channel` that has a file for this system.
pub fn newest(list: &str, channel: Channel) -> Result<Option<Download>, String> {
    let releases: Vec<Release> = serde_json::from_str(list).map_err(|e| e.to_string())?;
    Ok(releases
        .into_iter()
        .filter(|release| !release.draft && (channel == Channel::Beta || !release.prerelease))
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?)?;
            let asset = release
                .assets
                .into_iter()
                .find(|asset| Some(asset.name.as_str()) == ASSET)?;
            let url = format!("{DOWNLOAD_PREFIX}{}/{}", release.tag_name, asset.name);
            let usable =
                asset.browser_download_url == url && (1..=MAX_BUNDLE_BYTES).contains(&asset.size);
            usable.then_some(Download {
                version,
                url,
                bytes: asset.size,
            })
        })
        .max_by_key(|download| download.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, draft: bool, url: Option<&str>) -> serde_json::Value {
        let name = ASSET.unwrap();
        let url = url.map_or(format!("{DOWNLOAD_PREFIX}{tag}/{name}"), str::to_owned);
        serde_json::json!({ "tag_name": tag, "prerelease": prerelease, "draft": draft,
            "assets": [{ "name": name, "size": 10, "browser_download_url": url }] })
    }

    #[test]
    fn each_channel_gets_its_newest_usable_release() {
        let list = serde_json::json!([
            release("v0.9.0", false, false, None),
            release("v0.10.0", false, false, None),
            release("v0.11.0", true, false, None),
            release("v0.12.0", false, true, None),
            release("v0.13.0", false, false, Some("https://example.com/update.lup")),
            release("sdk/go/v0.14.0", false, false, None),
            { "tag_name": "v0.15.0", "prerelease": false, "assets": [] },
        ])
        .to_string();
        let version = |channel| newest(&list, channel).unwrap().unwrap().version;
        assert_eq!(version(Channel::Stable), Version(0, 10, 0));
        assert_eq!(version(Channel::Beta), Version(0, 11, 0));
        let only_beta = serde_json::json!([release("v0.1.0", true, false, None)]).to_string();
        assert_eq!(newest(&only_beta, Channel::Stable), Ok(None));
        assert!(newest("{}", Channel::Beta).is_err());
    }
}
