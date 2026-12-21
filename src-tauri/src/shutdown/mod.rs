pub mod model;
use crate::sync::Mutex;
use crate::{
    database::navigation_writer::NavigationWriter, downloads::manager::DownloadManager,
    state::browser_state::BrowserState,
};
use model::{ShutdownDownload, ShutdownPurpose, ShutdownReview, ShutdownRisk, ShutdownState};
use tauri::{AppHandle, Manager};

pub struct ShutdownService(Mutex<ShutdownState>);
impl Default for ShutdownService {
    fn default() -> Self {
        Self(Mutex::new(ShutdownState {
            phase: "idle".into(),
            ..Default::default()
        }))
    }
}
impl ShutdownService {
    pub fn snapshot(&self) -> Result<ShutdownState, String> {
        Ok(self.0.lock().map_err(|e| e.to_string())?.clone())
    }
    pub fn blocked(&self) -> bool {
        self.0.lock().map_or(true, |s| s.phase != "idle")
    }
    fn publish(&self, app: &AppHandle) -> Result<ShutdownState, String> {
        let state = self.snapshot()?;
        crate::error_log::ignored(crate::security::emit_shell(app, "shutdown-state", &state));
        Ok(state)
    }
    pub fn request(
        &self,
        app: &AppHandle,
        update_version: Option<String>,
    ) -> Result<ShutdownState, String> {
        let purpose = if update_version.is_some() {
            ShutdownPurpose::InstallUpdate
        } else {
            ShutdownPurpose::Exit
        };
        self.request_purpose(app, purpose, update_version)
    }
    pub fn request_restart(&self, app: &AppHandle) -> Result<ShutdownState, String> {
        self.request_purpose(app, ShutdownPurpose::RestartRuntime, None)
    }
    fn request_purpose(
        &self,
        app: &AppHandle,
        purpose: ShutdownPurpose,
        update_version: Option<String>,
    ) -> Result<ShutdownState, String> {
        let mut state = self.0.lock().map_err(|e| e.to_string())?;
        if state.phase != "idle" {
            return Ok(state.clone());
        }
        *state = ShutdownState {
            purpose,
            revision: state.revision + 1,
            phase: "flushing".into(),
            attempt: Some(crate::window::webview_manager::create_internal_bridge_token()),
            update_version,
            review: None,
            error: None,
        };
        drop(state);
        self.publish(app)
    }
    pub fn cancel(&self, app: &AppHandle, attempt: &str) -> Result<ShutdownState, String> {
        let mut state = self.0.lock().map_err(|e| e.to_string())?;
        if state.attempt.as_deref() != Some(attempt)
            || matches!(state.phase.as_str(), "committing" | "closing")
        {
            return Err("shutdown.stale_attempt".into());
        }
        if state.phase == "error" {
            crate::recovery::resume_after_installer(&app.state::<BrowserState>())?;
        }
        *state = ShutdownState {
            revision: state.revision + 1,
            phase: "idle".into(),
            ..Default::default()
        };
        drop(state);
        self.publish(app)
    }
    pub fn failed(&self, app: &AppHandle, error: String) -> Result<ShutdownState, String> {
        let mut state = self.0.lock().map_err(|e| e.to_string())?;
        // The dialog only shows a friendly message: the exact failure must reach the log.
        crate::error_log::report(
            crate::error_log::Level::Error,
            "shutdown",
            &format!("Closing Spark failed: {error}"),
            &format!(
                "purpose: {:?}, phase before the failure: {}, update: {:?}",
                state.purpose, state.phase, state.update_version
            ),
        );
        state.phase = "error".into();
        state.error = Some(error);
        state.revision += 1;
        drop(state);
        self.publish(app)
    }
    pub fn prepare(&self, app: &AppHandle, attempt: &str) -> Result<ShutdownState, String> {
        let mut state = self.0.lock().map_err(|e| e.to_string())?;
        if state.attempt.as_deref() != Some(attempt)
            || !matches!(state.phase.as_str(), "flushing" | "error")
        {
            return Err("shutdown.stale_attempt".into());
        }
        let mut review = review(app)?;
        state.revision += 1;
        review.revision = state.revision;
        state.review = Some(review);
        state.phase = "review".into();
        state.error = None;
        drop(state);
        self.publish(app)
    }
    pub async fn confirm(
        &self,
        app: AppHandle,
        attempt: String,
        revision: u64,
    ) -> Result<ShutdownState, String> {
        let approved = {
            let mut state = self.0.lock().map_err(|e| e.to_string())?;
            if state.attempt.as_deref() != Some(&attempt)
                || state.phase != "review"
                || state.review.as_ref().map(|r| r.revision) != Some(revision)
            {
                return Err("shutdown.stale_attempt".into());
            }
            let current = review(&app)?;
            if !state.review.as_ref().is_some_and(|r| r.covers(&current)) {
                state.revision += 1;
                state.review = Some(ShutdownReview {
                    revision: state.revision,
                    ..current
                });
                drop(state);
                return self.publish(&app);
            }
            state.phase = "committing".into();
            state.revision += 1;
            state.clone()
        };
        self.publish(&app)?;
        const PERSIST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
        let purpose = approved.purpose;
        let a = app.clone();
        let result = tokio::time::timeout(
            PERSIST_TIMEOUT,
            tauri::async_runtime::spawn_blocking(move || persist(&a, &approved)),
        )
        .await
        .map_err(|_| "shutdown.persist_timeout".to_owned())
        .and_then(|joined| joined.map_err(|e| e.to_string()))
        .and_then(|r| r);
        match result {
            Ok(Some(changed)) => {
                let mut state = self.0.lock().map_err(|e| e.to_string())?;
                state.revision += 1;
                state.phase = "review".into();
                state.review = Some(ShutdownReview {
                    revision: state.revision,
                    ..changed
                });
                drop(state);
                self.publish(&app)
            }
            Ok(None) => {
                if purpose == ShutdownPurpose::RestartRuntime {
                    // The windows stay: if the restart fails, Spark carries on.
                    self.closing(&app)?;
                    let_page_storage_settle(&app, false).await;
                    if let Err(error) = crate::webview_runtime::restart(&app) {
                        crate::error_log::ignored(resume(&app));
                        return self.failed(&app, error);
                    }
                    return self.snapshot();
                }
                let version = self.snapshot()?.update_version;
                if let Some(version) = version {
                    #[cfg(any(windows, target_os = "linux"))]
                    let result = crate::updates::install(app.clone(), version, true).await;
                    #[cfg(not(any(windows, target_os = "linux")))]
                    let result: Result<(), String> = {
                        let _ = version;
                        Err("shutdown.update_unavailable".into())
                    };
                    crate::error_log::ignored(resume(&app));
                    self.failed(
                        &app,
                        result
                            .err()
                            .unwrap_or_else(|| "shutdown.installer_returned".into()),
                    )
                } else {
                    crate::private_session::schedule_cleanup(&app);
                    self.closing(&app)?;
                    let_page_storage_settle(&app, true).await;
                    app.exit(0);
                    self.snapshot()
                }
            }
            Err(error) => {
                crate::error_log::ignored(resume(&app));
                self.failed(&app, format!("shutdown.save_failed: {error}"))
            }
        }
    }
}
/// Linux: WebKit writes what pages and the interface keep in `localStorage` about half a second
/// after the change, and its processes are stopped together with Spark. Without this wait, a setting
/// changed just before closing is lost. The windows are hidden first so the wait is not seen.
#[cfg(target_os = "linux")]
async fn let_page_storage_settle(app: &AppHandle, hide_windows: bool) {
    const STORAGE_WRITE_DELAY: std::time::Duration = std::time::Duration::from_secs(1);
    if hide_windows {
        for window in app.windows().into_values() {
            crate::error_log::ignored(window.hide());
        }
    }
    tokio::time::sleep(STORAGE_WRITE_DELAY).await;
}
#[cfg(not(target_os = "linux"))]
async fn let_page_storage_settle(_app: &AppHandle, _hide_windows: bool) {}

