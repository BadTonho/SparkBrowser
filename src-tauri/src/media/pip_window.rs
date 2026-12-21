//! A single, document-bound floating player. Its external WebView has no IPC grants.
use super::{current, MediaService, TabMediaState};
use crate::isolate::MainThread as _;
use crate::state::tab_model::webview_label_for_tab;
use crate::sync::Mutex;
use crate::window::webview_manager::create_internal_bridge_token;
use serde_json::json;
use std::time::{Duration, Instant};
use tauri::{
    webview::{NewWindowFeatures, NewWindowResponse},
    AppHandle, Manager, Url, WebviewWindowBuilder,
};

const DEFAULT_ASPECT_RATIO: f64 = 16.0 / 9.0;
const MIN_ASPECT_RATIO: f64 = 0.35;
const MAX_ASPECT_RATIO: f64 = 3.5;

/// Computes a safe aspect ratio (`width / height`) from the source video dimensions,
/// falling back to 16:9 when metadata is unavailable.
pub fn normalize_aspect_ratio(width: u32, height: u32) -> f64 {
    if width == 0 || height == 0 {
        return DEFAULT_ASPECT_RATIO;
    }
    let ratio = f64::from(width) / f64::from(height);
    if !ratio.is_finite() {
        return DEFAULT_ASPECT_RATIO;
    }
    ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO)
}

/// Computes initial and minimum logical window sizes that preserve `aspect_ratio`.
fn layout_for_ratio(aspect_ratio: f64) -> ((f64, f64), (f64, f64)) {
    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let initial = if ratio >= 1.0 {
        (400.0, (400.0 / ratio).round().max(158.0))
    } else {
        ((400.0 * ratio).round().max(220.0), 400.0)
    };
    let min = if ratio >= 1.0 {
        let min_w = 280.0_f64.max((158.0 * ratio).round());
        (min_w, (min_w / ratio).round().max(158.0))
    } else {
        let min_w = 220.0;
        (min_w, (min_w / ratio).round().max(220.0))
    };
    (initial, min)
}

/// Snaps a physical window size to `aspect_ratio` while respecting minimum dimensions.
fn snap_size_to_ratio(
    size: tauri::PhysicalSize<u32>,
    aspect_ratio: f64,
    min_w: u32,
    min_h: u32,
) -> tauri::PhysicalSize<u32> {
    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let mut width = size.width.max(min_w);
    let mut height = (f64::from(width) / ratio).round().max(1.0) as u32;
    if height < min_h {
        height = min_h;
        width = (f64::from(height) * ratio).round().max(f64::from(min_w)) as u32;
    }
    tauri::PhysicalSize::new(width, height)
}

/// Adjusts a Win32 `WM_SIZING` rectangle `(left, top, right, bottom)` to keep client `aspect_ratio`.
#[cfg(any(windows, test))]
fn constrain_sizing_rect(
    rect: (i32, i32, i32, i32),
    edge: u32,
    aspect_ratio: f64,
    extra_w: i32,
    extra_h: i32,
    min_w: i32,
    min_h: i32,
) -> (i32, i32, i32, i32) {
    const LEFT: u32 = 1;
    const RIGHT: u32 = 2;
    const TOP: u32 = 3;
    const TOPLEFT: u32 = 4;
    const TOPRIGHT: u32 = 5;
    const BOTTOM: u32 = 6;
    const BOTTOMLEFT: u32 = 7;
    const BOTTOMRIGHT: u32 = 8;

    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let (mut left, mut top, mut right, mut bottom) = rect;
    let raw_w = (right - left - extra_w).max(min_w);
    let raw_h = (bottom - top - extra_h).max(min_h);

    let (client_w, client_h) = if edge == TOP || edge == BOTTOM {
        let mut h = raw_h;
        let mut w = (f64::from(h) * ratio).round() as i32;
        if w < min_w {
            w = min_w;
            h = (f64::from(w) / ratio).round().max(f64::from(min_h)) as i32;
        }
        (w, h)
    } else {
        let mut w = raw_w;
        let mut h = (f64::from(w) / ratio).round() as i32;
        if h < min_h {
            h = min_h;
            w = (f64::from(h) * ratio).round().max(f64::from(min_w)) as i32;
        }
        (w, h)
    };

    let target_w = client_w + extra_w;
    let target_h = client_h + extra_h;

    match edge {
        LEFT => {
            left = right - target_w;
            bottom = top + target_h;
        }
        RIGHT => {
            right = left + target_w;
            bottom = top + target_h;
        }
        TOP => {
            top = bottom - target_h;
            right = left + target_w;
        }
        BOTTOM => {
            bottom = top + target_h;
            right = left + target_w;
        }
        TOPLEFT => {
            left = right - target_w;
            top = bottom - target_h;
        }
        TOPRIGHT => {
            right = left + target_w;
            top = bottom - target_h;
        }
        BOTTOMLEFT => {
            left = right - target_w;
            bottom = top + target_h;
        }
        BOTTOMRIGHT => {
            right = left + target_w;
            bottom = top + target_h;
        }
        _ => {
            right = left + target_w;
            bottom = top + target_h;
        }
    }
    (left, top, right, bottom)
}

