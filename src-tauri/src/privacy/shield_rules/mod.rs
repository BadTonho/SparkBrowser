//! The shield's own rules: hosts it blocks, elements it hides and the YouTube fields and buttons it
//! acts on. They are published and signed by the `TonhoStudios/spark-filters` repository
//! (docs/en/contributing/shield-rules.md), so they can be fixed without a new Spark release.
//!
//! The rules are data, never code: the scripts that use them are built into Spark. A file is used
//! only when its signature matches `PUBLIC_KEYS` (not the key that signs FFmpeg), every rule passes
//! `check`, its serial is higher than the rules in use and this Spark is at least `min_spark`.
//! The rules current when Spark was built ship inside it (`bundled.json`).
mod updates;

pub use updates::start_updates;

use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

/// Where Spark looks for newer rules.
pub const RULES_URL: &str =
    "https://raw.githubusercontent.com/TonhoStudios/spark-filters/main/published/shield.json";
/// Raw Ed25519 public keys (base64) allowed to sign rules. A new key is added here, and released,
/// before spark-filters starts signing with it.
const PUBLIC_KEYS: &[&str] = &["FpQHISgkE3gR6MC1w3irpu4KLXU4Hpcfn8FUhXz923Y="];
/// The rules current when this Spark was built (a copy of `published/shield.json`).
pub const BUNDLED: &str = include_str!("bundled.json");
const MAX_BYTES: usize = 256 * 1024;
/// The newest rules downloaded, in the filter-lists folder.
const SAVED: &str = "shield-rules.json";

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Rules {
    /// The oldest Spark that understands these rules.
    pub min_spark: String,
    pub blocked_domains: Vec<String>,
    /// Hidden on every site.
    pub hide_selectors: Vec<String>,
    pub youtube: YoutubeRules,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct YoutubeRules {
    /// Removed from the player's data so it has no ads to play.
    pub player_ad_keys: Vec<String>,
    pub hide_selectors: Vec<String>,
    /// Buttons "Auto skip ads" presses.
    pub skip_selectors: Vec<String>,
    /// Classes of the player while it shows an ad.
    pub ad_player_classes: Vec<String>,
    /// Elements that show an ad is playing, for ads without a skip button.
    pub ad_markers: Vec<String>,
}

#[derive(Deserialize)]
struct Payload {
    schema: u32,
    kind: String,
    serial: u64,
    rules: Rules,
}

/// Rules whose signature and contents were checked.
#[derive(Debug)]
pub struct Published {
    pub serial: u64,
    pub rules: Arc<Rules>,
}

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
/// Downloaded rules newer than the bundled ones, once there are any.
static CURRENT: crate::sync::RwLock<Option<Arc<Published>>> = crate::sync::RwLock::new(None);

fn warn(summary: &str, details: &str) {
    crate::error_log::report(
        crate::error_log::Level::Warning,
        "shield-rules",
        summary,
        details,
    );
}

pub fn verify(text: &str) -> Result<Published, String> {
    verify_with(text, PUBLIC_KEYS)
}

fn verify_with(text: &str, keys: &[&str]) -> Result<Published, String> {
    let payload = crate::security::signed::open(text, keys, MAX_BYTES)?;
    let payload: Payload = serde_json::from_str(&payload)
        .map_err(|e| format!("the signed rules are not valid: {e}"))?;
    if payload.schema != 1 || payload.kind != "shield" {
        return Err(format!(
            "unknown rules: schema {} kind {}",
            payload.schema, payload.kind
        ));
    }
    check(&payload.rules)?;
    Ok(Published {
        serial: payload.serial,
        rules: Arc::new(payload.rules),
    })
}

fn is_domain(value: &str) -> bool {
    let label = |part: &str| {
        !part.is_empty()
            && part.len() <= 63
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    };
    value.len() <= 253 && value.contains('.') && value.split('.').all(label)
}

/// Each selector becomes a CSS rule of its own, so nothing may close it or start another.
fn is_selector(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.contains(['{', '}', ';', '@', '<', '>', '\\'])
        && !value.contains("/*")
        && !value.contains("*/")
}

fn is_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 64
        && bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// The same checks as `scripts/check-rules.sh` in spark-filters.
fn check(rules: &Rules) -> Result<(), String> {
    let list = |name: &str, values: &[String], max: usize, valid: fn(&str) -> bool| {
        if values.len() > max {
            return Err(format!("{name}: more than {max} entries"));
        }
        match values.iter().find(|value| !valid(value)) {
            Some(value) => Err(format!("{name}: {value:?} is not allowed")),
            None => Ok(()),
        }
    };
    semver::Version::parse(&rules.min_spark)
        .map_err(|e| format!("min_spark {:?}: {e}", rules.min_spark))?;
    list("blocked_domains", &rules.blocked_domains, 2000, is_domain)?;
    list("hide_selectors", &rules.hide_selectors, 500, is_selector)?;
    let youtube = &rules.youtube;
    list(
        "youtube.player_ad_keys",
        &youtube.player_ad_keys,
        100,
        is_name,
    )?;
    list(
        "youtube.hide_selectors",
        &youtube.hide_selectors,
        500,
        is_selector,
    )?;
    list(
        "youtube.skip_selectors",
        &youtube.skip_selectors,
        500,
        is_selector,
    )?;
    list(
        "youtube.ad_player_classes",
        &youtube.ad_player_classes,
        100,
        is_name,
    )?;
    list("youtube.ad_markers", &youtube.ad_markers, 500, is_selector)
}

/// This Spark is at least the version the rules ask for.
fn understood(rules: &Rules) -> bool {
    let this = semver::Version::parse(env!("CARGO_PKG_VERSION")).ok();
    let needed = semver::Version::parse(&rules.min_spark).ok();
    matches!((this, needed), (Some(this), Some(needed)) if this >= needed)
}

/// The rules built into Spark. The tests check them, so failing here means the binary was changed.
fn bundled() -> Arc<Published> {
    static BUNDLED_RULES: OnceLock<Arc<Published>> = OnceLock::new();
    BUNDLED_RULES
        .get_or_init(|| {
            Arc::new(verify(BUNDLED).unwrap_or_else(|error| {
                crate::error_log::report(
                    crate::error_log::Level::Critical,
                    "shield-rules",
                    "The shield rules built into Spark are not valid",
                    &error,
                );
                Published {
                    serial: 0,
                    rules: Arc::new(Rules::default()),
                }
            }))
        })
        .clone()
}

fn in_use() -> Arc<Published> {
    // `crate::sync::RwLock` recovers a poisoned lock and logs it, so this is always `Ok`.
    let downloaded = CURRENT.read().map(|current| current.clone()).ok().flatten();
    downloaded.unwrap_or_else(bundled)
}

/// The rules in use: the newest that were downloaded, otherwise the ones built into Spark.
pub fn current() -> Arc<Rules> {
    in_use().rules.clone()
}

/// Loads the rules downloaded in an earlier run. `folder` is the filter-lists folder.
pub fn init(folder: &Path) {
    if FOLDER.set(folder.to_path_buf()).is_err() {
        crate::error_log::warn("Shield rules: the folder was set twice; the first one is kept");
        return;
    }
    let path = folder.join(SAVED);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    match verify(&text) {
        Ok(published) => {
            adopt(published, None);
        }
        Err(error) => warn("Shield rules: the saved rules were refused", &error),
    }
}

/// Makes `published` the rules in use when they are newer and understood, saving `text` when given.
/// Returns whether they were adopted.
fn adopt(published: Published, text: Option<&str>) -> bool {
    let current = in_use();
    if published.serial <= current.serial {
        if published.serial < current.serial {
            warn(
                "Shield rules: older rules than the ones in use were ignored",
                &format!("{} < {}", published.serial, current.serial),
            );
        }
        return false;
    }
    if !understood(&published.rules) {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "shield-rules",
            "Newer shield rules need a newer Spark; the current rules are kept",
            &published.rules.min_spark,
        );
        return false;
    }
    if let (Some(text), Some(folder)) = (text, FOLDER.get()) {
        if let Err(error) = save(folder, text) {
            warn("Shield rules: the newer rules could not be saved", &error);
        }
    }
    match CURRENT.write() {
        Ok(mut current) => {
            *current = Some(Arc::new(published));
            true
        }
        Err(error) => {
            warn(
                "Shield rules: the newer rules could not be put in use",
                &error.to_string(),
            );
            false
        }
    }
}

