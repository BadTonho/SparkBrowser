//! Client of the Lumen runtime, a separate program driven through its standard input and output.
//! Each request and reply is a little-endian `u32` length and its content; a reply starts with a
//! status byte. The protocol is documented in Lumen's `docs/en/architecture/distribution.md`.
use crate::tools::lumen::{self, bundle::PROTOCOL, Build};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

const MAX_REPLY_BYTES: usize = 72 * 1024 * 1024;
const START_LIMIT: Duration = Duration::from_secs(15);
const CLOSE_LIMIT: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum Failure {
    /// The runtime answered with one of its error codes and still works.
    Refused(String),
    /// The runtime is gone or no longer makes sense.
    Lost(String),
}

/// The half that can end the runtime while another thread waits for a reply.
pub struct Control {
    child: crate::sync::Mutex<Child>,
    input: crate::sync::Mutex<Option<ChildStdin>>,
}

impl Control {
    fn kill(&self) {
        crate::error_log::ignored(self.child.guard().kill());
    }

    fn exited(&self) -> bool {
        !matches!(self.child.guard().try_wait(), Ok(None))
    }

    fn send(&self, request: &str) -> std::io::Result<()> {
        let mut input = self.input.guard();
        let pipe = input.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let length = u32::try_from(request.len()).map_err(std::io::Error::other)?;
        pipe.write_all(&length.to_le_bytes())?;
        pipe.write_all(request.as_bytes())?;
        pipe.flush()
    }

    /// Asks the runtime to stop, which also cancels a page that is loading, and ends it if it does
    /// not. Takes up to `CLOSE_LIMIT`: never call it on the interface thread.
    pub fn close(&self) {
        if self.exited() {
            return;
        }
        // A runtime that cannot be asked is ended right away.
        let asked = self.send("close").is_ok();
        self.input.guard().take();
        let started = Instant::now();
        while asked && started.elapsed() < CLOSE_LIMIT {
            if self.exited() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.kill();
        crate::error_log::ignored(self.child.guard().wait());
    }
}

pub struct Runtime {
    control: Arc<Control>,
    output: ChildStdout,
}

impl Runtime {
    /// Starts the installed Lumen. One that does not start gives way to the previous build.
    pub fn start() -> Result<Self, String> {
        let mut build = lumen::current().ok_or("lumen.not_installed")?;
        loop {
            match Self::start_build(&build) {
                Ok(runtime) => return Ok(runtime),
                Err(error) => match lumen::fall_back_from(&build, &error) {
                    Some(previous) => build = previous,
                    None => return Err(format!("lumen.start_failed: {error}")),
                },
            }
        }
    }

    fn start_build(build: &Build) -> Result<Self, String> {
        let mut runtime = Self::spawn(&build.program())?;
        let (ready, waiting) = mpsc::channel::<()>();
        let control = runtime.control();
        std::thread::spawn(move || {
            if waiting.recv_timeout(START_LIMIT) == Err(mpsc::RecvTimeoutError::Timeout) {
                control.kill();
            }
        });
        let version = runtime.text("version");
        drop(ready);
        let problem = match version {
            Ok(text) if text.split(' ').next() == Some(&PROTOCOL.to_string()) => {
                return Ok(runtime)
            }
            Ok(text) => format!("unknown protocol: {text}"),
            Err(error) => format!("{error:?}"),
        };
        runtime.control.close();
        Err(problem)
    }

    fn spawn(program: &Path) -> Result<Self, String> {
        let mut command = Command::new(program);
        command
            .arg("--stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|e| e.to_string())?;
        let input = child.stdin.take();
        let output = child.stdout.take().ok_or("no output pipe")?;
        Ok(Self {
            control: Arc::new(Control {
                child: crate::sync::Mutex::new(child),
                input: crate::sync::Mutex::new(input),
            }),
            output,
        })
    }

    pub fn control(&self) -> Arc<Control> {
        Arc::clone(&self.control)
    }

    pub fn call(&mut self, request: &str) -> Result<Vec<u8>, Failure> {
        self.control
            .send(request)
            .map_err(|e| Failure::Lost(e.to_string()))?;
        read_reply(&mut self.output)
    }

    pub fn text(&mut self, request: &str) -> Result<String, Failure> {
        String::from_utf8(self.call(request)?).map_err(|e| Failure::Lost(e.to_string()))
    }
}

fn read_reply(output: &mut impl Read) -> Result<Vec<u8>, Failure> {
    let lost = |error: std::io::Error| Failure::Lost(error.to_string());
    let mut header = [0; 5];
    output.read_exact(&mut header).map_err(lost)?;
    let [a, b, c, d, status] = header;
    let length = u32::from_le_bytes([a, b, c, d]) as usize;
    if !(1..=MAX_REPLY_BYTES).contains(&length) || status > 1 {
        return Err(Failure::Lost("invalid reply".into()));
    }
    let mut data = vec![0; length - 1];
    output.read_exact(&mut data).map_err(lost)?;
    if status == 0 {
        return Ok(data);
    }
    // Only plain codes are expected; anything else must not reach the interface.
    let code = String::from_utf8_lossy(&data)
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .take(64)
        .collect();
    Err(Failure::Refused(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_are_bounded_and_errors_are_plain_codes() {
        let reply = |bytes: &[u8]| read_reply(&mut &bytes[..]);
        assert_eq!(reply(&[3, 0, 0, 0, 0, b'o', b'k']).unwrap(), b"ok");
        assert!(matches!(
            reply(&[4, 0, 0, 0, 1, b'A', b'<', b'B']),
            Err(Failure::Refused(code)) if code == "AB"
        ));
        for bad in [
            &[0, 0, 0, 0, 0][..],
            &[255, 255, 255, 255, 0],
            &[1, 0, 0, 0, 2],
            &[9, 0, 0, 0, 0],
            &[],
        ] {
            assert!(matches!(reply(bad), Err(Failure::Lost(_))));
        }
    }
}