#[cfg(windows)]
mod win_aspect {
    use super::constrain_sizing_rect;
    use crate::sync::Mutex;
    use std::collections::HashMap;
    use std::sync::OnceLock;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GetClientRect, GetWindowRect, SetWindowLongPtrW, GWLP_WNDPROC,
        WM_NCDESTROY, WM_SIZING, WNDPROC,
    };

    struct Hook {
        prev_proc: isize,
        ratio: f64,
        min_w: i32,
        min_h: i32,
    }

    fn hooks() -> &'static Mutex<HashMap<isize, Hook>> {
        static HOOKS: OnceLock<Mutex<HashMap<isize, Hook>>> = OnceLock::new();
        HOOKS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(super) fn install(window: &tauri::WebviewWindow, ratio: f64, min_w: f64, min_h: f64) {
        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        let hwnd = HWND(raw_hwnd.0);
        let key = hwnd.0 as isize;
        let min_phys_w = (min_w * scale).round().max(1.0) as i32;
        let min_phys_h = (min_h * scale).round().max(1.0) as i32;
        let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, wnd_proc as *const () as isize) };
        if prev == 0 {
            return;
        }
        if let Ok(mut map) = hooks().lock() {
            map.insert(
                key,
                Hook {
                    prev_proc: prev,
                    ratio,
                    min_w: min_phys_w,
                    min_h: min_phys_h,
                },
            );
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        crate::isolate::run(|| {
            let key = hwnd.0 as isize;
            let entry = hooks().lock().ok().and_then(|map| {
                map.get(&key)
                    .map(|h| (h.prev_proc, h.ratio, h.min_w, h.min_h))
            });
            let Some((prev_proc, ratio, min_w, min_h)) = entry else {
                return LRESULT(0);
            };

            if msg == WM_SIZING && lparam.0 != 0 {
                let rect = &mut *(lparam.0 as *mut RECT);
                let mut win_rect = RECT::default();
                let mut client_rect = RECT::default();
                let (extra_w, extra_h) = if GetWindowRect(hwnd, &mut win_rect).is_ok()
                    && GetClientRect(hwnd, &mut client_rect).is_ok()
                {
                    (
                        ((win_rect.right - win_rect.left) - (client_rect.right - client_rect.left))
                            .max(0),
                        ((win_rect.bottom - win_rect.top) - (client_rect.bottom - client_rect.top))
                            .max(0),
                    )
                } else {
                    (0, 0)
                };
                let (l, t, r, b) = constrain_sizing_rect(
                    (rect.left, rect.top, rect.right, rect.bottom),
                    wparam.0 as u32,
                    ratio,
                    extra_w,
                    extra_h,
                    min_w,
                    min_h,
                );
                rect.left = l;
                rect.top = t;
                rect.right = r;
                rect.bottom = b;
                return LRESULT(1);
            }

            if msg == WM_NCDESTROY {
                if let Ok(mut map) = hooks().lock() {
                    map.remove(&key);
                }
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, prev_proc);
            }

            let prev: WNDPROC = std::mem::transmute(prev_proc);
            CallWindowProcW(prev, hwnd, msg, wparam, lparam)
        })
        .unwrap_or(LRESULT(0))
    }
}

#[derive(Clone)]
struct Session {
    id: String,
    tab: String,
    token: String,
    context: String,
    document: String,
    document_key: String,
    aspect_ratio: f64,
    min_logical_size: (f64, f64),
    created: Instant,
    opened: bool,
    sequence: u64,
    acknowledged: u64,
    normal_size: Option<tauri::PhysicalSize<u32>>,
    restore_size: Option<tauri::PhysicalSize<u32>>,
}
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
fn label(id: &str) -> String {
    format!("floating-video-{id}")
}

