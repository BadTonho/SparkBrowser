//! Watches native downloads straight from WebView2, so a lost event or a stalled transfer never
//! leaves a download spinning in the list without a trace in the error log.
use super::{apply_state, DANGEROUS_STATUS, OPERATIONS};
use crate::isolate::MainThread as _;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::*;

/// How often a native download is checked straight from WebView2 (see [`watch`]).
const WATCH_EVERY: Duration = Duration::from_secs(5);
/// How long a running native download may receive nothing before it is logged as stalled.
const STALL_AFTER: Duration = Duration::from_secs(30);
/// Longest wait for the interface thread to answer one check.
const PROBE_LIMIT: Duration = Duration::from_secs(10);

/// What one check read from a native download.
#[derive(Debug)]
struct Probe {
    state: COREWEBVIEW2_DOWNLOAD_STATE,
    received: i64,
    total: i64,
    /// Waiting for the person to keep or discard a dangerous file: nothing is stalled.
    awaiting: bool,
}

/// Reads a tracked native download from WebView2 and brings the list in step with it: an event
/// that never arrived must not leave a download spinning forever. `None` once it is no longer
/// tracked (finished, cancelled or closed with its page). Runs on the interface thread.
fn probe(app: &AppHandle, id: &str) -> Option<Probe> {
    use super::DownloadManager;
    let core = OPERATIONS.with(|map| map.borrow().get(id).map(|v| v.core.clone()))?;
    let (mut state, mut received, mut total) = (Default::default(), 0, 0);
    let read = unsafe {
        core.State(&mut state)
            .and_then(|_| core.BytesReceived(&mut received))
            .and_then(|_| core.TotalBytesToReceive(&mut total))
    };
    if let Err(error) = read {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "downloads",
            "native download could not be read",
            &format!("downloads::native_windows::probe: reading download {id} from WebView2 failed: {error}"),
        );
        return None;
    }
    let manager = app.state::<DownloadManager>();
    let task = manager.record(id).ok()?.task;
    let awaiting = task.status == DANGEROUS_STATUS;
    let missed = if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
        !matches!(task.status.as_str(), "Downloading" | DANGEROUS_STATUS)
    } else if state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
        !matches!(task.status.as_str(), "Paused" | "Interrupted")
    } else {
        true
    };
    if missed {
        crate::error_log::report(
            crate::error_log::Level::Info,
            "downloads",
            "native download state caught up",
            &format!(
                "downloads::native_windows::probe: download {id} is in WebView2 state {} but the list said {}; no state event arrived",
                state.0, task.status
            ),
        );
        crate::error_log::ignored(apply_state(app, id, &core));
    } else if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS
        && task.received != received.max(0) as u64
    {
        manager.update(app, id, |t| {
            t.received = received.max(0) as u64;
            t.total = (total >= 0).then_some(total as u64);
        });
    }
    Some(Probe {
        state,
        received,
        total,
        awaiting,
    })
}

/// Watches a native download until it is no longer tracked. WebView2 can stop sending progress
/// (or the transfer can stall, for example while an antivirus holds it) without reporting
/// anything; this keeps the list current and writes a stalled transfer to the error log.
pub(super) fn watch(app: &AppHandle, id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last = None;
        let mut still = Duration::ZERO;
        let mut reported = false;
        loop {
            tokio::time::sleep(WATCH_EVERY).await;
            let (send, receive) = tokio::sync::oneshot::channel();
            let (a, i) = (app.clone(), id.clone());
            if let Err(error) = app.run_on_main_thread_isolated(move || {
                crate::error_log::ignored(send.send(probe(&a, &i)));
            }) {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "downloads",
                    "native download watch stopped",
                    &format!(
                        "downloads::native_windows::watch: could not check download {id}: {error}"
                    ),
                );
                return;
            }
            let probe = match tokio::time::timeout(PROBE_LIMIT, receive).await {
                Ok(Ok(Some(probe))) => probe,
                Ok(Ok(None)) | Ok(Err(_)) => return,
                Err(_) => {
                    crate::error_log::report(
                        crate::error_log::Level::Warning,
                        "downloads",
                        "native download check timed out",
                        &format!(
                            "downloads::native_windows::watch: the interface thread did not answer the check of download {id} within {}s",
                            PROBE_LIMIT.as_secs()
                        ),
                    );
                    continue;
                }
            };
            if probe.state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS
                || probe.awaiting
                || last != Some(probe.received)
            {
                last = (probe.state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS)
                    .then_some(probe.received);
                still = Duration::ZERO;
                reported = false;
                continue;
            }
            still += WATCH_EVERY;
            if still >= STALL_AFTER && !reported {
                reported = true;
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "downloads",
                    "native download stalled",
                    &format!(
                        "downloads::native_windows::watch: WebView2 received nothing for download {id} for {}s (still in progress at {} of {} bytes); the network, the server or an antivirus may be holding it",
                        still.as_secs(),
                        probe.received,
                        probe.total
                    ),
                );
            }
        }
    });
}
