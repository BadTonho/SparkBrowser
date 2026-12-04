//! How busy the whole computer is, for the new tab's "PC usage" widget: processor, memory, video card, disk and
//! network. This is not the browser's own use (that is `crate::resources`); it is what the system reports for
//! everything running.
//!
//! - **Windows:** Performance Data Helper counters (the ones Task Manager shows, added by their English names so
//!   they work on Windows in any language), `GlobalMemoryStatusEx`, `GetDiskFreeSpaceExW` and DXGI for the video
//!   card's name and memory size.
//! - **Linux:** `/proc` (`stat`, `meminfo`, `diskstats`, `net/dev`), `statvfs` and, for the video card, the AMD
//!   driver's files in `/sys` or `nvidia-smi`.
//!
//! The page asks every couple of seconds while it is visible. Two new tabs asking at once share one reading.
//! A part that cannot be read (often the video card) is left empty and logged once, never on every reading.
use crate::sync::Mutex;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

mod parse;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    pub fn read() -> Result<super::Usage, String> {
        Err("system_usage.unsupported".into())
    }
}

#[cfg(test)]
mod tests;

/// One reading. Rates are bytes per second; sizes are bytes.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Usage {
    pub cpu_percent: f64,
    pub memory_used: u64,
    pub memory_total: u64,
    pub gpu_percent: Option<f64>,
    pub gpu_memory_used: Option<u64>,
    pub gpu_memory_total: Option<u64>,
    pub gpu_name: Option<String>,
    pub disk_read_bps: u64,
    pub disk_write_bps: u64,
    pub disk_free: Option<u64>,
    pub disk_total: Option<u64>,
    pub net_down_bps: u64,
    pub net_up_bps: u64,
}

/// A reading younger than this is given again instead of reading the system once more.
const FRESH: Duration = Duration::from_millis(1000);

fn cache() -> &'static Mutex<Option<(Instant, Usage)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Usage)>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Reads the computer's usage now, or gives the reading taken less than a second ago.
pub fn read() -> Result<Usage, String> {
    // Held during the reading on purpose: a second tab waits for this one instead of reading the counters too,
    // which would also shorten the period the rates are measured over. Nothing here waits for the interface.
    let mut cached = crate::error_log::lock(cache());
    if let Some((at, usage)) = cached.as_ref() {
        if at.elapsed() < FRESH {
            return Ok(usage.clone());
        }
    }
    let usage = platform::read()?;
    *cached = Some((Instant::now(), usage.clone()));
    Ok(usage)
}

/// Logs a part that could not be read, once per part and reason, so a missing video card counter does not
/// fill the log every two seconds.
pub(crate) fn warn_once(part: &str, error: &str) {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let key = format!("{part}: {error}");
    if crate::error_log::lock(SEEN.get_or_init(Default::default)).insert(key.clone()) {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "system_usage",
            &format!("PC usage widget could not read {key}"),
            "",
        );
    }
}