fn save(folder: &Path, text: &str) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let partial = folder.join("shield-rules.part");
    std::fs::write(&partial, text).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, folder.join(SAVED)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::signed::tests::{key, sign};

    fn rules() -> serde_json::Value {
        serde_json::json!({
            "min_spark": "0.1.0",
            "blocked_domains": ["ads.example"],
            "hide_selectors": [".ad"],
            "youtube": {
                "player_ad_keys": ["adSlots"], "hide_selectors": ["#ad"], "skip_selectors": ["button.skip"],
                "ad_player_classes": ["ad-showing"], "ad_markers": [".ad-badge"]
            }
        })
    }

    fn payload(rules: serde_json::Value) -> String {
        serde_json::json!({"schema": 1, "kind": "shield", "serial": 4, "published": "x", "rules": rules})
            .to_string()
    }

    #[test]
    fn accepts_signed_rules_that_pass_the_checks() {
        let (pair, public) = key();
        let published = verify_with(&sign(&pair, &payload(rules())), &[&public]).unwrap();
        assert_eq!(published.serial, 4);
        assert_eq!(published.rules.blocked_domains, ["ads.example"]);
        assert!(understood(&published.rules));
        let (_, other) = key();
        assert!(verify_with(&sign(&pair, &payload(rules())), &[&other]).is_err());
    }

    #[test]
    fn refuses_rules_that_could_do_more_than_hide_or_block() {
        let (pair, public) = key();
        let cases: [(&str, serde_json::Value); 9] = [
            ("/hide_selectors/0", ".ad{background:url(https://x)}".into()),
            ("/hide_selectors/0", ".ad /* rest".into()),
            ("/hide_selectors/0", "@import url(x)".into()),
            ("/hide_selectors/0", "a\\7b".into()),
            ("/blocked_domains/0", "com".into()),
            ("/blocked_domains/0", "Ads.example".into()),
            ("/youtube/player_ad_keys/0", "__proto__ x".into()),
            ("/youtube/ad_player_classes/0", "a b".into()),
            ("/min_spark", "soon".into()),
        ];
        for (path, value) in cases {
            let mut bad = rules();
            *bad.pointer_mut(path).unwrap() = value.clone();
            assert!(
                verify_with(&sign(&pair, &payload(bad)), &[&public]).is_err(),
                "{path} = {value}"
            );
        }
    }

    #[test]
    fn rules_for_a_newer_spark_are_not_understood() {
        let newer = Rules {
            min_spark: "999.0.0".into(),
            ..Rules::default()
        };
        assert!(!understood(&newer));
    }

    #[test]
    fn the_bundled_rules_are_signed_and_valid() {
        let published = verify(BUNDLED).expect("the bundled rules are signed by Spark's key");
        assert!(published.serial >= 1);
        assert!(!published.rules.blocked_domains.is_empty());
        assert!(!published.rules.youtube.player_ad_keys.is_empty());
        assert!(!published.rules.youtube.skip_selectors.is_empty());
        assert!(
            understood(&published.rules),
            "this Spark understands its own rules"
        );
    }
}
