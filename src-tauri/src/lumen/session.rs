//! One open Lumen view: a runtime process of its own and the last frame it showed.
use super::action::LumenAction;
use super::frame::{encode, LumenFrameInfo};
use super::runtime::{Control, Failure, Runtime};
use std::sync::Arc;
use std::time::Instant;

#[derive(Default)]
struct Life {
    closed: bool,
    control: Option<Arc<Control>>,
}

#[derive(Default)]
struct View {
    runtime: Option<Runtime>,
    /// The last `frame` reply: two little-endian `u32` dimensions, then RGBA8 pixels.
    frame: Vec<u8>,
}

#[derive(Default)]
pub struct Session {
    /// Only worker threads wait for this lock.
    view: std::sync::Mutex<View>,
    life: crate::sync::Mutex<Life>,
}

impl Session {
    /// Ends the runtime, even in the middle of a load. Waits for it: not for the interface thread.
    pub fn retire(&self) {
        let control = {
            let mut life = self.life.guard();
            life.closed = true;
            life.control.take()
        };
        if let Some(control) = control {
            control.close();
        }
    }

    fn start(&self, view: &mut View) -> Result<(), String> {
        if self.life.guard().closed {
            return Err("lumen.session_missing".into());
        }
        if view.runtime.is_some() {
            return Ok(());
        }
        let runtime = Runtime::start()?;
        let control = runtime.control();
        let closed = {
            let mut life = self.life.guard();
            if !life.closed {
                life.control = Some(Arc::clone(&control));
            }
            life.closed
        };
        if closed {
            control.close();
            return Err("lumen.session_missing".into());
        }
        view.runtime = Some(runtime);
        Ok(())
    }

    /// Forgets a runtime that is gone, so the next page starts a new one.
    fn lose(&self, view: &mut View) {
        view.runtime = None;
        view.frame.clear();
        let control = self.life.guard().control.take();
        if let Some(control) = control {
            control.close();
        }
    }

    pub fn open(&self, url: &str, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let started = Instant::now();
        let mut guard = self.view.lock().map_err(|_| "lumen.session_poisoned")?;
        let view = &mut *guard;
        self.start(view)?;
        view.frame.clear();
        let runtime = view.runtime.as_mut().ok_or("lumen.session_missing")?;
        let loaded = [
            "permissions web".to_string(),
            format!("resize {width} {height}"),
            format!("url {url}"),
        ]
        .iter()
        .try_for_each(|command| runtime.call(command).map(|_| ()));
        let result = loaded.and_then(|()| reply(view, started));
        self.finish(view, result, "lumen.load_failed")
    }

    pub fn interact(&self, action: &LumenAction) -> Result<Vec<u8>, String> {
        let started = Instant::now();
        let command = action.command()?;
        let mut guard = self.view.lock().map_err(|_| "lumen.session_poisoned")?;
        let view = &mut *guard;
        let runtime = view.runtime.as_mut().ok_or("lumen.session_missing")?;
        let result = match runtime.call(&command) {
            Ok(_) => reply(view, started),
            Err(Failure::Refused(code)) => match reply(view, started) {
                // A link Lumen cannot follow (mailto:, for example) leaves the page as it was.
                Ok(frame) if code == "WEBVIEW_NAVIGATION_BLOCKED" => Ok(frame),
                Ok(_) => Err(Failure::Refused(code)),
                // The runtime replaced its page process after a crash, so the page is gone.
                Err(_) => Err(Failure::Lost(code)),
            },
            Err(lost) => Err(lost),
        };
        self.finish(view, result, "lumen.interact_failed")
    }

    fn finish(
        &self,
        view: &mut View,
        result: Result<Vec<u8>, Failure>,
        refused: &str,
    ) -> Result<Vec<u8>, String> {
        result.map_err(|failure| match failure {
            Failure::Refused(code) => format!("{refused}: {code}"),
            Failure::Lost(error) => {
                self.lose(view);
                if self.life.guard().closed {
                    // Closed by the user in the middle of a command: nothing crashed.
                    return "lumen.session_missing".into();
                }
                format!("lumen.worker_lost: {error}")
            }
        })
    }
}

/// What the interface shows now. The pixels are left out when they are the ones it already has.
fn reply(view: &mut View, started: Instant) -> Result<Vec<u8>, Failure> {
    let invalid = || Failure::Lost("invalid reply".into());
    let runtime = view.runtime.as_mut().ok_or_else(invalid)?;
    let frame = runtime.call("frame")?;
    let history = runtime.text("history")?;
    let (back, forward) = history.split_once(' ').ok_or_else(invalid)?;
    let (width, rest) = frame.split_first_chunk::<4>().ok_or_else(invalid)?;
    let (height, pixels) = rest.split_first_chunk::<4>().ok_or_else(invalid)?;
    let (width, height) = (u32::from_le_bytes(*width), u32::from_le_bytes(*height));
    if pixels.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(invalid());
    }
    let info = LumenFrameInfo {
        url: runtime.text("address")?,
        title: runtime.text("title")?,
        width,
        height,
        can_go_back: back == "true",
        can_go_forward: forward == "true",
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    };
    let changed = frame != view.frame;
    let encoded = encode(&info, if changed { pixels } else { &[] }).map_err(Failure::Lost)?;
    if changed {
        view.frame = frame;
    }
    Ok(encoded)
}
