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

mod geometry;
pub use geometry::normalize_aspect_ratio;
use geometry::*;
#[cfg(windows)]
mod win_aspect;

/// True when `tab_id` is currently feeding the active custom floating video window.
pub fn is_source_tab(tab_id: &str) -> bool {
    SESSION
        .lock()
        .is_ok_and(|state| state.as_ref().is_some_and(|s| s.opened && s.tab == tab_id))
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
            crate::error_log::warn(&format!(
                "Could not resolve profile for floating video: {error}"
            ));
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
        .filter(|v| {
            if action == "aspect" {
                (350..=3500).contains(v)
            } else {
                *v <= 200
            }
        });
    if !matches!(
        action,
        "ready"
            | "volume"
            | "flush"
            | "return"
            | "close"
            | "capture-failed"
            | "minimize"
            | "drag"
            | "aspect"
    ) || ((action == "volume" || action == "aspect" || parameters.contains_key("value"))
        && value.is_none())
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
        let session = SESSION.lock().ok().and_then(|s| s.clone());
        if let Some(window) = app.get_webview_window(&label(id)) {
            // WebView2 attaches the supplied popup after window construction.
            // Reattach Tauri's frameless resize region above that content view.
            crate::error_log::ignored(window.set_resizable(false));
            crate::error_log::ignored(window.set_resizable(true));
            if let Some(s) = &session {
                place_near_source_window(app, &window, &s.tab);
            }
            #[cfg(windows)]
            win_aspect::update(&window, None, None);
            crate::error_log::ignored(window.show());
        }
        if let Some(s) = session {
            // Keep the source tab at normal priority so WebView2 does not throttle captureStream FPS.
            crate::error_log::ignored(crate::resources::memory_level::set_tab_level(
                app, &s.tab, false,
            ));
            sync(app, &app.state::<MediaService>().tab(&s.tab));
        }
    } else if action == "aspect" {
        if let Some(raw) = value {
            let ratio = (f64::from(raw) / 1000.0).clamp(MIN_ASPECT_RATIO, MAX_ASPECT_RATIO);
            let (_, min_logical) = layout_for_ratio(ratio);
            if let Ok(mut state) = SESSION.lock() {
                if let Some(s) = state.as_mut().filter(|s| s.id == id) {
                    s.aspect_ratio = ratio;
                    s.min_logical_size = min_logical;
                }
            }
            if let Some(window) = app.get_webview_window(&label(id)) {
                #[cfg(windows)]
                win_aspect::update(&window, Some(ratio), Some(min_logical));
                crate::error_log::ignored(
                    window
                        .set_min_size(Some(tauri::LogicalSize::new(min_logical.0, min_logical.1))),
                );
                if !window.is_minimized().unwrap_or(false) {
                    if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
                        let snapped = snap_size_to_ratio(
                            size,
                            ratio,
                            (min_logical.0 * scale).round().max(1.0) as u32,
                            (min_logical.1 * scale).round().max(1.0) as u32,
                        );
                        if snapped != size {
                            crate::error_log::ignored(window.set_size(snapped));
                        }
                    }
                }
            }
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
        if let Some(browser) = app.try_state::<crate::state::browser_state::BrowserState>() {
            if !browser.is_active_tab(&s.tab) {
                crate::error_log::ignored(crate::resources::memory_level::set_tab_level(
                    app, &s.tab, true,
                ));
                crate::resources::memory_level::schedule_suspend_tab(app, &s.tab);
            }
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

    #[test]
    fn initial_position_anchors_to_source_window_and_clamps_to_its_monitor() {
        // Browser window on a second monitor to the right (x = 1920..3840).
        assert_eq!(
            initial_position_in_window(
                (2000, 100),
                (1200, 800),
                (1920, 0),
                (1920, 1040),
                (400, 225),
                24,
            ),
            (2776, 651)
        );
        // Browser window partially off the right/bottom edge of a left monitor (-1920..0):
        // clamped inside that monitor's work area.
        assert_eq!(
            initial_position_in_window(
                (-600, 700),
                (1200, 800),
                (-1920, 0),
                (1920, 1040),
                (400, 225),
                24,
            ),
            (-424, 791)
        );
    }
}