pub fn prepare(
    tab: &str,
    token: &str,
    context: &str,
    document: &str,
    document_key: &str,
    aspect_ratio: f64,
) -> String {
    let id = create_internal_bridge_token();
    let ratio = aspect_ratio.clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
    let (_, min_logical_size) = layout_for_ratio(ratio);
    *SESSION.guard() = Some(Session {
        id: id.clone(),
        tab: tab.into(),
        token: token.into(),
        context: context.into(),
        document: document.into(),
        document_key: document_key.into(),
        aspect_ratio: ratio,
        min_logical_size,
        created: Instant::now(),
        opened: false,
        sequence: 0,
        acknowledged: 0,
        normal_size: None,
        restore_size: None,
    });
    id
}

pub fn new_window(
    app: &AppHandle,
    tab: &str,
    token: &str,
    url: &Url,
    features: NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    let session = {
        let Ok(mut state) = SESSION.lock() else {
            return NewWindowResponse::Deny;
        };
        let Some(s) = state.as_mut() else {
            return NewWindowResponse::Deny;
        };
        if s.opened
            || s.tab != tab
            || s.token != token
            || s.created.elapsed() > Duration::from_secs(5)
            || !current(app, &webview_label_for_tab(tab), token)
            || url.as_str() != format!("about:blank#spark-pip-{}", s.id)
        {
            return NewWindowResponse::Deny;
        }
        s.opened = true;
        s.clone()
    };
    let profile = match crate::window::workspace_data::content_directory(app, tab) {
        Ok(profile) => profile,
        Err(error) => {
            crate::error_log::warn(&format!("Could not resolve profile for floating video: {error}"));
            return NewWindowResponse::Deny;
        }
    };
    let a = app.clone();
    let id = session.id.clone();
    #[allow(unused_mut)]
    let mut window_builder = WebviewWindowBuilder::new(
        app,
        label(&session.id),
        tauri::WebviewUrl::External(url.clone()),
    );
    window_builder = match profile {
        crate::window::workspace_data::ContentProfile::Default => window_builder,
        crate::window::workspace_data::ContentProfile::Directory(dir) => {
            window_builder.data_directory(dir)
        }
        crate::window::workspace_data::ContentProfile::Named(id) => {
            window_builder.data_store_identifier(id)
        }
    };
    #[cfg(windows)]
    {
        window_builder = window_builder.browser_extensions_enabled(true);
    }
    let ((initial_w, initial_h), (min_w, min_h)) = layout_for_ratio(session.aspect_ratio);
    let window = window_builder
        .window_features(features)
        .title("Floating video")
        .decorations(false)
        .shadow(
            app.state::<MediaService>()
                .pip_window_shadow
                .load(std::sync::atomic::Ordering::Relaxed),
        )
        .maximizable(false)
        .inner_size(initial_w, initial_h)
        .min_inner_size(min_w, min_h)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .resizable(true)
        .on_new_window(crate::isolate::new_window(|_, _| NewWindowResponse::Deny))
        .on_navigation(crate::isolate::navigation(move |url| {
            if url.scheme() == "spark-internal" {
                navigation(&a, &id, url);
                return false;
            }
            url.as_str() == format!("about:blank#spark-pip-{id}") || url.as_str() == "about:blank"
        }))
        .build();
    match window {
        Ok(window) => {
            if let Some(view) = app.get_webview(window.label()) {
                if crate::security::harden(app, &view, true).is_err() {
                    crate::error_log::ignored(window.destroy());
                    return NewWindowResponse::Deny;
                }
            }
            #[cfg(windows)]
            win_aspect::install(&window, session.aspect_ratio, min_w, min_h);
            let normal_size = window.inner_size().ok();
            if let Ok(mut state) = SESSION.lock() {
                if let Some(s) = state.as_mut().filter(|s| s.id == session.id) {
                    s.normal_size = normal_size;
                }
            }
            let a = app.clone();
            let id = session.id;
            window.on_window_event(move |event| {
                crate::isolate::run(|| {
                    if let tauri::WindowEvent::Resized(size) = event {
                        if let Some(window) = a.get_webview_window(&label(&id)) {
                            remember_size(&window, &id, *size);
                        }
                    }
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        if let Some(window) = a.get_webview_window(&label(&id)) {
                            crate::error_log::ignored(
                                window.eval("window.__sparkPipRequestClose?.();"),
                            );
                        }
                    }
                });
            });
            NewWindowResponse::Create { window }
        }
        Err(_) => NewWindowResponse::Deny,
    }
}

