//! Posters that could not be read, remembered for a while. Every search of a page asks for its
//! posters again, so without this a broken poster is downloaded, fails and is logged each time the
//! panel opens. Only the addresses are kept, in memory.
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

/// A poster that failed is not asked for again sooner than this.
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);
/// Addresses remembered at most; the oldest failure is forgotten first.
const MAX_REMEMBERED: usize = 64;

#[derive(Default)]
struct RecentFailures {
    failed: HashMap<String, Instant>,
}

impl RecentFailures {
    fn recently_failed(&mut self, url: &str, now: Instant) -> bool {
        self.failed
            .retain(|_, at| now.duration_since(*at) < RETRY_AFTER);
        self.failed.contains_key(url)
    }

    fn record(&mut self, url: &str, now: Instant) {
        if self.failed.len() >= MAX_REMEMBERED && !self.failed.contains_key(url) {
            let oldest = self
                .failed
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(url, _)| url.clone());
            if let Some(oldest) = oldest {
                self.failed.remove(&oldest);
            }
        }
        self.failed.insert(url.to_owned(), now);
    }
}

static RECENT: LazyLock<crate::sync::Mutex<RecentFailures>> = LazyLock::new(Default::default);

/// Whether the poster at `url` failed within the last few minutes.
pub fn recently_failed(url: &str) -> bool {
    crate::error_log::lock(&RECENT).recently_failed(url, Instant::now())
}

/// The poster at `url` could not be read.
pub fn record(url: &str) {
    crate::error_log::lock(&RECENT).record(url, Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_poster_is_skipped_until_the_wait_ends() {
        let start = Instant::now();
        let mut recent = RecentFailures::default();
        recent.record("https://a.test/poster.jpg", start);
        assert!(recent.recently_failed("https://a.test/poster.jpg", start + RETRY_AFTER / 2));
        assert!(!recent.recently_failed("https://b.test/poster.jpg", start));
        assert!(!recent.recently_failed("https://a.test/poster.jpg", start + RETRY_AFTER));
        assert!(recent.failed.is_empty());
    }

    #[test]
    fn the_oldest_failure_is_forgotten_past_the_limit() {
        let start = Instant::now();
        let mut recent = RecentFailures::default();
        for n in 0..=MAX_REMEMBERED {
            recent.record(
                &format!("https://a.test/{n}.jpg"),
                start + Duration::from_millis(n as u64),
            );
        }
        assert_eq!(recent.failed.len(), MAX_REMEMBERED);
        assert!(!recent.recently_failed("https://a.test/0.jpg", start));
        assert!(recent.recently_failed(&format!("https://a.test/{MAX_REMEMBERED}.jpg"), start));
    }
}
