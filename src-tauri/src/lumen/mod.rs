//! Secondary experimental web rendering engine powered by Lumen (`TonhoStudios/lumen`).
//!
//! Each tab opened in Lumen mode owns an isolated `lumen_engine::NavigatorSession`. All network
//! fetching, layout, scripting and CPU rasterization run off the UI thread (`spawn_blocking`) and
//! never hold the global service lock while executing, preserving Rule 9 failure isolation.
use base64::Engine as _;
use lumen_engine::{NavigatorSession, RenderOptions, RenderOutput};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::Url;

const MAX_CONCURRENT_SESSIONS: usize = 8;
const MIN_VIEWPORT_DIM: u32 = 240;
const MAX_VIEWPORT_DIM: u32 = 3840;
const MAX_WARNINGS_RETURNED: usize = 12;

/// Serialized frame + telemetry returned to the shell's `LumenViewport`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LumenFrameResponse {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub elapsed_ms: f64,
    pub dom_nodes: usize,
    pub display_items: usize,
    pub warning_count: usize,
    pub warnings: Vec<String>,
}

/// Interactive input dispatched to an active Lumen tab session.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LumenAction {
    Click { x: f32, y: f32 },
    Hover { x: f32, y: f32 },
    Scroll { delta_x: f32, delta_y: f32 },
    Resize { width: u32, height: u32 },
    Back,
    Forward,
    Reload,
}

#[derive(Default)]
struct LoadState {
    closed: bool,
    cancel: Option<Box<dyn FnOnce() + Send>>,
}

struct Session {
    engine: std::sync::Mutex<NavigatorSession>,
    load: crate::sync::Mutex<LoadState>,
}

impl Session {
    fn retire(&self) {
        let mut state = self.load.guard();
        state.closed = true;
        if let Some(cancel) = state.cancel.take() {
            cancel();
        }
    }

    fn load_page(&self, engine: &mut NavigatorSession, url: &str) -> Result<(), String> {
        // Lumen exposes the token through NavigatorSession, without re-exporting its type.
        fn fresh<T: Default>(_: T) -> T {
            T::default()
        }
        let token = fresh(engine.active_cancellation_token());
        let stop = Clone::clone(&token);
        {
            let mut state = self.load.guard();
            if state.closed {
                return Err("lumen.session_missing".into());
            }
            state.cancel = Some(Box::new(move || stop.cancel()));
        }
        let result = engine
            .load_url_with_cancel(url, &token)
            .map(|_| ())
            .map_err(|e| format!("lumen.load_failed: {e}"));
        self.load.guard().cancel = None;
        result
    }
}

/// Manages active `NavigatorSession` instances keyed by tab id.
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

fn build_response(session: &NavigatorSession, output: &RenderOutput) -> LumenFrameResponse {
    let warning_count = output.warnings.len();
    let warnings = output
        .warnings
        .iter()
        .take(MAX_WARNINGS_RETURNED)
        .map(|w| w.to_string())
        .collect();
    LumenFrameResponse {
        url: session.current_label().to_string(),
        width: output.framebuffer.width,
        height: output.framebuffer.height,
        png_base64: base64::engine::general_purpose::STANDARD.encode(&output.png_data),
        can_go_back: session.back_len() > 0,
        can_go_forward: session.forward_len() > 0,
        elapsed_ms: output.metrics.elapsed_micros as f64 / 1000.0,
        dom_nodes: output.metrics.dom_nodes,
        display_items: output.metrics.display_items,
        warning_count,
        warnings,
    }
}

impl LumenService {
    fn get_or_create(&self, tab_id: &str, width: u32, height: u32) -> Result<Arc<Session>, String> {
        let mut guard = self.sessions.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = guard.get(tab_id) {
            return Ok(Arc::clone(existing));
        }
        if guard.len() >= MAX_CONCURRENT_SESSIONS {
            if let Some(evict_key) = guard.keys().next().cloned() {
                if let Some(old) = guard.remove(&evict_key) {
                    old.retire();
                }
            }
        }
        let (w, h) = clamp_dimensions(width, height);
        let mut options = RenderOptions {
            width: w,
            height: h,
            ..RenderOptions::default()
        };
        // Desktop browser budgets for heavy modern web applications (YouTube, SPA shells, etc.).
        options.limits.max_css_bytes = options.limits.max_css_bytes.max(8 * 1024 * 1024);
        options.limits.max_css_rules = options.limits.max_css_rules.max(32_768);
        options.limits.max_declarations_per_rule =
            options.limits.max_declarations_per_rule.max(512);
        options.limits.max_http_body_bytes =
            options.limits.max_http_body_bytes.max(16 * 1024 * 1024);
        options.limits.max_script_bytes = options.limits.max_script_bytes.max(32 * 1024 * 1024);
        options.limits.max_script_steps = options.limits.max_script_steps.max(500_000);
        options.limits.max_script_heap_bytes =
            options.limits.max_script_heap_bytes.max(32 * 1024 * 1024);
        options.limits.max_external_scripts = options.limits.max_external_scripts.max(64);
        options.limits.max_web_fonts = options.limits.max_web_fonts.max(64);
        options.limits.max_keyframes_rules = options.limits.max_keyframes_rules.max(1024);
        options.limits.max_subresources_per_document =
            options.limits.max_subresources_per_document.max(128);
        let session = Arc::new(Session {
            engine: std::sync::Mutex::new(NavigatorSession::new(options)),
            load: Default::default(),
        });
        guard.insert(tab_id.to_string(), Arc::clone(&session));
        Ok(session)
    }

