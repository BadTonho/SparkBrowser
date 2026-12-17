//! Secondary experimental web engine powered by Lumen (`TonhoStudios/lumen`).
//!
//! The operating system web view stays the main engine: nothing here runs until the user opens a tab
//! in Lumen. The whole engine (network, page and painting) runs in its own program, downloaded apart
//! from Spark (`crate::tools::lumen`), with one process per open tab. Talking to it happens off the
//! interface thread and never holds the service lock, preserving Rule 9.
mod action;
mod frame;
mod runtime;
mod session;

pub use action::LumenAction;
use session::Session;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::Url;

const MAX_CONCURRENT_SESSIONS: usize = 8;
const MIN_VIEWPORT_DIM: u32 = 240;
const MAX_VIEWPORT_DIM: u32 = 3840;

/// Manages the open Lumen views, keyed by tab id.
#[derive(Default)]
pub struct LumenService {
    sessions: crate::sync::Mutex<HashMap<String, Arc<Session>>>,
}

/// Validates that a URL is safe to fetch in Lumen (HTTP/HTTPS only, no internal or file schemes).
pub fn validate_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let parsed = Url::parse(trimmed).map_err(|_| "lumen.invalid_url".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("lumen.http_required".into());
    }
    Ok(parsed.into())
}

fn clamp_dimensions(width: u32, height: u32) -> (u32, u32) {
    (
        width.clamp(MIN_VIEWPORT_DIM, MAX_VIEWPORT_DIM),
        height.clamp(MIN_VIEWPORT_DIM, MAX_VIEWPORT_DIM),
    )
}

/// Ending the runtime can take a moment, so the interface thread never does it.
fn dispose(session: Arc<Session>) {
    drop(tauri::async_runtime::spawn_blocking(move || {
        session.retire()
    }));
}

impl LumenService {
    fn get_or_create(&self, tab_id: &str) -> Arc<Session> {
        let mut evicted = None;
        let session = {
            let mut sessions = self.sessions.guard();
            if let Some(existing) = sessions.get(tab_id) {
                return Arc::clone(existing);
            }
            if sessions.len() >= MAX_CONCURRENT_SESSIONS {
                let key = sessions.keys().next().cloned();
                evicted = key.and_then(|key| sessions.remove(&key));
            }
            let session = Arc::new(Session::default());
            sessions.insert(tab_id.to_string(), Arc::clone(&session));
            session
        };
        if let Some(old) = evicted {
            dispose(old);
        }
        session
    }

    fn get(&self, tab_id: &str) -> Result<Arc<Session>, String> {
        self.sessions
            .guard()
            .get(tab_id)
            .cloned()
            .ok_or_else(|| "lumen.session_missing".into())
    }

    /// Opens or navigates a tab's Lumen view to `url` off the UI thread.
    pub async fn open(
        &self,
        tab_id: String,
        url: String,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let url = validate_url(&url)?;
        let (width, height) = clamp_dimensions(width, height);
        let session = self.get_or_create(&tab_id);
        run(move || session.open(&url, width, height)).await
    }

    /// Sends input, history or elapsed time to an open Lumen view.
    pub async fn interact(&self, tab_id: String, action: LumenAction) -> Result<Vec<u8>, String> {
        let session = self.get(&tab_id)?;
        run(move || session.interact(&action)).await
    }

    /// Closes every view and waits for their runtimes to end, so their files can be removed.
    pub async fn close_all(&self) {
        let sessions: Vec<_> = self.sessions.guard().drain().collect();
        let ended = tauri::async_runtime::spawn_blocking(move || {
            sessions.iter().for_each(|(_, session)| session.retire());
        });
        crate::error_log::ignored(ended.await);
    }

    /// Closes the view of `tab_id` and ends its runtime.
    pub fn close(&self, tab_id: &str) {
        let removed = self.sessions.guard().remove(tab_id);
        if let Some(session) = removed {
            dispose(session);
        }
    }
}

