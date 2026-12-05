//! When the lists are downloaded again. Each one is refreshed on its own, so a source that fails
//! keeps its previous version without holding back the others, and is tried again soon.
use super::{
    snapshots::{Snapshots, MAX_SIZE},
    FilterLists, LIST_NAMES, SOURCES,
};
use std::{
    io::Read,
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const REFRESH_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Waits after consecutive attempts with a failure; the last one repeats until an attempt succeeds.
const RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(5 * 60),
    Duration::from_secs(15 * 60),
    Duration::from_secs(60 * 60),
    Duration::from_secs(4 * 60 * 60),
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

/// Time left before a list downloaded at `updated_at_ms` is due again. A list that was never
/// downloaded, or has a time in the future (the clock moved back), is due now.
fn time_left(updated_at_ms: Option<u64>, now_ms: u64) -> Duration {
    updated_at_ms
        .and_then(|updated| now_ms.checked_sub(updated))
        .map_or(Duration::ZERO, |age| {
            REFRESH_INTERVAL.saturating_sub(Duration::from_millis(age))
        })
}

/// Time left before the first list is due. A missing or unreadable cache means now.
fn refresh_delay(cache: &Path) -> Duration {
    let snapshots = Snapshots::load(cache);
    let now = now_ms();
    (0..SOURCES.len())
        .map(|index| time_left(snapshots.updated_at_ms(index), now))
        .min()
        .unwrap_or(Duration::ZERO)
}

/// How long to wait after an attempt. It is never zero, so a cache that cannot be read back does
/// not make the app download without pause.
fn next_delay(failed_in_a_row: usize, until_due: Duration) -> Duration {
    match failed_in_a_row.checked_sub(1) {
        None => until_due.max(RETRY_DELAYS[0]),
        Some(retry) => RETRY_DELAYS[retry.min(RETRY_DELAYS.len() - 1)],
    }
}

fn download(client: &reqwest::blocking::Client, source: &str) -> Result<String, String> {
    let response = client
        .get(source)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response
        .take(MAX_SIZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_SIZE {
        return Err("Filter list exceeds size limit".into());
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

impl FilterLists {
    /// Downloads the lists that are due with `fetch` and installs the ones that are valid.
    /// Returns what failed.
    pub(super) fn refresh_with(
        &self,
        now_ms: u64,
        mut fetch: impl FnMut(&str) -> Result<String, String>,
    ) -> Vec<String> {
        let mut snapshots = Snapshots::load(&self.cache);
        let mut failures = Vec::new();
        let mut changed = false;
        for (index, source) in SOURCES.into_iter().enumerate() {
            if !time_left(snapshots.updated_at_ms(index), now_ms).is_zero() {
                continue;
            }
            let candidate = fetch(source)
                .and_then(|list| Snapshots::validate_list(index, &list).map(|()| list));
            match candidate {
                Ok(list) => {
                    snapshots.replace(index, list, now_ms);
                    changed = true;
                }
                Err(error) => failures.push(format!(
                    "Filter-list refresh failed for {}: {error}",
                    LIST_NAMES[index]
                )),
            }
        }
        if changed {
            if let Err(error) = self.install(snapshots) {
                failures.push(format!(
                    "Could not install the updated filter lists: {error}"
                ));
            }
        }
        failures
    }

    fn refresh(&self) -> Vec<String> {
        let client = crate::network::http::blocking_client()
            .https_only(true)
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::none())
            .build();
        match client {
            Ok(client) => self.refresh_with(now_ms(), |source| download(&client, source)),
            Err(error) => vec![format!("Filter-list refresh could not start: {error}")],
        }
    }

    pub fn start_updates(self: &Arc<Self>) {
        let service = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(refresh_delay(&service.cache));
            let mut failed_in_a_row = 0usize;
            loop {
                let failures = service.refresh();
                for failure in &failures {
                    crate::error_log::warn(failure);
                }
                failed_in_a_row = if failures.is_empty() {
                    0
                } else {
                    failed_in_a_row.saturating_add(1)
                };
                std::thread::sleep(next_delay(failed_in_a_row, refresh_delay(&service.cache)));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 60 * 60 * 1000;

    /// A valid new version of the list served at `source`, marked by a rule of its own.
    fn newer(source: &str) -> String {
        let index = SOURCES.iter().position(|known| *known == source).unwrap();
        let mut list = Snapshots::bundled().lists[index].clone();
        list.push_str(&format!("\n||updated-{index}.example^\n"));
        list
    }

    fn blocks_updated(service: &FilterLists, index: usize) -> bool {
        service.blocks(
            &format!("https://updated-{index}.example/a.js"),
            "https://example.com/",
            "script",
            "GET",
        )
    }

    fn service() -> (tempfile::TempDir, FilterLists) {
        let directory = tempfile::tempdir().unwrap();
        let service = FilterLists::new(directory.path().join("lists.json"));
        (directory, service)
    }

    #[test]
    fn a_failing_source_does_not_hold_back_the_others() {
        let (_directory, service) = service();
        let failures = service.refresh_with(now_ms(), |source| {
            if source == SOURCES[1] {
                Err("offline".into())
            } else {
                Ok(newer(source))
            }
        });
        assert_eq!(
            failures,
            ["Filter-list refresh failed for EasyPrivacy: offline"]
        );
        assert!(blocks_updated(&service, 0) && blocks_updated(&service, 2));
        assert!(!blocks_updated(&service, 1));
        let saved = Snapshots::load(&service.cache);
        assert!(saved.updated_at_ms(0).is_some() && saved.updated_at_ms(2).is_some());
        assert_eq!(saved.updated_at_ms(1), None);
        assert_eq!(saved.lists[1], Snapshots::bundled().lists[1]);
        assert_eq!(refresh_delay(&service.cache), Duration::ZERO);
    }

    #[test]
    fn a_retry_downloads_only_what_is_still_due() {
        let (_directory, service) = service();
        let start = now_ms();
        service.refresh_with(start, |source| {
            if source == SOURCES[1] {
                Err("offline".into())
            } else {
                Ok(newer(source))
            }
        });
        let mut asked = Vec::new();
        let failures = service.refresh_with(start + HOUR, |source| {
            asked.push(source.to_owned());
            Ok(newer(source))
        });
        assert!(failures.is_empty());
        assert_eq!(asked, [SOURCES[1]]);
        assert!((0..3).all(|index| blocks_updated(&service, index)));
        let saved = Snapshots::load(&service.cache);
        assert_eq!(saved.updated_at_ms(0), Some(start));
        assert_eq!(saved.updated_at_ms(1), Some(start + HOUR));
    }

    #[test]
    fn an_invalid_download_keeps_the_good_list_and_its_time() {
        let (_directory, service) = service();
        let start = now_ms();
        assert!(service
            .refresh_with(start, |source| Ok(newer(source)))
            .is_empty());
        let failures = service.refresh_with(start + 25 * HOUR, |source| {
            if source == SOURCES[0] {
                Ok("<html>blocked</html>".into())
            } else {
                Ok(newer(source))
            }
        });
        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("EasyList: Invalid filter list header or size"));
        assert!(blocks_updated(&service, 0));
        let saved = Snapshots::load(&service.cache);
        assert_eq!(saved.updated_at_ms(0), Some(start));
        assert_eq!(saved.updated_at_ms(1), Some(start + 25 * HOUR));
    }

    #[test]
    fn nothing_is_written_when_every_source_fails() {
        let (_directory, service) = service();
        let failures = service.refresh_with(now_ms(), |_| Err("offline".into()));
        assert_eq!(failures.len(), 3);
        assert!(!service.cache.exists());
    }

    #[test]
    fn a_cache_from_an_earlier_version_uses_the_time_of_the_file() {
        let (_directory, service) = service();
        let legacy = serde_json::json!({ "lists": Snapshots::bundled().lists });
        std::fs::write(&service.cache, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let saved = Snapshots::load(&service.cache);
        assert!((0..3).all(|index| saved.updated_at_ms(index).is_some()));
        assert!(refresh_delay(&service.cache) > Duration::from_secs(23 * 60 * 60));
        assert!(service
            .status()
            .iter()
            .all(|list| list.updated_at_ms.is_some()));
    }

    #[test]
    fn refresh_waits_for_fresh_lists_and_runs_immediately_without_them() {
        let (_directory, service) = service();
        assert_eq!(refresh_delay(&service.cache), Duration::ZERO);
        std::fs::write(&service.cache, b"{}").unwrap();
        assert_eq!(refresh_delay(&service.cache), Duration::ZERO);
        service.refresh_with(now_ms(), |source| Ok(newer(source)));
        assert!(refresh_delay(&service.cache) > Duration::from_secs(23 * 60 * 60));
        let now = now_ms();
        assert_eq!(time_left(Some(now - 24 * HOUR), now), Duration::ZERO);
        assert_eq!(time_left(Some(now + HOUR), now), Duration::ZERO);
    }

    #[test]
    fn failures_are_retried_with_growing_waits_until_one_attempt_succeeds() {
        let minutes = |count: u64| Duration::from_secs(count * 60);
        let waits: Vec<_> = (1..=6)
            .map(|failed| next_delay(failed, REFRESH_INTERVAL))
            .collect();
        assert_eq!(waits, [5, 15, 60, 240, 240, 240].map(minutes).to_vec());
        assert_eq!(next_delay(0, REFRESH_INTERVAL), REFRESH_INTERVAL);
        assert_eq!(next_delay(0, Duration::ZERO), minutes(5));
    }
}