    fn get(&self, tab_id: &str) -> Result<Arc<Session>, String> {
        self.sessions
            .lock()
            .map_err(|e| e.to_string())?
            .get(tab_id)
            .cloned()
            .ok_or_else(|| "lumen.session_missing".into())
    }

    /// Opens or navigates a tab's Lumen session to `url` off the UI thread.
    pub async fn open(
        &self,
        tab_id: String,
        url: String,
        width: u32,
        height: u32,
    ) -> Result<LumenFrameResponse, String> {
        let valid_url = validate_url(&url)?;
        let (w, h) = clamp_dimensions(width, height);
        let session = self.get_or_create(&tab_id, w, h)?;
        tauri::async_runtime::spawn_blocking(move || {
            let mut guard = session
                .engine
                .lock()
                .map_err(|_| "lumen.session_poisoned".to_string())?;
            if guard.last_output().is_some() {
                crate::error_log::ignored(guard.resize(w, h));
            }
            session.load_page(&mut guard, &valid_url)?;
            if guard
                .last_output()
                .is_some_and(|out| out.framebuffer.width != w || out.framebuffer.height != h)
            {
                crate::error_log::ignored(guard.resize(w, h));
            }
            let output = guard
                .last_output()
                .ok_or_else(|| "lumen.no_frame".to_string())?;
            Ok(build_response(&guard, output))
        })
        .await
        .map_err(|e| format!("lumen.worker_failed: {e}"))?
    }

    /// Dispatches an interactive event (click, hover, scroll, resize, history, reload) to Lumen.
    pub async fn interact(
        &self,
        tab_id: String,
        action: LumenAction,
    ) -> Result<LumenFrameResponse, String> {
        let session = self.get(&tab_id)?;
        tauri::async_runtime::spawn_blocking(move || {
            let mut guard = session
                .engine
                .lock()
                .map_err(|_| "lumen.session_poisoned".to_string())?;
            if session.load.guard().closed {
                return Err("lumen.session_missing".into());
            }
            match action {
                LumenAction::Click { x, y } => {
                    guard
                        .handle_click(x, y)
                        .map_err(|e| format!("lumen.interact_failed: {e}"))?;
                }
                LumenAction::Hover { x, y } => {
                    let _ = guard.handle_pointer_move(x, y);
                }
                LumenAction::Scroll { delta_x, delta_y } => {
                    guard
                        .scroll_by(delta_x, delta_y)
                        .map_err(|e| format!("lumen.interact_failed: {e}"))?;
                }
                LumenAction::Resize { width, height } => {
                    let (w, h) = clamp_dimensions(width, height);
                    guard
                        .resize(w, h)
                        .map_err(|e| format!("lumen.interact_failed: {e}"))?;
                }
                LumenAction::Back => {
                    guard
                        .back()
                        .map_err(|e| format!("lumen.interact_failed: {e}"))?;
                }
                LumenAction::Forward => {
                    guard
                        .forward()
                        .map_err(|e| format!("lumen.interact_failed: {e}"))?;
                }
                LumenAction::Reload => {
                    let current = guard.current_label().to_string();
                    session.load_page(&mut guard, &validate_url(&current)?)?;
                }
            }
            let output = guard
                .last_output()
                .cloned()
                .ok_or_else(|| "lumen.no_frame".to_string())?;
            Ok(build_response(&guard, &output))
        })
        .await
        .map_err(|e| format!("lumen.worker_failed: {e}"))?
    }

    /// Releases the Lumen session for `tab_id` and frees its memory.
    pub fn close(&self, tab_id: &str) {
        let removed = self.sessions.guard().remove(tab_id);
        if let Some(session) = removed {
            session.retire();
        }
    }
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
    fn close_cancels_without_waiting_for_the_engine() {
        let service = LumenService::default();
        let session = service.get_or_create("busy", 640, 480).unwrap();
        let guard = session.engine.lock().unwrap();
        let token = guard.active_cancellation_token();
        let stop = token.clone();
        session.load.guard().cancel = Some(Box::new(move || stop.cancel()));
        service.close("busy");
        assert!(token.is_cancelled());
        assert!(service.get("busy").is_err());
        assert!(service.get_or_create("next", 640, 480).is_ok());
    }

    #[test]
    fn dimensions_are_clamped_and_sessions_render_and_close_cleanly() {
        assert_eq!(
            clamp_dimensions(50, 99999),
            (MIN_VIEWPORT_DIM, MAX_VIEWPORT_DIM)
        );
        let service = LumenService::default();
        let session = service.get_or_create("tab-1", 640, 480).unwrap();
        {
            let mut guard = session.engine.lock().unwrap();
            let output = guard
                .load_html_with_images(
                    "<!doctype html><html><body><h1>Hello Lumen</h1></body></html>",
                    HashMap::new(),
                )
                .unwrap()
                .clone();
            let frame = build_response(&guard, &output);
            assert_eq!(frame.width, 640);
            assert_eq!(frame.height, 480);
            assert!(!frame.png_base64.is_empty());
            assert!(frame.dom_nodes > 0);
        }
        service.close("tab-1");
        assert!(service.get("tab-1").is_err());
    }
}
