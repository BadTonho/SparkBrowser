//! The text of the three lists as kept on disk, with when each one was last downloaded.
use adblock::{
    engine::Engine,
    lists::{FilterSet, ParseOptions, RuleTypes},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) const MAX_SIZE: u64 = 5 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(super) struct Snapshots {
    pub(super) lists: [String; 3],
    /// When each list was downloaded, in milliseconds since the Unix epoch; a list without a time
    /// is the bundled one. The whole field is missing in caches written by earlier versions.
    #[serde(default)]
    updated_at_ms: Option<[Option<u64>; 3]>,
}

impl Snapshots {
    pub(super) fn bundled() -> Self {
        Self {
            lists: [
                include_str!("../../../resources/filterlists/easylist.txt").into(),
                include_str!("../../../resources/filterlists/easyprivacy.txt").into(),
                include_str!("../../../resources/filterlists/nocoin.txt").into(),
            ],
            updated_at_ms: Some([None; 3]),
        }
    }

    /// The cached lists, or the bundled ones when the cache is missing or not usable.
    pub(super) fn load(cache: &Path) -> Self {
        Self::read(cache).unwrap_or_else(Self::bundled)
    }

    fn read(cache: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(cache).ok()?;
        if metadata.len() > MAX_SIZE * 3 + 4096 {
            return None;
        }
        let data = std::fs::read(cache).ok()?;
        let mut saved: Self = serde_json::from_slice(&data).ok()?;
        saved.validate().ok()?;
        if saved.updated_at_ms.is_none() {
            // Earlier versions only wrote the cache after all three downloads had succeeded, so
            // the time of the file is the time of each list.
            let written = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|age| age.as_millis() as u64);
            saved.updated_at_ms = Some([written; 3]);
        }
        Some(saved)
    }

    pub(super) fn updated_at_ms(&self, index: usize) -> Option<u64> {
        self.updated_at_ms.and_then(|times| times[index])
    }

    /// Deterministic SHA-256 digest of the three filter lists, used to validate the
    /// serialized `adblock::Engine` cache and Linux WebKit content-rule store.
    pub(super) fn fingerprint(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        for list in &self.lists {
            hasher.update((list.len() as u64).to_le_bytes());
            hasher.update(list.as_bytes());
        }
        hasher.finalize().into()
    }

    /// Puts a newly downloaded list in place of the one at `index`.
    pub(super) fn replace(&mut self, index: usize, list: String, now_ms: u64) {
        self.lists[index] = list;
        self.updated_at_ms.get_or_insert([None; 3])[index] = Some(now_ms);
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        for (index, list) in self.lists.iter().enumerate() {
            Self::validate_list(index, list)?;
        }
        Ok(())
    }

    /// A list needs the expected header, a bounded size and enough network rules to be complete.
    pub(super) fn validate_list(index: usize, list: &str) -> Result<(), String> {
        if list.len() as u64 > MAX_SIZE
            || !list.trim_start_matches('\u{feff}').starts_with("[Adblock")
        {
            return Err("Invalid filter list header or size".into());
        }
        let minimum = if index == 2 { 20 } else { 1000 };
        let count = list
            .lines()
            .filter(|line| {
                !line.is_empty()
                    && !line.starts_with(['!', '['])
                    && adblock::filters::network::NetworkFilter::parse(
                        line,
                        false,
                        ParseOptions::default(),
                    )
                    .is_ok()
            })
            .take(minimum)
            .count();
        if count < minimum {
            return Err("Filter list is incomplete or contains no usable rules".into());
        }
        Ok(())
    }

    /// Network rules and element-hiding rules go to the engine; scriptlets are only used once their
    /// code is supplied (see the shield documentation).
    pub(super) fn compile(self) -> Engine {
        let mut set = FilterSet::new(false);
        for list in self.lists {
            set.add_filter_list(
                list,
                ParseOptions {
                    rule_types: RuleTypes::All,
                    ..Default::default()
                },
            );
        }
        Engine::new_with_filter_set(set)
    }
}
