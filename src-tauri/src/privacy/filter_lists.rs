//! Network-rule snapshots and last-known-good updates. No browsing data is sent.
use crate::sync::RwLock;
#[cfg(target_os = "linux")]
use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
use adblock::{engine::Engine, request::Request};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::sync::Arc;
use std::{io::Write, path::PathBuf};

mod snapshots;
mod updates;
use snapshots::Snapshots;

const SOURCES: [&str; 3] = [
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
    "https://raw.githubusercontent.com/hoshsadiq/adblock-nocoin-list/master/nocoin.txt",
];

struct CachedStatus {
    stamp: Option<(u64, Option<std::time::SystemTime>)>,
    info: Vec<FilterListInfo>,
}

fn cache_stamp(path: &std::path::Path) -> Option<(u64, Option<std::time::SystemTime>)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

pub struct FilterLists {
    engine: RwLock<Engine>,
    /// Generic element-hiding selectors kept only for unit/timing tests; runtime uses on-demand
    /// `hidden_class_id_selectors` instead of injecting a ~1.2 MB global stylesheet per tab.
    #[cfg(test)]
    generic_hide: RwLock<Arc<super::cosmetic::GenericHide>>,
    /// Cached UI metadata keyed by cache file metadata so `status()` avoids re-reading ~3.6 MB JSON.
    status: RwLock<CachedStatus>,
    cache: PathBuf,
    /// Hex fingerprint of the active lists so Linux WebKit rules only recompile when lists change.
    #[cfg(target_os = "linux")]
    fingerprint: RwLock<String>,
    /// Called after an update replaces the engine.
    #[cfg(target_os = "linux")]
    on_update: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
}

const LIST_NAMES: [&str; 3] = ["EasyList", "EasyPrivacy", "NoCoin"];
const ENGINE_CACHE_MAGIC: &[u8; 8] = b"SPKENG01";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterListInfo {
    pub name: String,
    pub source: String,
    pub rule_count: usize,
    pub updated_at_ms: Option<u64>,
}

fn summarize_status(saved: &Snapshots) -> Vec<FilterListInfo> {
    saved
        .lists
        .iter()
        .enumerate()
        .map(|(idx, content)| {
            let rule_count = content
                .lines()
                .filter(|line| {
                    let trimmed = line.trim();
                    !trimmed.is_empty() && !trimmed.starts_with(['!', '['])
                })
                .count();
            FilterListInfo {
                name: LIST_NAMES[idx].to_string(),
                source: SOURCES[idx].to_string(),
                rule_count,
                updated_at_ms: saved.updated_at_ms(idx),
            }
        })
        .collect()
}

fn engine_cache_path(cache: &std::path::Path) -> PathBuf {
    cache.with_extension("engine.bin")
}

fn load_cached_engine(cache: &std::path::Path, fingerprint: &[u8; 32]) -> Option<Engine> {
    let bytes = std::fs::read(engine_cache_path(cache)).ok()?;
    let header_len = ENGINE_CACHE_MAGIC.len() + fingerprint.len();
    if bytes.len() <= header_len
        || &bytes[..ENGINE_CACHE_MAGIC.len()] != ENGINE_CACHE_MAGIC
        || &bytes[ENGINE_CACHE_MAGIC.len()..header_len] != fingerprint
    {
        return None;
    }
    let mut engine = Engine::default();
    engine.deserialize(&bytes[header_len..]).ok()?;
    Some(engine)
}

fn save_cached_engine(cache: &std::path::Path, fingerprint: &[u8; 32], engine: &Engine) {
    let Some(parent) = cache.parent() else {
        return;
    };
    if !parent.exists() {
        return;
    }
    let serialized = engine.serialize();
    let Ok(mut file) = tempfile::NamedTempFile::new_in(parent) else {
        return;
    };
    let write_res = file
        .write_all(ENGINE_CACHE_MAGIC)
        .and_then(|()| file.write_all(fingerprint))
        .and_then(|()| file.write_all(&serialized))
        .and_then(|()| file.flush());
    if write_res.is_ok() {
        crate::error_log::ignored(file.persist(engine_cache_path(cache)));
    }
}