impl ShutdownService {
    /// Everything is saved and Spark is about to end: nothing is left to show or cancel.
    fn closing(&self, app: &AppHandle) -> Result<(), String> {
        {
            let mut state = self.0.lock().map_err(|e| e.to_string())?;
            state.phase = "closing".into();
            state.revision += 1;
        }
        self.publish(app).map(|_| ())
    }
}

pub fn review(app: &AppHandle) -> Result<ShutdownReview, String> {
    let mut tabs: Vec<_> = app
        .state::<BrowserState>()
        .snapshot_tabs()
        .into_iter()
        .filter(|t| {
            t.activity.dirty_form
                || (t.activity.playing_media || t.activity.picture_in_picture)
                || t.activity.downloading
        })
        .map(|t| ShutdownRisk {
            id: t.id,
            title: t.title,
            url: t.url,
            form: t.activity.dirty_form,
            media: t.activity.playing_media || t.activity.picture_in_picture,
            native_download: t.activity.downloading,
        })
        .collect();
    tabs.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out = ShutdownReview {
        tabs,
        ..Default::default()
    };
    let (downloads, native) = app.state::<DownloadManager>().exit_risks()?;
    out.downloads = downloads;
    out.native_downloads = native
        .into_iter()
        .map(|task| ShutdownDownload {
            id: task.id,
            file_name: task.file_name,
        })
        .collect();
    if app
        .state::<crate::updates::UpdateService>()
        .snapshot()?
        .status
        == "downloading"
    {
        out.downloads.push("application-update".into());
    }
    Ok(out)
}
/// Off the UI thread: drain writers before taking the lock they also acquire.
fn persist(app: &AppHandle, approved: &ShutdownState) -> Result<Option<ShutdownReview>, String> {
    let writer = app.state::<NavigationWriter>();
    writer.freeze()?;
    let current = review(app)?;
    if !approved.review.as_ref().is_some_and(|r| r.covers(&current)) {
        writer.resume();
        return Ok(Some(current));
    }
    let downloads = app.state::<DownloadManager>();
    if approved.update_version.is_some() {
        crate::updates::validate_restart(
            &app.state::<BrowserState>().snapshot_tabs(),
            downloads.list()?.iter().any(|d| d.pending()),
            true,
        )?;
    }
    // Capture window geometry before acquiring `tab_operations` (Rule 9: never wait on the UI
    // thread while holding a lock).
    crate::window::browser_windows::capture_all(app);
    let browser = app.state::<BrowserState>();
    let _tabs = browser.session().blocking_operation();
    let final_review = review(app)?;
    if final_review.tabs.iter().any(|t| {
        (t.form || t.media)
            && !approved.review.as_ref().is_some_and(|r| {
                r.tabs.iter().any(|a| {
                    a.id == t.id && a.url == t.url && (!t.form || a.form) && (!t.media || a.media)
                })
            })
    }) {
        writer.resume();
        return Ok(Some(final_review));
    }
    if approved.update_version.is_none() {
        app.state::<crate::updates::UpdateService>()
            .settle_for_exit()?;
        downloads.shutdown();
        crate::downloads::native::stop_for_exit(app)?;
    }
    downloads.flush(app)?;
    browser.persist_run_checkpoint(crate::database::recovery_repo::RunCheckpoint::CleanExit)?;
    Ok(None)
}
fn resume(app: &AppHandle) -> Result<(), String> {
    let result = crate::recovery::resume_after_installer(&app.state::<BrowserState>());
    app.state::<NavigationWriter>().resume();
    result
}

/// Arms a 3-second final teardown watchdog once `RunEvent::Exit` has already flushed all state
/// and written `clean_exit()`. If WebView2/COM DLL teardown deadlocks after windows close, this
/// terminates the zombie process so it can never keep holding the profile lock in the background.
pub fn arm_exit_watchdog() {
    crate::error_log::ignored(
        std::thread::Builder::new()
            .name("exit-watchdog".into())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(3));
                force_terminate_self();
            }),
    );
}

fn force_terminate_self() -> ! {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    #[cfg(target_os = "linux")]
    unsafe {
        libc::_exit(0);
    }
    #[allow(unreachable_code)]
    std::process::exit(0)
}