/// Called only by the shell while holding the shared media operation lock.
pub async fn set_shadow(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let a = app.clone();
    app.run_on_main_thread_isolated(move || {
        crate::error_log::ignored(send.send(apply_shadow(&a, enabled)));
    })
    .map_err(|_| "media.error")?;
    receive.await.map_err(|_| "media.error")?
}

fn apply_shadow(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let session = SESSION.lock().map_err(|_| "media.error")?.clone();
    if let Some(session) = session {
        if current(app, &webview_label_for_tab(&session.tab), &session.token) {
            if let Some(window) = app.get_webview_window(&label(&session.id)) {
                let minimized = window.is_minimized().map_err(|_| "media.error")?;
                let size = if minimized {
                    session.normal_size
                } else {
                    Some(window.inner_size().map_err(|_| "media.error")?)
                };
                window.set_shadow(enabled).map_err(|_| "media.error")?;
                if let Some(size) = size {
                    if minimized {
                        if let Some(s) = SESSION
                            .lock()
                            .map_err(|_| "media.error")?
                            .as_mut()
                            .filter(|s| s.id == session.id)
                        {
                            s.restore_size = Some(size);
                        }
                    } else if window.set_size(size).is_err() {
                        let previous = app
                            .state::<MediaService>()
                            .pip_window_shadow
                            .load(std::sync::atomic::Ordering::Relaxed);
                        crate::error_log::ignored(window.set_shadow(previous));
                        crate::error_log::ignored(window.set_size(size));
                        return Err("media.error".into());
                    }
                }
            }
        }
    }
    app.state::<MediaService>()
        .pip_window_shadow
        .store(enabled, std::sync::atomic::Ordering::Relaxed);
    Ok(enabled)
}

