//! One open Lumen view: the `lumen-webview` host side, with its page in a separate process.
use super::action::{self, LumenAction};
use super::frame::{encode, LumenFrameInfo};
use lumen_webview::{CancellationToken, CursorIcon, LumenError, LumenWebView};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Default)]
struct LoadState {
    closed: bool,
    cancel: Option<CancellationToken>,
}

pub struct Session {
    helper: PathBuf,
    /// Created by the first load. Only worker threads wait for this lock.
    view: std::sync::Mutex<Option<LumenWebView>>,
    load: crate::sync::Mutex<LoadState>,
}

impl Session {
    pub fn new(helper: PathBuf) -> Self {
        Self {
            helper,
            view: Default::default(),
            load: Default::default(),
        }
    }

    /// Cancels a page load in progress and refuses further work, without waiting for the view.
    pub fn retire(&self) {
        let mut state = self.load.guard();
        state.closed = true;
        if let Some(cancel) = state.cancel.take() {
            cancel.cancel();
        }
    }

    fn begin_load(&self) -> Result<CancellationToken, String> {
        let token = CancellationToken::new();
        let mut state = self.load.guard();
        if state.closed {
            return Err("lumen.session_missing".into());
        }
        state.cancel = Some(token.clone());
        Ok(token)
    }

    pub fn open(&self, url: &str, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let started = Instant::now();
        let mut guard = self.view.lock().map_err(|_| "lumen.session_poisoned")?;
        let token = self.begin_load()?;
        // A view whose content process was lost stays closed: start a new one.
        if guard.as_ref().is_some_and(LumenWebView::is_closed) {
            *guard = None;
        }
        let view = match &mut *guard {
            Some(view) => view,
            empty => empty.insert(
                LumenWebView::builder()
                    .with_content_executable(&self.helper)
                    .with_size(width, height)
                    .build_offscreen()
                    .map_err(|e| format!("lumen.start_failed: {e}"))?,
            ),
        };
        let result = view
            .resize(width, height)
            .and_then(|()| view.load_url_with_cancel(url, &token));
        self.load.guard().cancel = None;
        result.map_err(|e| format!("lumen.load_failed: {e}"))?;
        reply(view, started)
    }

    pub fn interact(&self, action: LumenAction) -> Result<Vec<u8>, String> {
        let started = Instant::now();
        let mut guard = self.view.lock().map_err(|_| "lumen.session_poisoned")?;
        if self.load.guard().closed {
            return Err("lumen.session_missing".into());
        }
        let view = guard.as_mut().ok_or("lumen.no_frame")?;
        if let Err(error) = apply(view, action)? {
            if view.is_closed() {
                return Err(format!("lumen.worker_lost: {error}"));
            }
            // A link Lumen cannot follow (mailto:, for example) leaves the page usable.
            if error.code != "WEBVIEW_NAVIGATION_BLOCKED" {
                return Err(format!("lumen.interact_failed: {error}"));
            }
            crate::error_log::ignored::<(), _>(Err(error));
        }
        reply(view, started)
    }
}

/// The outer error is input Spark refuses, the inner one comes from the engine.
fn apply(view: &mut LumenWebView, action: LumenAction) -> Result<Result<(), LumenError>, String> {
    use lumen_webview::WindowEvent;
    let events = match action {
        LumenAction::Click { x, y } => action::click_events(x, y).to_vec(),
        LumenAction::Hover { x, y } => vec![WindowEvent::MouseMove { x, y }],
        LumenAction::Scroll { delta_x, delta_y } => vec![WindowEvent::Scroll { delta_x, delta_y }],
        LumenAction::Key {
            key,
            shift,
            control,
        } => vec![action::key_event(&key, shift, control)?],
        LumenAction::Text { text } => action::text_events(&text)?,
        LumenAction::Resize { width, height } => {
            let (width, height) = super::clamp_dimensions(width, height);
            return Ok(view.resize(width, height));
        }
        LumenAction::Tick { elapsed_ms } => return Ok(view.tick(action::tick_ms(elapsed_ms))),
        LumenAction::Back => return Ok(view.back()),
        LumenAction::Forward => return Ok(view.forward()),
        LumenAction::Reload => return Ok(view.reload()),
    };
    Ok(events
        .into_iter()
        .try_for_each(|event| view.handle_event(event)))
}

fn reply(view: &mut LumenWebView, started: Instant) -> Result<Vec<u8>, String> {
    let redraw = view.needs_redraw();
    let mut info = LumenFrameInfo {
        url: view.url().to_owned(),
        title: view.title().to_owned(),
        width: 0,
        height: 0,
        can_go_back: view.can_go_back(),
        can_go_forward: view.can_go_forward(),
        pointer: view.cursor() == CursorIcon::Pointer,
        elapsed_ms: 0.0,
    };
    let frame = view.frame().map_err(|e| format!("lumen.no_frame: {e}"))?;
    info.width = frame.width;
    info.height = frame.height;
    info.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    encode(&info, if redraw { frame.pixels } else { &[] })
}
