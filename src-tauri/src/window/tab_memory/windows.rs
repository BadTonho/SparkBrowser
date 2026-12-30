use crate::isolate::PlatformAccess as _;
use webview2_com::{
    CoTaskMemPWSTR, GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows_core::Interface;

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    fn K32GetProcessMemoryInfo(
        process: *mut std::ffi::c_void,
        counters: *mut ProcessMemoryCounters,
        cb: u32,
    ) -> i32;
}

pub fn get_process_working_set_bytes(pid: u32) -> Option<u64> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(0x0400 | 0x0010, 0, pid);
        if handle.is_null() {
            let handle_lim = OpenProcess(0x1000, 0, pid);
            if handle_lim.is_null() {
                return None;
            }
            let mut counters: ProcessMemoryCounters = std::mem::zeroed();
            counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
            let success = K32GetProcessMemoryInfo(handle_lim, &mut counters, counters.cb);
            CloseHandle(handle_lim);
            return if success != 0 {
                Some(counters.working_set_size as u64)
            } else {
                None
            };
        }
        let mut counters: ProcessMemoryCounters = std::mem::zeroed();
        counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
        let success = K32GetProcessMemoryInfo(handle, &mut counters, counters.cb);
        CloseHandle(handle);
        if success != 0 {
            Some(counters.working_set_size as u64)
        } else {
            None
        }
    }
}

use super::Readings;
use std::collections::HashMap;
use tauri::Manager;
type Processes = Vec<(Vec<String>, u64)>;
type Reply =
    std::sync::Arc<crate::sync::Mutex<Option<tokio::sync::oneshot::Sender<Option<Processes>>>>>;
fn complete_once(completion: &Reply, value: Option<Processes>) {
    if let Some(sender) = completion.guard().take() {
        if sender.send(value).is_err() {
            crate::error_log::warn("Tab memory: late WebView2 process measurement");
        }
    }
}

async fn current_webview_source(view: &tauri::Webview) -> Option<(u32, String)> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let result = view.with_webview_isolated(move |platform| {
        let source = unsafe {
            platform.controller().CoreWebView2().and_then(|core| {
                let mut raw = Default::default();
                core.Source(&mut raw)?;
                let source = CoTaskMemPWSTR::from(raw).to_string();
                let mut pid = 0;
                core.BrowserProcessId(&mut pid)?;
                Ok((pid, source))
            })
        };
        match source {
            Ok(pair) => {
                if tx.send(pair).is_err() {
                    crate::error_log::warn("Tab memory: late WebView2 address lookup");
                }
            }
            Err(e) => crate::error_log::warn(&format!("Tab memory: read WebView2 source: {e}")),
        }
    });
    crate::error_log::ignored(result);
    rx.await
        .ok()
        .filter(|(pid, url)| *pid != 0 && !url.is_empty())
}

