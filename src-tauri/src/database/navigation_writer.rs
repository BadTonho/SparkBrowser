use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender, SyncSender},
    Arc,
};
use tauri::{AppHandle, Manager};

enum Write {
    Session,
    Visit { title: String, url: String },
    Title { title: String, url: String },
    Flush(Sender<Result<(), String>>),
}

/// One ordered worker keeps SQLite I/O out of native WebView callbacks.
pub struct NavigationWriter {
    send: SyncSender<Write>,
    session_queued: Arc<AtomicBool>,
    paused: Mutex<bool>,
}

impl NavigationWriter {
    pub fn start(app: AppHandle) -> Result<Self, String> {
        let (send, receive) = mpsc::sync_channel(256);
        let session_queued = Arc::new(AtomicBool::new(false));
        let queued_for_worker = session_queued.clone();
        std::thread::Builder::new()
            .name("navigation-writer".into())
            .spawn(move || {
                let mut last_error = None;
                for write in receive {
                    match write {
                        Write::Session => {
                            queued_for_worker.store(false, Ordering::Release);
                            let state = app.state::<BrowserState>();
                            let _operation = state.session().blocking_operation();
                            if let Err(error) = state.persist_session() {
                                last_error = Some(error);
                                crate::error_log::ignored(crate::security::emit_shell(
                                    &app,
                                    "browser-error",
                                    "Could not persist the session",
                                ));
                            }
                        }
                        Write::Visit { title, url } => {
                            let state = app.state::<BrowserState>();
                            // Snapshot only after serialized tab operations have finished.
                            let _operation = state.session().blocking_operation();
                            let result = state
                                .record_history_visit(&title, &url)
                                .and_then(|()| state.persist_session());
                            if let Err(error) = result {
                                last_error = Some(error);
                                crate::error_log::ignored(crate::security::emit_shell(
                                    &app,
                                    "browser-error",
                                    "Could not persist navigation data",
                                ));
                            } else {
                                crate::window::new_tab::invalidate(&app);
                                crate::taskbar::refresh(&app);
                            }
                        }
                        Write::Title { title, url } => {
                            let state = app.state::<BrowserState>();
                            let _operation = state.session().blocking_operation();
                            if let Err(error) = state.retitle_history_visit(&title, &url) {
                                crate::error_log::warn(&format!(
                                    "History: the title of a visit was not updated: {error}"
                                ));
                            }
                        }
                        Write::Flush(reply) => {
                            crate::error_log::ignored(
                                reply.send(last_error.take().map_or(Ok(()), Err)),
                            );
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            send,
            session_queued,
            paused: Mutex::new(false),
        })
    }

    pub fn visit(&self, title: String, url: String) -> Result<(), String> {
        let paused = self.paused.lock().map_err(|e| e.to_string())?;
        if *paused {
            return Ok(());
        }
        self.send
            .try_send(Write::Visit { title, url })
            .map_err(|e| e.to_string())
    }

    /// A page's title arrived: the visit recorded for its address takes it.
    pub fn title(&self, title: String, url: String) -> Result<(), String> {
        let paused = self.paused.lock().map_err(|e| e.to_string())?;
        if *paused {
            return Ok(());
        }
        self.send
            .try_send(Write::Title { title, url })
            .map_err(|e| e.to_string())
    }

    pub fn session(&self) -> Result<(), String> {
        let paused = self.paused.lock().map_err(|e| e.to_string())?;
        if *paused {
            return Ok(());
        }
        if self.session_queued.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        if let Err(error) = self.send.try_send(Write::Session) {
            self.session_queued.store(false, Ordering::Release);
            return Err(error.to_string());
        }
        Ok(())
    }

    /// Call off the UI thread; acknowledges all earlier writes and their failures.
    pub fn flush(&self) -> Result<(), String> {
        const FLUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
        let (send, receive) = mpsc::channel();
        let started = std::time::Instant::now();
        let mut message = Write::Flush(send);
        loop {
            match self.send.try_send(message) {
                Ok(()) => break,
                Err(mpsc::TrySendError::Full(back)) if started.elapsed() < FLUSH_TIMEOUT => {
                    message = back;
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(error) => return Err(format!("navigation_writer.flush_enqueue: {error}")),
            }
        }
        receive
            .recv_timeout(FLUSH_TIMEOUT.saturating_sub(started.elapsed()))
            .map_err(|e| format!("navigation_writer.flush_timeout: {e}"))?
    }

    /// Stop accepting navigation writes before draining the queue for an installer exit.
    pub fn freeze(&self) -> Result<(), String> {
        *self.paused.lock().map_err(|e| e.to_string())? = true;
        if let Err(error) = self.flush() {
            self.resume();
            return Err(error);
        }
        Ok(())
    }
    pub fn resume(&self) {
        if let Ok(mut paused) = self.paused.lock() {
            *paused = false;
        }
        crate::error_log::ignored(self.session());
    }
}
