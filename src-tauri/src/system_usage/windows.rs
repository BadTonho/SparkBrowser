//! Windows: the Performance Data Helper counters Task Manager uses, plus memory, disk space and the video card.
//!
//! The counters are added by their English names (`PdhAddEnglishCounterW`), so they work on Windows in any
//! language. Rates (bytes per second, processor use) are computed by PDH between two collections, so the first
//! reading after the query opens has none and shows zero.
use super::parse::gpu_engines_percent;
use super::{warn_once, Usage};
use crate::sync::Mutex;
use std::sync::OnceLock;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA,
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// The open query and its counters. A counter that could not be added stays `None` and its part is left empty.
struct Counters {
    query: PDH_HQUERY,
    cpu: Option<PDH_HCOUNTER>,
    gpu: Option<PDH_HCOUNTER>,
    gpu_memory: Option<PDH_HCOUNTER>,
    disk_read: Option<PDH_HCOUNTER>,
    disk_write: Option<PDH_HCOUNTER>,
    net_down: Option<PDH_HCOUNTER>,
    net_up: Option<PDH_HCOUNTER>,
}

// SAFETY: PDH handles may be used from any thread; every use goes through the mutex below, one at a time.
unsafe impl Send for Counters {}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: each successful open owns its query and the associated counters.
        let status = unsafe { PdhCloseQuery(self.query) };
        if status != 0 {
            warn_once("closing counters", &format!("PDH status 0x{status:08X}"));
        }
    }
}

fn fallback_cpu() -> f64 {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    static PREVIOUS: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: each output points at its own initialized FILETIME.
    if let Err(error) =
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
    {
        warn_once("GetSystemTimes", &error.to_string());
        return 0.0;
    }
    let total = ticks(kernel) + ticks(user);
    let idle = ticks(idle);
    let Some((last, last_idle)) = PREVIOUS.guard().replace((total, idle)) else {
        return 0.0;
    };
    let elapsed = total.saturating_sub(last);
    100.0 * elapsed.saturating_sub(idle.saturating_sub(last_idle)) as f64 / elapsed.max(1) as f64
}

fn add(query: PDH_HQUERY, paths: &[&str]) -> Option<PDH_HCOUNTER> {
    let mut last = 0;
    for path in paths {
        let mut counter = PDH_HCOUNTER::default();
        let status =
            unsafe { PdhAddEnglishCounterW(query, &HSTRING::from(*path), 0, &mut counter) };
        if status == 0 {
            return Some(counter);
        }
        last = status;
    }
    warn_once(
        &format!("the counter {}", paths.join(" or ")),
        &format!("PDH status 0x{last:08X}"),
    );
    None
}

fn open() -> Result<Counters, String> {
    let mut query = PDH_HQUERY::default();
    let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
    if status != 0 {
        return Err(format!(
            "could not open the performance counters (PDH status 0x{status:08X})"
        ));
    }
    Ok(Counters {
        query,
        // Utility is what Task Manager shows (it follows the processor's real speed); older systems only have Time.
        cpu: add(
            query,
            &[
                r"\Processor Information(_Total)\% Processor Utility",
                r"\Processor(_Total)\% Processor Time",
            ],
        ),
        gpu: add(query, &[r"\GPU Engine(*)\Utilization Percentage"]),
        gpu_memory: add(query, &[r"\GPU Adapter Memory(*)\Dedicated Usage"]),
        disk_read: add(query, &[r"\PhysicalDisk(_Total)\Disk Read Bytes/sec"]),
        disk_write: add(query, &[r"\PhysicalDisk(_Total)\Disk Write Bytes/sec"]),
        net_down: add(query, &[r"\Network Interface(*)\Bytes Received/sec"]),
        net_up: add(query, &[r"\Network Interface(*)\Bytes Sent/sec"]),
    })
}

fn valid(value: &PDH_FMT_COUNTERVALUE) -> bool {
    value.CStatus == PDH_CSTATUS_VALID_DATA || value.CStatus == PDH_CSTATUS_NEW_DATA
}

fn single(counter: Option<PDH_HCOUNTER>) -> Option<f64> {
    let mut value = PDH_FMT_COUNTERVALUE::default();
    let status = unsafe { PdhGetFormattedCounterValue(counter?, PDH_FMT_DOUBLE, None, &mut value) };
    (status == 0 && valid(&value)).then_some(unsafe { value.Anonymous.doubleValue })
}

