//! The parts of the readings that only turn text or numbers into numbers, so they can be tested on any system.
// The `/proc` parsers are only used on Linux; Windows only uses the video card one. All are tested everywhere.
#![cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
use std::collections::HashMap;

/// `(idle, total)` processor ticks from the first line of `/proc/stat`.
pub(crate) fn cpu_ticks(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find(|line| line.starts_with("cpu "))?;
    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|value| value.parse().ok())
        .collect();
    if values.len() < 4 {
        return None;
    }
    // idle + iowait count as idle; guest time is already inside user time.
    let idle = values[3] + values.get(4).copied().unwrap_or(0);
    let total = values.iter().take(8).sum();
    Some((idle, total))
}

/// The share of the processor used between two `(idle, total)` readings, 0 to 100.
pub(crate) fn cpu_percent(before: (u64, u64), now: (u64, u64)) -> f64 {
    let total = now.1.saturating_sub(before.1);
    if total == 0 {
        return 0.0;
    }
    let idle = now.0.saturating_sub(before.0).min(total);
    ((total - idle) as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
}

/// `(used, total)` memory in bytes from `/proc/meminfo`: what is not available counts as used.
pub(crate) fn memory(meminfo: &str) -> Option<(u64, u64)> {
    let field = |name: &str| {
        meminfo
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            .map(|kib| kib * 1024)
    };
    let total = field("MemTotal")?;
    let available = field("MemAvailable").or_else(|| field("MemFree"))?;
    Some((total.saturating_sub(available), total))
}

/// Whether a block device of `/sys/block` is a disk whose activity counts (not a loop, RAM or swap device).
pub(crate) fn counted_disk(name: &str) -> bool {
    !["loop", "ram", "zram", "sr", "fd", "dm-", "md"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// `(read, written)` bytes since boot of the given disks, from `/proc/diskstats` (sectors are 512 bytes there).
pub(crate) fn disk_bytes(diskstats: &str, disks: &[String]) -> (u64, u64) {
    let mut read = 0u64;
    let mut written = 0u64;
    for line in diskstats.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 || !disks.iter().any(|disk| disk == fields[2]) {
            continue;
        }
        read += fields[5].parse::<u64>().unwrap_or(0) * 512;
        written += fields[9].parse::<u64>().unwrap_or(0) * 512;
    }
    (read, written)
}

/// `(received, sent)` bytes since boot of every interface but the loopback, from `/proc/net/dev`.
pub(crate) fn network_bytes(net_dev: &str) -> (u64, u64) {
    let mut received = 0u64;
    let mut sent = 0u64;
    for line in net_dev.lines().skip(2) {
        let Some((name, counters)) = line.split_once(':') else {
            continue;
        };
        if name.trim() == "lo" {
            continue;
        }
        let fields: Vec<u64> = counters
            .split_whitespace()
            .map(|value| value.parse().unwrap_or(0))
            .collect();
        if fields.len() >= 9 {
            received += fields[0];
            sent += fields[8];
        }
    }
    (received, sent)
}

/// A rate in bytes per second between two counters read `seconds` apart; a counter that went back is zero.
pub(crate) fn rate(before: u64, now: u64, seconds: f64) -> u64 {
    if seconds <= 0.0 {
        return 0;
    }
    (now.saturating_sub(before) as f64 / seconds) as u64
}

/// What `nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits`
/// prints for the first card: its name, use in percent, and memory used and total in bytes.
pub(crate) fn nvidia_line(output: &str) -> Option<(String, f64, u64, u64)> {
    let line = output.lines().next()?;
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() != 4 {
        return None;
    }
    let mib = |text: &str| text.parse::<u64>().ok().map(|value| value * 1024 * 1024);
    Some((
        parts[0].to_owned(),
        parts[1].parse::<f64>().ok()?.clamp(0.0, 100.0),
        mib(parts[2])?,
        mib(parts[3])?,
    ))
}

/// How busy the video card is from the `GPU Engine` counter instances (one per process and engine, named like
/// `pid_1234_luid_0x0_0xC2A8_phys_0_eng_0_engtype_3D`). Processes are added up per engine and the busiest engine
/// is the card's use, which is how Task Manager shows it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_engines_percent<'a>(instances: impl IntoIterator<Item = (&'a str, f64)>) -> f64 {
    let mut engines: HashMap<&str, f64> = HashMap::new();
    for (name, value) in instances {
        let Some(start) = name.find("luid_") else {
            continue;
        };
        let end = name.find("_engtype").unwrap_or(name.len());
        if end <= start || !value.is_finite() || value < 0.0 {
            continue;
        }
        *engines.entry(&name[start..end]).or_default() += value;
    }
    engines.into_values().fold(0.0, f64::max).clamp(0.0, 100.0)
}
