//! Linux: `/proc` for the processor, memory, disk activity and network, `statvfs` for the disk space, and the
//! video card from the AMD driver's files in `/sys` or from `nvidia-smi`. Rates come from the change since the
//! previous reading, so the first reading shows none.
use super::parse::{
    counted_disk, cpu_percent, cpu_ticks, disk_bytes, memory, network_bytes, nvidia_line, rate,
};
use super::{warn_once, Usage};
use crate::sync::Mutex;
use std::ffi::CString;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

struct Previous {
    at: Instant,
    cpu: (u64, u64),
    disk: (u64, u64),
    network: (u64, u64),
}

fn previous() -> &'static Mutex<Option<Previous>> {
    static PREVIOUS: OnceLock<Mutex<Option<Previous>>> = OnceLock::new();
    PREVIOUS.get_or_init(Default::default)
}

fn read_text(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

fn disks() -> Vec<String> {
    std::fs::read_dir("/sys/block")
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| counted_disk(name))
                .collect()
        })
        .unwrap_or_default()
}

fn disk_space() -> Option<(u64, u64)> {
    let root = CString::new("/").ok()?;
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(root.as_ptr(), &mut stats) } != 0 {
        warn_once(
            "the disk space",
            &std::io::Error::last_os_error().to_string(),
        );
        return None;
    }
    let block = stats.f_frsize as u64;
    Some((stats.f_bavail as u64 * block, stats.f_blocks as u64 * block))
}

/// An AMD card: its use and memory from the driver's files.
fn amd() -> Option<(f64, u64, u64)> {
    for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let device = entry.path().join("device");
        let number = |name: &str| -> Option<u64> {
            std::fs::read_to_string(device.join(name))
                .ok()?
                .trim()
                .parse()
                .ok()
        };
        if let (Some(busy), Some(used), Some(total)) = (
            number("gpu_busy_percent"),
            number("mem_info_vram_used"),
            number("mem_info_vram_total"),
        ) {
            return Some((busy.min(100) as f64, used, total));
        }
    }
    None
}

/// Runs a program and gives what it printed, or an error when it fails or takes longer than `limit`.
fn run_limited(program: &str, args: &[&str], limit: Duration) -> Result<String, String> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{program}: {error}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|error| format!("{program}: {error}"))?;
                if !output.status.success() {
                    return Err(format!("{program}: {}", output.status));
                }
                return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
            }
            Ok(None) if started.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
            result => {
                crate::error_log::ignored(child.kill());
                crate::error_log::ignored(child.wait());
                return Err(match result {
                    Err(error) => format!("{program}: {error}"),
                    _ => format!("{program} took longer than {} ms", limit.as_millis()),
                });
            }
        }
    }
}

/// An NVIDIA card through `nvidia-smi`, with a time limit. When it is missing it is not tried again for a minute.
fn nvidia() -> Option<(String, f64, u64, u64)> {
    static MISSING_UNTIL: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    let missing = MISSING_UNTIL.get_or_init(Default::default);
    if crate::error_log::lock(missing).is_some_and(|until| Instant::now() < until) {
        return None;
    }
    let output = run_limited(
        "nvidia-smi",
        &[
            "--query-gpu=name,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ],
        Duration::from_secs(1),
    );
    match output {
        Ok(text) => nvidia_line(&text),
        Err(error) => {
            // A computer without an NVIDIA card has no nvidia-smi: written once, and the video card stays empty.
            warn_once(
                "the video card (no AMD driver files, and nvidia-smi failed)",
                &error,
            );
            *crate::error_log::lock(missing) = Some(Instant::now() + Duration::from_secs(60));
            None
        }
    }
}

pub fn read() -> Result<Usage, String> {
    let now = Instant::now();
    let cpu = cpu_ticks(&read_text("/proc/stat")?).ok_or("/proc/stat has no processor line")?;
    let (memory_used, memory_total) =
        memory(&read_text("/proc/meminfo")?).ok_or("/proc/meminfo has no memory total")?;
    let disk = read_text("/proc/diskstats")
        .map(|text| disk_bytes(&text, &disks()))
        .unwrap_or_else(|error| {
            warn_once("the disk activity", &error);
            (0, 0)
        });
    let network = read_text("/proc/net/dev")
        .map(|text| network_bytes(&text))
        .unwrap_or_else(|error| {
            warn_once("the network activity", &error);
            (0, 0)
        });
    let mut usage = Usage {
        memory_used,
        memory_total,
        ..Usage::default()
    };
    {
        let mut last = crate::error_log::lock(previous());
        if let Some(before) = last.as_ref() {
            let seconds = now.duration_since(before.at).as_secs_f64();
            usage.cpu_percent = cpu_percent(before.cpu, cpu);
            usage.disk_read_bps = rate(before.disk.0, disk.0, seconds);
            usage.disk_write_bps = rate(before.disk.1, disk.1, seconds);
            usage.net_down_bps = rate(before.network.0, network.0, seconds);
            usage.net_up_bps = rate(before.network.1, network.1, seconds);
        }
        *last = Some(Previous {
            at: now,
            cpu,
            disk,
            network,
        });
    }
    if let Some((free, total)) = disk_space() {
        usage.disk_free = Some(free);
        usage.disk_total = Some(total);
    }
    if let Some((busy, used, total)) = amd() {
        usage.gpu_percent = Some(busy);
        usage.gpu_memory_used = Some(used);
        usage.gpu_memory_total = Some(total);
    } else if let Some((name, busy, used, total)) = nvidia() {
        usage.gpu_name = Some(name);
        usage.gpu_percent = Some(busy);
        usage.gpu_memory_used = Some(used);
        usage.gpu_memory_total = Some(total);
    }
    Ok(usage)
}
