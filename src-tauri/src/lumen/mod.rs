//! Secondary experimental web engine powered by Lumen (`TonhoStudios/lumen`).
//!
//! The operating system web view stays the main engine: nothing here runs until the user opens a tab
//! in Lumen. Each open tab owns a `lumen_webview::LumenWebView`, whose page (HTML, CSS and scripts)
//! runs in a separate sandboxed process, `spark-lumen-content`. The host side (network and
//! rasterization) runs off the UI thread and never holds the service lock, preserving Rule 9.
mod action;
mod frame;
mod session;

pub use action::LumenAction;
use session::Session;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Url;

const MAX_CONCURRENT_SESSIONS: usize = 8;
const MIN_VIEWPORT_DIM: u32 = 240;
const MAX_VIEWPORT_DIM: u32 = 3840;

/// Manages the open Lumen views, keyed by tab id.
#[derive(Default)]
pub struct LumenService {
    sessions: crate::sync::Mutex<HashMap<String, Arc<Session>>>,
    helper: Option<PathBuf>,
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

/// The content executable is installed next to Spark, on Windows and Linux.
fn installed_helper() -> Result<PathBuf, String> {
    let name = format!("spark-lumen-content{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe()
        .map_err(|e| format!("lumen.helper_missing: {e}"))?
        .with_file_name(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("lumen.helper_missing: {}", path.display()))
    }
}

/// Ending the content process can take a moment, so the interface thread never does it.
fn dispose(session: Arc<Session>) {
    session.retire();
    drop(tauri::async_runtime::spawn_blocking(move || drop(session)));
}

impl LumenService {
    /// Uses a content executable from another place, for tests.
    pub fn with_helper(helper: PathBuf) -> Self {
        Self {
            helper: Some(helper),
            ..Self::default()
        }
    }

    fn get_or_create(&self, tab_id: &str) -> Result<Arc<Session>, String> {
        let helper = match &self.helper {
            Some(path) => path.clone(),
            None => installed_helper()?,
        };
        let mut evicted = None;
        let session = {
            let mut sessions = self.sessions.guard();
            if let Some(existing) = sessions.get(tab_id) {
                return Ok(Arc::clone(existing));
            }
            if sessions.len() >= MAX_CONCURRENT_SESSIONS {
                let key = sessions.keys().next().cloned();
                evicted = key.and_then(|key| sessions.remove(&key));
            }
            let session = Arc::new(Session::new(helper));
            sessions.insert(tab_id.to_string(), Arc::clone(&session));
            session
        };
        if let Some(old) = evicted {
            dispose(old);
        }
        Ok(session)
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
        let session = self.get_or_create(&tab_id)?;
        run(move || session.open(&url, width, height)).await
    }

    /// Sends input, history or elapsed time to an open Lumen view.
    pub async fn interact(&self, tab_id: String, action: LumenAction) -> Result<Vec<u8>, String> {
        let session = self.get(&tab_id)?;
        run(move || session.interact(action)).await
    }

    /// Closes the view of `tab_id` and ends its content process.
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
}