async fn processes(view: tauri::Webview) -> Option<Processes> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let completion = std::sync::Arc::new(crate::sync::Mutex::new(Some(tx)));
    let callback_completion = completion.clone();
    let result = view.with_webview_isolated(move |platform| unsafe {
        let core = match platform.controller().CoreWebView2() {
            Ok(core) => core,
            Err(_) => {
                complete_once(&callback_completion, None);
                return;
            }
        };
        let environment = match core
            .cast::<ICoreWebView2_2>()
            .and_then(|core| core.Environment())
            .and_then(|environment| environment.cast::<ICoreWebView2Environment13>())
        {
            Ok(environment) => environment,
            Err(_) => {
                complete_once(&callback_completion, None);
                return;
            }
        };
        let callback_completion = callback_completion.clone();
        let launch_completion = callback_completion.clone();
        let handler = GetProcessExtendedInfosCompletedHandler::create(
            crate::isolate::com::completed(Box::new(move |status, processes| {
                if status.is_err() {
                    complete_once(&callback_completion, None);
                    return Ok(());
                }
                let Some(processes) = processes else {
                    complete_once(&callback_completion, None);
                    return Ok(());
                };
                let mut count = 0u32;
                if processes.Count(&mut count).is_err() {
                    complete_once(&callback_completion, None);
                    return Ok(());
                }
                let mut measurement = Vec::new();
                for index in 0..count {
                    let Ok(process) = processes.GetValueAtIndex(index) else {
                        continue;
                    };
                    let Ok(info) = process.ProcessInfo() else {
                        continue;
                    };
                    let mut kind = COREWEBVIEW2_PROCESS_KIND_BROWSER;
                    let mut pid = 0i32;
                    if info.Kind(&mut kind).is_err()
                        || kind != COREWEBVIEW2_PROCESS_KIND_RENDERER
                        || info.ProcessId(&mut pid).is_err()
                        || pid <= 0
                    {
                        continue;
                    }
                    let Ok(frames) = process.AssociatedFrameInfos() else {
                        continue;
                    };
                    let Ok(iterator) = frames.GetIterator() else {
                        continue;
                    };
                    let mut main_sources = Vec::new();
                    loop {
                        let mut has_current = windows_core::BOOL(0);
                        if iterator.HasCurrent(&mut has_current).is_err() || !has_current.as_bool()
                        {
                            break;
                        }
                        if let Ok(frame) = iterator.GetCurrent() {
                            if let Ok(frame2) = frame.cast::<ICoreWebView2FrameInfo2>() {
                                let mut frame_kind = COREWEBVIEW2_FRAME_KIND_UNKNOWN;
                                if frame2.FrameKind(&mut frame_kind).is_ok()
                                    && frame_kind == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME
                                {
                                    let mut raw_source = Default::default();
                                    if frame.Source(&mut raw_source).is_ok() {
                                        let source = CoTaskMemPWSTR::from(raw_source).to_string();
                                        if !source.is_empty() {
                                            main_sources.push(source);
                                        }
                                    }
                                }
                            }
                        }
                        let mut moved = windows_core::BOOL(0);
                        if iterator.MoveNext(&mut moved).is_err() || !moved.as_bool() {
                            break;
                        }
                    }
                    if !main_sources.is_empty() {
                        if let Some(bytes) = get_process_working_set_bytes(pid as u32) {
                            measurement.push((main_sources, bytes));
                        }
                    }
                }
                complete_once(&callback_completion, Some(measurement));
                Ok(())
            })),
        );
        if environment.GetProcessExtendedInfos(&handler).is_err() {
            complete_once(&launch_completion, None);
        }
    });
    if result.is_err() {
        complete_once(&completion, None);
    }
    rx.await.ok()?
}

// Queue all source lookups before waiting. Profiles sharing a browser process also share one query.
pub(super) async fn measure(app: &tauri::AppHandle, ids: &[String]) -> Result<Readings, String> {
    let mut pending = tokio::task::JoinSet::new();
    for id in ids {
        let Some(view) = app.get_webview(&crate::state::tab_model::webview_label_for_tab(id))
        else {
            continue;
        };
        let id = id.clone();
        pending.spawn(async move { (current_webview_source(&view).await, id, view) });
    }
    let mut groups = HashMap::new();
    while let Some(task) = pending.join_next().await {
        let (source, id, view) = task.map_err(|e| e.to_string())?;
        if let Some((pid, url)) = source {
            groups
                .entry(pid)
                .or_insert_with(|| (view, Vec::new()))
                .1
                .push((id, url));
        }
    }
    let mut measurements = tokio::task::JoinSet::new();
    for (view, tabs) in groups.into_values() {
        measurements.spawn(async move { (processes(view).await, tabs) });
    }
    let mut result = Readings::new();
    while let Some(task) = measurements.join_next().await {
        let (processes, tabs) = task.map_err(|e| e.to_string())?;
        let Some(processes) = processes else {
            return Err("Tab memory: WebView2 process query failed".into());
        };
        let sources: Vec<_> = tabs.iter().map(|(_, url)| url.clone()).collect();
        for (frames, bytes) in processes {
            let Some(target) = sources.iter().find(|url| frames.contains(url)) else {
                continue;
            };
            let count =
                super::associated_resident_tab_count(target, &sources, &frames).unwrap_or(1);
            for (id, url) in &tabs {
                if frames.contains(url) {
                    *result.entry(id.clone()).or_default() += bytes / count as u64;
                }
            }
        }
    }
    Ok(result)
}