// Windows changes the hidden frame insets with the shadow. Restore the saved
// client area after unminimizing, without activating or recreating the player.
// Also enforces the original video's aspect ratio on platforms without WM_SIZING (Linux).
fn remember_size(window: &tauri::WebviewWindow, id: &str, size: tauri::PhysicalSize<u32>) {
    if size.width == 0 || size.height == 0 || window.is_minimized().unwrap_or(true) {
        return;
    }
    let (restore, ratio, min_logical) = {
        let Ok(mut state) = SESSION.lock() else {
            return;
        };
        let Some(s) = state.as_mut().filter(|s| s.id == id) else {
            return;
        };
        let restore = s.restore_size.take();
        s.normal_size = Some(restore.unwrap_or(size));
        (restore, s.aspect_ratio, s.min_logical_size)
    };
    if let Some(size) = restore {
        crate::error_log::ignored(window.set_size(size));
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let snapped = snap_size_to_ratio(
        size,
        ratio,
        (min_logical.0 * scale).round().max(1.0) as u32,
        (min_logical.1 * scale).round().max(1.0) as u32,
    );
    if snapped.width.abs_diff(size.width) > 2 || snapped.height.abs_diff(size.height) > 2 {
        if let Ok(mut state) = SESSION.lock() {
            if let Some(s) = state.as_mut().filter(|s| s.id == id) {
                s.normal_size = Some(snapped);
            }
        }
        crate::error_log::ignored(window.set_size(snapped));
    }
}

fn emit(app: &AppHandle, id: &str, action: &str, value: Option<u16>) {
    let session = SESSION
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .filter(|s| s.id == id);
    let Some(s) = session else {
        return;
    };
    if !current(app, &webview_label_for_tab(&s.tab), &s.token) {
        return;
    }
    crate::error_log::ignored(crate::security::emit_shell_for_tab(
        app,
        &s.tab,
        "media-pip-action",
        json!({"session":s.id,"sequence":s.sequence,"tabId":s.tab,"documentKey":s.document_key,"action":action,"value":value}),
    ));
}

fn navigation(app: &AppHandle, id: &str, url: &Url) {
    if url.host_str() != Some("pip-player") {
        return;
    }
    let Some(parameters) = crate::security::bridge::query(url, &["session", "sequence", "value"])
    else {
        return;
    };
    let query = |key: &str| parameters.get(key).cloned();
    let Some(sequence) = query("sequence").and_then(|s| s.parse::<u64>().ok()) else {
        return;
    };
    let action = url.path().trim_matches('/');
    let value = query("value")
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|v| *v <= 200);
    if !matches!(
        action,
        "ready" | "volume" | "flush" | "return" | "close" | "capture-failed" | "minimize" | "drag"
    ) || ((action == "volume" || parameters.contains_key("value")) && value.is_none())
    {
        return;
    }
    {
        let Ok(mut state) = SESSION.lock() else {
            return;
        };
        let Some(s) = state.as_mut() else {
            return;
        };
        if s.id != id
            || query("session").as_deref() != Some(id)
            || sequence <= s.sequence
            || !current(app, &webview_label_for_tab(&s.tab), &s.token)
            || !app
                .state::<MediaService>()
                .tab(&s.tab)
                .frames
                .iter()
                .any(|f| {
                    f.context == s.context
                        && f.document == s.document
                        && (action == "ready" || f.pip_session.as_deref() == Some(id))
                })
        {
            return;
        }
        s.sequence = sequence;
    }
    if action == "ready" {
        if let Some(window) = app.get_webview_window(&label(id)) {
            // WebView2 attaches the supplied popup after window construction.
            // Reattach Tauri's frameless resize region above that content view.
            crate::error_log::ignored(window.set_resizable(false));
            crate::error_log::ignored(window.set_resizable(true));
            crate::error_log::ignored(window.show());
        }
        let session = SESSION.lock().ok().and_then(|s| s.clone());
        if let Some(s) = session {
            sync(app, &app.state::<MediaService>().tab(&s.tab));
        }
    } else if matches!(action, "minimize" | "drag") {
        if let Some(window) = app.get_webview_window(&label(id)) {
            if action == "minimize" {
                crate::error_log::ignored(window.minimize());
            } else {
                crate::error_log::ignored(window.start_dragging());
                crate::error_log::ignored(window.eval("window.__sparkPipDragFinished?.();"));
            }
        }
    } else {
        emit(app, id, action, value);
    }
}

pub fn sync(app: &AppHandle, tab: &TabMediaState) {
    let session = SESSION
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .filter(|s| s.tab == tab.tab_id);
    if let Some(s) = session {
        if let Some(window) = app.get_webview_window(&label(&s.id)) {
            let payload = json!({"session":s.id,"sequence":s.acknowledged,"volume":tab.applied_volume,"disabled":tab.volume_status=="unavailable","muted":tab.muted});
            crate::error_log::ignored(window.eval(format!("window.__sparkPipState?.({payload});")));
        }
    }
}

/// Unrelated iframe churn may change the aggregate volume key. The selected
/// source frame, document, generation and video session must still be identical.
pub fn matches(id: &str, tab: &str, token: &str, frames: &[super::volume::FrameMedia]) -> bool {
    SESSION.lock().is_ok_and(|state| {
        state.as_ref().is_some_and(|s| {
            s.id == id
                && s.tab == tab
                && s.token == token
                && frames.iter().any(|f| {
                    f.context == s.context
                        && f.document == s.document
                        && f.pip_session.as_deref() == Some(id)
                })
        })
    })
}

pub fn acknowledge(app: &AppHandle, id: &str, sequence: u64) {
    let tab = {
        let Ok(mut state) = SESSION.lock() else {
            return;
        };
        let Some(s) = state
            .as_mut()
            .filter(|s| s.id == id && sequence <= s.sequence)
        else {
            return;
        };
        s.acknowledged = s.acknowledged.max(sequence);
        s.tab.clone()
    };
    sync(app, &app.state::<MediaService>().tab(&tab));
}

pub fn discard(app: &AppHandle, id: &str) {
    let s = {
        let Ok(mut state) = SESSION.lock() else {
            return;
        };
        if state.as_ref().is_none_or(|s| s.id != id) {
            return;
        }
        state.take()
    };
    if let Some(s) = s {
        if let Some(window) = app.get_webview_window(&label(&s.id)) {
            crate::error_log::ignored(window.destroy());
        }
    }
}