/// Every instance of a counter with a `*` in its name, as `(instance, value)`.
fn instances(counter: Option<PDH_HCOUNTER>) -> Option<Vec<(String, f64)>> {
    let counter = counter?;
    let mut size = 0u32;
    let mut count = 0u32;
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
    };
    if status != PDH_MORE_DATA || size == 0 {
        // No instance (no video card counters yet, for one) is not a failure: there is nothing to add up.
        return (status == 0).then(Vec::new);
    }
    // The buffer holds the items followed by their names, so it is allocated by bytes, aligned for the items.
    let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item)];
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            Some(buffer.as_mut_ptr()),
        )
    };
    if status != 0 {
        return None;
    }
    Some(
        buffer
            .iter()
            .take(count as usize)
            .filter(|entry| valid(&entry.FmtValue))
            .map(|entry| {
                let name = unsafe { entry.szName.to_string() }.unwrap_or_default();
                (name, unsafe { entry.FmtValue.Anonymous.doubleValue })
            })
            .collect(),
    )
}

fn sum(counter: Option<PDH_HCOUNTER>) -> u64 {
    instances(counter).map_or(0, |values| {
        values.iter().map(|(_, value)| value.max(0.0)).sum::<f64>() as u64
    })
}

/// The video card with the most memory of its own (not a software one): its name and memory size, read once.
fn video_card() -> Option<&'static (String, u64)> {
    static CARD: OnceLock<Option<(String, u64)>> = OnceLock::new();
    CARD.get_or_init(|| {
        let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
            Ok(factory) => factory,
            Err(error) => {
                warn_once("the video card", &error.to_string());
                return None;
            }
        };
        let mut best: Option<(String, u64)> = None;
        for index in 0.. {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
                break;
            };
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let memory = desc.DedicatedVideoMemory as u64;
            if best.as_ref().is_none_or(|(_, size)| memory > *size) {
                let end = desc
                    .Description
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(desc.Description.len());
                best = Some((String::from_utf16_lossy(&desc.Description[..end]), memory));
            }
        }
        best
    })
    .as_ref()
}

fn memory() -> Result<(u64, u64), String> {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }.map_err(|error| error.to_string())?;
    Ok((
        status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
        status.ullTotalPhys,
    ))
}

/// Free and total space of the drive Windows is on.
fn disk_space() -> Option<(u64, u64)> {
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let (mut total, mut free) = (0u64, 0u64);
    match unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(format!("{drive}\\")),
            None,
            Some(&mut total),
            Some(&mut free),
        )
    } {
        Ok(()) => Some((free, total)),
        Err(error) => {
            warn_once("the disk space", &error.to_string());
            None
        }
    }
}

fn counters() -> &'static Mutex<Option<Counters>> {
    static COUNTERS: OnceLock<Mutex<Option<Counters>>> = OnceLock::new();
    COUNTERS.get_or_init(Default::default)
}

pub fn read() -> Result<Usage, String> {
    let (memory_used, memory_total) = memory()?;
    let mut usage = Usage {
        memory_used,
        memory_total,
        ..Usage::default()
    };
    if let Some((free, total)) = disk_space() {
        usage.disk_free = Some(free);
        usage.disk_total = Some(total);
    }
    if let Some((name, size)) = video_card() {
        usage.gpu_name = Some(name.clone());
        usage.gpu_memory_total = (*size > 0).then_some(*size);
    }

    let mut slot = crate::error_log::lock(counters());
    if slot.is_none() {
        match open() {
            Ok(query) => *slot = Some(query),
            Err(error) => {
                warn_once("opening counters", &error);
                usage.cpu_percent = fallback_cpu();
                return Ok(usage);
            }
        }
    }
    let counters = slot.as_ref().expect("opened above");
    let status = unsafe { PdhCollectQueryData(counters.query) };
    if status != 0 {
        // Counters can go stale (a video card driver restarting, for one): they are opened again next time.
        *slot = None;
        warn_once("collecting counters", &format!("PDH status 0x{status:08X}"));
        usage.cpu_percent = fallback_cpu();
        return Ok(usage);
    }
    usage.cpu_percent = single(counters.cpu)
        .unwrap_or_else(fallback_cpu)
        .clamp(0.0, 100.0);
    if counters.gpu.is_some() {
        usage.gpu_percent = instances(counters.gpu).map(|values| {
            gpu_engines_percent(values.iter().map(|(name, value)| (name.as_str(), *value)))
        });
    }
    if counters.gpu_memory.is_some() {
        // With two video cards, the one using the most memory is the one shown.
        usage.gpu_memory_used = instances(counters.gpu_memory)
            .and_then(|values| values.iter().map(|(_, value)| *value as u64).max());
    }
    usage.disk_read_bps = single(counters.disk_read).unwrap_or(0.0).max(0.0) as u64;
    usage.disk_write_bps = single(counters.disk_write).unwrap_or(0.0).max(0.0) as u64;
    usage.net_down_bps = sum(counters.net_down);
    usage.net_up_bps = sum(counters.net_up);
    Ok(usage)
}