async fn run(
    work: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
) -> Result<Vec<u8>, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| format!("lumen.worker_failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_validation_allows_only_http_and_https() {
        assert_eq!(
            validate_url("https://example.com/docs").unwrap(),
            "https://example.com/docs"
        );
        assert_eq!(
            validate_url("http://localhost:8080/").unwrap(),
            "http://localhost:8080/"
        );
        for blocked in [
            "",
            "spark://newtab",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,<h1>hi</h1>",
        ] {
            assert!(validate_url(blocked).is_err(), "{blocked} must be rejected");
        }
    }

    #[test]
    fn dimensions_are_clamped() {
        assert_eq!(
            clamp_dimensions(50, 99999),
            (MIN_VIEWPORT_DIM, MAX_VIEWPORT_DIM)
        );
    }

    const PAGE: &str = r##"<!doctype html><title>start</title><body style="margin:0">
<input style="display:block;width:200px;height:40px">
<a href="/next" style="display:block;width:200px;height:40px">next</a>
<script>setTimeout(function(){document.title="timer ran"},300)</script>"##;

    fn serve() -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 4096];
                let read = stream.read(&mut request).unwrap_or(0);
                let body = if request[..read].starts_with(b"GET /next") {
                    "<!doctype html><title>next page</title><p>next"
                } else {
                    PAGE
                };
                let length = body.len();
                crate::error_log::ignored(write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"));
            }
        });
        address
    }

    /// The published engine, end to end: `cargo test --lib published_lumen -- --ignored`.
    #[tokio::test]
    #[ignore = "downloads Lumen from GitHub"]
    async fn published_lumen_installs_and_drives_a_page() {
        let data = tempfile::tempdir().unwrap();
        crate::tools::lumen::install::tests::install_published(data.path())
            .await
            .unwrap();
        let service = LumenService::default();
        let parse = |reply: Vec<u8>| {
            let length = u32::from_le_bytes(reply[..4].try_into().unwrap()) as usize;
            let info: serde_json::Value = serde_json::from_slice(&reply[4..4 + length]).unwrap();
            (info, reply[4 + length..].to_vec())
        };
        let url = serve();
        let open = || service.open("tab".into(), url.clone(), 640, 480);
        let act = |action| service.interact("tab".into(), action);

        let (info, pixels) = parse(open().await.unwrap());
        assert_eq!(info["title"], "start");
        assert_eq!(pixels.len(), 640 * 480 * 4);
        for _ in 0..5 {
            act(LumenAction::Tick { elapsed_ms: 100 }).await.unwrap();
        }
        let (info, pixels) = parse(act(LumenAction::Tick { elapsed_ms: 100 }).await.unwrap());
        assert_eq!(info["title"], "timer ran");
        assert!(pixels.is_empty(), "an unchanged page sends no pixels");

        let (_, focused) = parse(act(LumenAction::Click { x: 20.0, y: 20.0 }).await.unwrap());
        let text = "olá".into();
        let (_, typed) = parse(act(LumenAction::Text { text }).await.unwrap());
        assert!(!typed.is_empty() && typed != focused, "typing is visible");
        let key = "Backspace".into();
        let (_, erased) = parse(act(LumenAction::Key { key }).await.unwrap());
        assert!(!erased.is_empty() && erased != typed);

        let (info, _) = parse(act(LumenAction::Click { x: 20.0, y: 60.0 }).await.unwrap());
        assert_eq!(info["title"], "next page");
        assert_eq!(info["canGoBack"], true);
        let (info, _) = parse(act(LumenAction::Back).await.unwrap());
        assert_eq!(info["title"], "start");

        service.close_all().await;
        assert!(act(LumenAction::Reload).await.is_err());
        assert_eq!(parse(open().await.unwrap()).0["title"], "start");
        service.close_all().await;

        // A program changed on disk is never started.
        let build = crate::tools::lumen::current().unwrap();
        std::fs::write(build.program(), b"changed").unwrap();
        assert!(crate::tools::lumen::check_for_test(&build).is_err());
        crate::tools::lumen::install::remove().await.unwrap();
        assert!(crate::tools::lumen::current().is_none());
    }
}