pub fn source_removed(app: &AppHandle, tab: &str, context: Option<&str>) {
    let s = SESSION
        .lock()
        .ok()
        .and_then(|s| s.clone())
        .filter(|s| s.tab == tab && context.is_none_or(|c| c == s.context));
    if let Some(s) = s {
        discard(app, &s.id);
    }
}

pub fn owner() -> Option<(String, String, String, String, String)> {
    SESSION.lock().ok().and_then(|s| {
        s.as_ref().map(|s| {
            (
                s.id.clone(),
                s.tab.clone(),
                s.token.clone(),
                s.context.clone(),
                s.document.clone(),
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_frames_do_not_authorize_an_old_source_document() {
        let id = prepare(
            "tab",
            "generation",
            "source",
            "document",
            "aggregate-before",
            16.0 / 9.0,
        );
        let source = super::super::volume::FrameMedia {
            context: "source".into(),
            document: "document".into(),
            pip_session: Some(id.clone()),
            ..Default::default()
        };
        let other = super::super::volume::FrameMedia {
            context: "ad-frame".into(),
            document: "new-frame".into(),
            ..Default::default()
        };
        assert!(matches(&id, "tab", "generation", &[source.clone(), other]));
        assert!(!matches(
            &id,
            "other-tab",
            "generation",
            std::slice::from_ref(&source)
        ));
        assert!(!matches(
            &id,
            "tab",
            "old-generation",
            std::slice::from_ref(&source)
        ));
        assert!(!matches(
            "old-session",
            "tab",
            "generation",
            std::slice::from_ref(&source)
        ));
        assert!(!matches(
            &id,
            "tab",
            "generation",
            &[super::super::volume::FrameMedia {
                document: "new-document".into(),
                ..source.clone()
            }]
        ));
        assert!(!matches(
            &id,
            "tab",
            "generation",
            &[super::super::volume::FrameMedia {
                context: "new-context".into(),
                ..source
            }]
        ));
        *SESSION.lock().unwrap() = None;
    }

    #[test]
    fn aspect_ratio_normalization_layout_and_resize_locking_preserve_video_proportions() {
        assert!((normalize_aspect_ratio(1920, 1080) - 16.0 / 9.0).abs() < 1e-6);
        assert!((normalize_aspect_ratio(1080, 1920) - 9.0 / 16.0).abs() < 1e-6);
        assert!((normalize_aspect_ratio(0, 1080) - DEFAULT_ASPECT_RATIO).abs() < 1e-6);
        assert!((normalize_aspect_ratio(10000, 10) - MAX_ASPECT_RATIO).abs() < 1e-6);
        assert!((normalize_aspect_ratio(10, 10000) - MIN_ASPECT_RATIO).abs() < 1e-6);

        let ((w16, h16), (mw16, mh16)) = layout_for_ratio(16.0 / 9.0);
        assert_eq!((w16, h16), (400.0, 225.0));
        assert!(mw16 >= 280.0 && mh16 >= 158.0);

        let ((wp, hp), (mwp, mhp)) = layout_for_ratio(9.0 / 16.0);
        assert_eq!((wp, hp), (225.0, 400.0));
        assert!(mwp >= 220.0 && mhp >= 220.0);

        let snapped = snap_size_to_ratio(tauri::PhysicalSize::new(640, 200), 16.0 / 9.0, 280, 158);
        assert_eq!(snapped, tauri::PhysicalSize::new(640, 360));

        // Dragging right edge adjusts height to match 16:9 while keeping top/left anchored.
        let (l, t, r, b) =
            constrain_sizing_rect((100, 100, 740, 250), 2, 16.0 / 9.0, 0, 0, 280, 158);
        assert_eq!((l, t, r, b), (100, 100, 740, 460));

        // Dragging bottom edge adjusts width to match 16:9 while keeping left/top anchored.
        let (l, t, r, b) =
            constrain_sizing_rect((100, 100, 300, 460), 6, 16.0 / 9.0, 0, 0, 280, 158);
        assert_eq!((l, t, r, b), (100, 100, 740, 460));

        // Dragging top-left corner keeps bottom-right anchored.
        let (l, t, r, b) =
            constrain_sizing_rect((100, 100, 740, 500), 4, 16.0 / 9.0, 0, 0, 280, 158);
        assert_eq!((l, t, r, b), (100, 140, 740, 500));
    }
}
