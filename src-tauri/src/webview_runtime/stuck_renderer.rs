//! Ends the process drawing a frozen interface. A stuck renderer answers nothing, not even a request
//! to reload or to stop its script, so the only way out is to end that one process. The engine then
//! reports it as lost and the interface is loaded again (`process_failure`).
use crate::isolate::PlatformAccess as _;
use crate::sync::Mutex;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot::{channel, Sender};
use webview2_com::{GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows_core::Interface;

/// The engine's own process answers this, so it does not take long.
const TIMEOUT: Duration = Duration::from_secs(5);

type Reply = Arc<Mutex<Option<Sender<Result<(), String>>>>>;

fn answer(reply: &Reply, result: Result<(), String>) {
    if let Some(sender) = reply.guard().take() {
        // Nobody is left to tell when the wait already ran out.
        drop(sender.send(result));
    }
}

/// Whether one of the frames drawn by this process is the main frame `wanted`.
unsafe fn draws(
    process: &ICoreWebView2ProcessExtendedInfo,
    wanted: u32,
) -> windows_core::Result<bool> {
    // The iterator does not keep its collection alive: dropping it early is an access violation.
    let frames = process.AssociatedFrameInfos()?;
    let iterator = frames.GetIterator()?;
    let mut present = windows_core::BOOL(0);
    iterator.HasCurrent(&mut present)?;
    while present.as_bool() {
        let frame = iterator.GetCurrent()?.cast::<ICoreWebView2FrameInfo2>()?;
        let mut id = 0;
        frame.FrameId(&mut id)?;
        if id == wanted {
            return Ok(true);
        }
        iterator.MoveNext(&mut present)?;
    }
    Ok(false)
}

unsafe fn end_renderer_of(
    processes: &ICoreWebView2ProcessExtendedInfoCollection,
    wanted: u32,
) -> Result<(), String> {
    let text = |error: windows_core::Error| error.to_string();
    let mut count = 0;
    processes.Count(&mut count).map_err(text)?;
    for index in 0..count {
        let process = processes.GetValueAtIndex(index).map_err(text)?;
        let info = process.ProcessInfo().map_err(text)?;
        let mut kind = COREWEBVIEW2_PROCESS_KIND_BROWSER;
        info.Kind(&mut kind).map_err(text)?;
        if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER || !draws(&process, wanted).map_err(text)? {
            continue;
        }
        let mut pid = 0;
        info.ProcessId(&mut pid).map_err(text)?;
        let pid = u32::try_from(pid).map_err(|e| e.to_string())?;
        let handle = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| e.to_string())?;
        let ended = TerminateProcess(handle, 1).map_err(|e| e.to_string());
        crate::error_log::ignored(CloseHandle(handle));
        return ended;
    }
    Err("the engine did not say which process draws this interface".into())
}

pub(super) async fn end(view: &tauri::Webview) -> Result<(), String> {
    let (sender, receiver) = channel();
    let reply: Reply = Arc::new(Mutex::new(Some(sender)));
    let platform_reply = reply.clone();
    view.with_webview_isolated(move |platform| {
        let asked = (|| unsafe {
            let core = platform.controller().CoreWebView2()?;
            let mut frame = 0;
            core.cast::<ICoreWebView2_20>()?.FrameId(&mut frame)?;
            let environment = core
                .cast::<ICoreWebView2_2>()?
                .Environment()?
                .cast::<ICoreWebView2Environment13>()?;
            let done = platform_reply.clone();
            environment.GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(
                crate::isolate::com::completed(Box::new(move |status, processes| {
                    let result = status.map_err(|e| e.to_string()).and_then(|()| {
                        let processes = processes.ok_or("the engine listed no processes")?;
                        end_renderer_of(&processes, frame)
                    });
                    answer(&done, result);
                    Ok(())
                })),
            ))
        })();
        if let Err(error) = asked {
            answer(&platform_reply, Err(error.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    tokio::time::timeout(TIMEOUT, receiver)
        .await
        .map_err(|_| "the engine did not list its processes in time".to_string())?
        .map_err(|e| e.to_string())?
}