#[cfg(target_os = "linux")]
fn hex_digest(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl FilterLists {
    pub fn status(&self) -> Vec<FilterListInfo> {
        let stamp = cache_stamp(&self.cache);
        if let Ok(cached) = self.status.read() {
            if cached.stamp == stamp {
                return cached.info.clone();
            }
        }
        let saved = Snapshots::load(&self.cache);
        let info = summarize_status(&saved);
        if let Ok(mut cached) = self.status.write() {
            cached.stamp = stamp;
            cached.info = info.clone();
        }
        info
    }

    pub fn new(cache: PathBuf) -> Self {
        let stamp = cache_stamp(&cache);
        let snapshots = Snapshots::load(&cache);
        let fingerprint = snapshots.fingerprint();
        let status = CachedStatus {
            stamp,
            info: summarize_status(&snapshots),
        };
        #[cfg(test)]
        let generic_hide = RwLock::new(Arc::new(super::cosmetic::GenericHide::new(
            super::cosmetic::generic_selectors(&snapshots.lists),
        )));
        let engine = match load_cached_engine(&cache, &fingerprint) {
            Some(cached) => cached,
            None => {
                let compiled = snapshots.compile();
                save_cached_engine(&cache, &fingerprint, &compiled);
                compiled
            }
        };
        Self {
            engine: RwLock::new(engine),
            #[cfg(test)]
            generic_hide,
            status: RwLock::new(status),
            cache,
            #[cfg(target_os = "linux")]
            fingerprint: RwLock::new(hex_digest(&fingerprint)),
            #[cfg(target_os = "linux")]
            on_update: std::sync::OnceLock::new(),
        }
    }
    /// Runs `hook` after every successful list update.
    #[cfg(target_os = "linux")]
    pub fn set_on_update(&self, hook: impl Fn() + Send + Sync + 'static) {
        let _ = self.on_update.set(Box::new(hook));
    }
    /// Fingerprint of the active filter lists, used to avoid recompiling unchanged WebKit rules.
    #[cfg(target_os = "linux")]
    pub fn fingerprint(&self) -> String {
        self.fingerprint
            .read()
            .map(|value| value.clone())
            .unwrap_or_default()
    }
    /// The current network rules in the JSON format of WebKit content rule lists.
    #[cfg(target_os = "linux")]
    pub fn content_blocking_json(&self) -> Option<String> {
        let snapshots = Snapshots::load(&self.cache);
        let mut set = FilterSet::new(true);
        for list in snapshots.lists {
            set.add_filter_list(
                list,
                ParseOptions {
                    rule_types: RuleTypes::NetworkOnly,
                    ..Default::default()
                },
            );
        }
        let (mut rules, _) = set.into_content_blocking().ok()?;
        // WebKit rejects lists above 150000 rules; exceptions stay, they must come last.
        const LIMIT: usize = 149_000;
        if rules.len() > LIMIT {
            use adblock::content_blocking::CbType;
            let (exceptions, mut others): (Vec<_>, Vec<_>) = rules
                .into_iter()
                .partition(|rule| rule.action.typ == CbType::IgnorePreviousRules);
            others.truncate(LIMIT.saturating_sub(exceptions.len()));
            others.extend(exceptions);
            rules = others;
        }
        serde_json::to_string(&rules).ok()
    }
    /// Site-specific hiding selectors for `url`, plus whether generic on-demand hiding is allowed.
    pub fn site_cosmetics(&self, url: &str) -> (Vec<String>, bool) {
        let Ok(engine) = self.engine.read() else {
            return (Vec::new(), false);
        };
        let resources = engine.url_cosmetic_resources(url);
        drop(engine);
        let mut site: Vec<String> = resources
            .hide_selectors
            .iter()
            .filter(|selector| super::cosmetic::is_plain_selector(selector))
            .cloned()
            .collect();
        site.sort();
        site.dedup();
        (site, !resources.generichide)
    }

    /// Generic hiding selectors that match the classes or IDs actually present in the page DOM.
    /// Respects `$generichide` and site-specific `#@#` exceptions without injecting ~1.2 MB of CSS.
    pub fn hidden_class_id_selectors(
        &self,
        url: &str,
        classes: &[String],
        ids: &[String],
    ) -> Vec<String> {
        if classes.is_empty() && ids.is_empty() {
            return Vec::new();
        }
        let Ok(engine) = self.engine.read() else {
            return Vec::new();
        };
        let resources = engine.url_cosmetic_resources(url);
        if resources.generichide {
            return Vec::new();
        }
        let mut matched: Vec<String> = engine
            .hidden_class_id_selectors(classes, ids, &resources.exceptions)
            .into_iter()
            .filter(|selector| super::cosmetic::is_plain_selector(selector))
            .collect();
        matched.sort();
        matched.dedup();
        matched
    }

    /// The rules that hide ads on the page at `url`: the ones written for its site plus the generic
    /// ones, unless the lists say not to use those there.
    #[cfg(test)]
    pub fn cosmetics(&self, url: &str) -> super::cosmetic::PageCosmetics {
        let Ok(engine) = self.engine.read() else {
            return super::cosmetic::PageCosmetics::new(&[], None, &Default::default());
        };
        let resources = engine.url_cosmetic_resources(url);
        drop(engine);
        let mut site: Vec<String> = resources
            .hide_selectors
            .iter()
            .filter(|selector| super::cosmetic::is_plain_selector(selector))
            .cloned()
            .collect();
        site.sort();
        let generic = if resources.generichide {
            None
        } else {
            self.generic_hide
                .read()
                .ok()
                .map(|generic| Arc::clone(&generic))
        };
        super::cosmetic::PageCosmetics::new(&site, generic, &resources.exceptions)
    }
    /// The whole style sheet for `url`.
    #[cfg(test)]
    pub fn cosmetic_css(&self, url: &str) -> String {
        self.cosmetics(url).css()
    }
    pub fn blocks(&self, url: &str, source: &str, kind: &str, method: &str) -> bool {
        let Ok(request) = Request::new(url, source, kind, method) else {
            return false;
        };
        self.engine
            .read()
            .is_ok_and(|engine| engine.check_network_request(&request).should_block())
    }
    fn install(&self, snapshots: Snapshots) -> Result<(), String> {
        snapshots.validate()?;
        let fingerprint = snapshots.fingerprint();
        let status = summarize_status(&snapshots);
        let parent = self.cache.parent().ok_or("Invalid cache path")?;
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, &snapshots).map_err(|e| e.to_string())?;
        #[cfg(test)]
        let generic = Arc::new(super::cosmetic::GenericHide::new(
            super::cosmetic::generic_selectors(&snapshots.lists),
        ));
        let engine = snapshots.compile();
        file.flush().map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(&self.cache).map_err(|e| e.to_string())?;
        save_cached_engine(&self.cache, &fingerprint, &engine);
        *self.engine.write().map_err(|e| e.to_string())? = engine;
        #[cfg(test)]
        {
            *self.generic_hide.write().map_err(|e| e.to_string())? = generic;
        }
        *self.status.write().map_err(|e| e.to_string())? = CachedStatus {
            stamp: cache_stamp(&self.cache),
            info: status,
        };
        #[cfg(target_os = "linux")]
        {
            if let Ok(mut current) = self.fingerprint.write() {
                *current = hex_digest(&fingerprint);
            }
            if let Some(hook) = self.on_update.get() {
                hook();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots_are_valid_and_invalid_update_keeps_engine_and_cache() {
        let directory = tempfile::tempdir().unwrap();
        let service = FilterLists::new(directory.path().join("lists.json"));
        assert!(Snapshots::bundled().validate().is_ok());
        let before = service.blocks(
            "https://coin-hive.com/lib/coinhive.min.js",
            "https://example.com/",
            "script",
            "GET",
        );
        assert!(before);
        let mut invalid = Snapshots::bundled();
        invalid.lists = [
            "[Adblock Plus 2.0]\n!empty".into(),
            String::new(),
            String::new(),
        ];
        assert!(service.install(invalid).is_err());
        assert_eq!(
            service.blocks(
                "https://coin-hive.com/lib/coinhive.min.js",
                "https://example.com/",
                "script",
                "GET"
            ),
            before
        );
        assert!(!service.cache.exists());
    }

    #[test]
    fn pages_get_their_own_hiding_rules_plus_the_generic_ones_unless_excepted() {
        let directory = tempfile::tempdir().unwrap();
        let service = FilterLists::new(directory.path().join("lists.json"));
        let mut candidate = Snapshots::bundled();
        candidate.lists[0].push_str(
            "\nshop.example##.only-on-shop\n##.everywhere-box\nquiet.example#@#.everywhere-box\n",
        );
        service.install(candidate).unwrap();
        let shop = service.cosmetic_css("https://shop.example/page");
        assert!(shop.contains(".only-on-shop") && shop.contains(".everywhere-box"));
        let other = service.cosmetic_css("https://other.example/");
        assert!(!other.contains(".only-on-shop") && other.contains(".everywhere-box"));
        assert!(!service
            .cosmetic_css("https://quiet.example/")
            .contains(".everywhere-box"));
        assert!(other.starts_with(":is(") && other.contains("display:none!important"));
        // On-demand generic query returns only selectors matching observed DOM classes/IDs and
        // honors site-level `#@#` exceptions.
        let matched = service.hidden_class_id_selectors(
            "https://other.example/",
            &["everywhere-box".into(), "unrelated".into()],
            &[],
        );
        assert!(matched.iter().any(|s| s == ".everywhere-box"));
        let excepted = service.hidden_class_id_selectors(
            "https://quiet.example/",
            &["everywhere-box".into()],
            &[],
        );
        assert!(excepted.is_empty());
    }

    #[test]
    fn successful_update_survives_restart_and_bad_candidate_does_not_replace_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("lists.json");
        let service = FilterLists::new(path.clone());
        let mut candidate = Snapshots::bundled();
        candidate.lists[0].push_str("\n||fixture-tracker.example^\n@@||fixture-tracker.example/allow.js$script,domain=example.com\n");
        service.install(candidate).unwrap();
        assert!(service.blocks(
            "https://fixture-tracker.example/block.js",
            "https://example.com/",
            "script",
            "GET"
        ));
        assert!(!service.blocks(
            "https://fixture-tracker.example/allow.js",
            "https://example.com/",
            "script",
            "GET"
        ));
        let cached = std::fs::read(&path).unwrap();
        let mut bad = Snapshots::bundled();
        bad.lists = ["bad".into(), "bad".into(), "bad".into()];
        assert!(service.install(bad).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), cached);
        let restored = FilterLists::new(path);
        assert!(restored.blocks(
            "https://fixture-tracker.example/block.js",
            "https://example.com/",
            "script",
            "GET"
        ));
        assert!(!restored.blocks(
            "https://fixture-tracker.example/allow.js",
            "https://example.com/",
            "script",
            "GET"
        ));
    }
}

/// Times what start-up does with the filter lists, and the cached alternative, so the cost can be
/// measured again: `cargo test --release --lib filter_startup_timing -- --ignored --nocapture`.
/// The figures of the last measurement are in `docs/en/contributing/performance.md`.
#[cfg(test)]
mod timing {
    #[test]
    #[ignore = "a measurement, run on demand in release mode"]
    fn filter_startup_timing() {
        use std::time::Instant;
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("last-valid.json");
        std::fs::write(
            &cache,
            serde_json::to_vec(&super::Snapshots::bundled()).unwrap(),
        )
        .unwrap();
        for round in 1..=3 {
            let start = Instant::now();
            let snapshots = super::Snapshots::load(&cache);
            let load = start.elapsed();
            let start = Instant::now();
            let _hide = super::super::cosmetic::GenericHide::new(
                super::super::cosmetic::generic_selectors(&snapshots.lists),
            );
            let hide = start.elapsed();
            let start = Instant::now();
            let engine = snapshots.compile();
            let compile = start.elapsed();
            let bytes = engine.serialize();
            let start = Instant::now();
            let mut cached = adblock::Engine::default();
            cached.deserialize(&bytes).unwrap();
            let reload = start.elapsed();
            let start = Instant::now();
            let _lists = super::FilterLists::new(cache.clone());
            let total = start.elapsed();
            eprintln!(
                "round {round}: read and check {load:?}, hiding selectors {hide:?}, compile {compile:?},                  reload a serialized engine ({} KB) {reload:?}, FilterLists::new {total:?}",
                bytes.len() / 1024
            );
        }
    }
}
