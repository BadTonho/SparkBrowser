//! The popup of an extension's toolbar action, shown the way Chrome shows it: a small borderless
//! window under the button that loads `chrome-extension://<id>/<default_popup>` in the profile of
//! the active tab, so the page has the extension APIs and the same storage as the extension running
//! there. It takes the size of its content and closes when another window takes the focus.
use super::types::ExtensionManifest;
use crate::state::browser_state::BrowserState;
use serde::Deserialize;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Url, WindowBuilder,
};

const LABEL_PREFIX: &str = "extension-popup-";
/// Each popup gets its own window label: a popup closing (its window destroyed a moment later)
/// must not collide with the next one being created.
static CURRENT: crate::sync::Mutex<String> = crate::sync::Mutex::new(String::new());
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The label of the popup that is open (or being opened), if any.
pub(super) fn current_label() -> Option<String> {
    CURRENT
        .lock()
        .ok()
        .map(|label| label.clone())
        .filter(|label| !label.is_empty())
}
/// Size used until the content is measured, in CSS pixels.
const INITIAL: (f64, f64) = (360.0, 480.0);
/// Chrome's limits for an action popup.
#[cfg_attr(not(windows), allow(dead_code))]
const MIN: (f64, f64) = (25.0, 25.0);
#[cfg_attr(not(windows), allow(dead_code))]
const MAX: (f64, f64) = (800.0, 600.0);
const GAP: f64 = 4.0;
const EDGE: f64 = 8.0;

/// The button the popup opens from, in CSS pixels of the browser window.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Anchor {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `chrome-extension://<id>/<page>` for a page path from the manifest.
pub fn page_url(id: &str, page: &str) -> Result<Url, String> {
    let page = page
        .trim()
        .trim_start_matches(['/', '\\'])
        .replace('\\', "/");
    if page.is_empty() {
        return Err("The extension page is empty".into());
    }
    let url = Url::parse(&format!("chrome-extension://{id}/{page}"))
        .map_err(|e| format!("Invalid extension page {page}: {e}"))?;
    if url.host_str() != Some(id) {
        return Err(format!("The extension page {page} leaves the extension"));
    }
    Ok(url)
}

/// Whether a popup of extension `id` may stay on `url`: its own pages only.
fn stays_in_extension(id: &str, url: &Url) -> bool {
    url.as_str() == "about:blank"
        || (url.scheme() == "chrome-extension" && url.host_str() == Some(id))
}

/// Where the popup goes, in CSS pixels of the browser window: under the button, its right edge
/// aligned with the button's, kept inside the window.
fn place(anchor: Anchor, size: (f64, f64), view: (f64, f64)) -> (f64, f64) {
    let mut left = anchor.x + anchor.width - size.0;
    let mut top = anchor.y + anchor.height + GAP;
    left = left.min(view.0 - size.0 - EDGE).max(EDGE);
    if top + size.1 > view.1 - EDGE {
        top = (view.1 - size.1 - EDGE).max(EDGE);
    }
    (left, top)
}

/// A measured content size, limited as Chrome limits popups.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn clamp_size(width: f64, height: f64) -> Option<(f64, f64)> {
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0)
        .then(|| (width.clamp(MIN.0, MAX.0), height.clamp(MIN.1, MAX.1)))
}

/// Closes the popup that is open, if any.
pub fn close(app: &AppHandle) {
    if let Some(window) = current_label().and_then(|label| app.get_window(&label)) {
        crate::error_log::ignored(window.destroy());
    }
}

fn popup_page(app: &AppHandle, id: &str) -> Result<(Url, String), String> {
    let record = super::with_database(app, |conn| crate::database::extensions_repo::get(conn, id))?
        .ok_or("Extension not found")?;
    if !record.enabled {
        return Err("The extension is turned off".into());
    }
    let manifest: ExtensionManifest = super::manifest::parse_manifest(&record.manifest_json)?;
    let popup = manifest
        .action
        .and_then(|action| action.default_popup)
        .filter(|popup| !popup.trim().is_empty())
        .ok_or("This extension has no popup")?;
    Ok((page_url(id, &popup)?, record.name))
}

/// Opens the popup of extension `id` under `anchor` in browser window `window_id`.
pub async fn open(
    app: &AppHandle,
    window_id: &str,
    id: &str,
    anchor: Anchor,
) -> Result<(), String> {
    super::ensure_supported()?;
    let (url, name) = popup_page(app, id)?;
    close(app);

    // The popup shares the profile (data folder) of the tab the person is looking at.
    let tab = app
        .state::<BrowserState>()
        .session()
        .window(window_id)
        .and_then(|window| window.active_tab_id().lock().ok().map(|id| id.clone()));
    let profile = match tab {
        Some(tab) if !tab.is_empty() => {
            crate::window::workspace_data::content_directory(app, &tab)?
        }
        _ => None,
    };

    let main = app
        .get_window(window_id)
        .ok_or("Browser window not found")?;
    let scale = main.scale_factor().map_err(|e| e.to_string())?;
    let origin = main.inner_position().map_err(|e| e.to_string())?;
    let view = main
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let view_size = (view.width, view.height);
    let (left, top) = place(anchor, INITIAL, view_size);

    let label = format!(
        "{LABEL_PREFIX}{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    if let Ok(mut current) = CURRENT.lock() {
        current.clone_from(&label);
    }
    let window = WindowBuilder::new(app, &label)
        .title(&name)
        .parent(&main)
        .map_err(|e| e.to_string())?
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false)
        .inner_size(INITIAL.0, INITIAL.1)
        .position(
            f64::from(origin.x) / scale + left,
            f64::from(origin.y) / scale + top,
        )
        .build()
        .map_err(|e| e.to_string())?;

    let extension = id.to_string();
    let links_app = app.clone();
    let links_window = window_id.to_string();
    let new_window_app = app.clone();
    let new_window_target = window_id.to_string();
    let builder = crate::window::create_webview_builder(&label, tauri::WebviewUrl::External(url))
        .on_navigation(crate::isolate::navigation(move |target| {
            if stays_in_extension(&extension, target) {
                return true;
            }
            // A link the popup follows opens as a tab, as in Chrome.
            crate::state::session_ops::tabs::open_extension_link(
                links_app.clone(),
                links_window.clone(),
                target.clone(),
            );
            false
        }))
        .on_new_window(crate::isolate::new_window(move |target, _| {
            crate::state::session_ops::tabs::open_extension_link(
                new_window_app.clone(),
                new_window_target.clone(),
                target,
            );
            tauri::webview::NewWindowResponse::Deny
        }));
    let builder = match profile {
        Some(directory) => builder.data_directory(directory),
        None => builder,
    };
    let built = window
        .add_child(
            builder,
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(INITIAL.0, INITIAL.1),
        )
        .map_err(|e| e.to_string())
        .and_then(|view| crate::security::harden(app, &view, false).map(|()| view));
    let view = match built {
        Ok(view) => view,
        Err(error) => {
            crate::error_log::ignored(window.destroy());
            return Err(error);
        }
    };

    let placement = Placement {
        anchor,
        view,
        origin: (origin.x, origin.y),
        browser: view_size,
        scale,
    };
    super::platform::show_popup(app.clone(), window, placement)
}

/// What the popup needs to move itself once it knows the size of its content.
#[derive(Clone)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Placement {
    anchor: Anchor,
    view: tauri::Webview,
    origin: (i32, i32),
    /// The browser window's page area, in CSS pixels.
    browser: (f64, f64),
    scale: f64,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Placement {
    pub(super) fn view(&self) -> &tauri::Webview {
        &self.view
    }

    /// Resizes the popup window and its page to `size` and moves it under the button again.
    pub(super) fn apply(&self, window: &tauri::Window, size: (f64, f64)) -> Result<(), String> {
        let (left, top) = place(self.anchor, size, self.browser);
        window
            .set_size(LogicalSize::new(size.0, size.1))
            .map_err(|e| e.to_string())?;
        self.view
            .set_size(LogicalSize::new(size.0, size.1))
            .map_err(|e| e.to_string())?;
        window
            .set_position(PhysicalPosition::new(
                self.origin.0 + (left * self.scale).round() as i32,
                self.origin.1 + (top * self.scale).round() as i32,
            ))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_extension_page_urls() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        assert_eq!(
            page_url(id, "/popup/index.html?from=action")
                .unwrap()
                .as_str(),
            "chrome-extension://cjpalhdlnbpafiamejdnhcphjbkeiagm/popup/index.html?from=action"
        );
        assert_eq!(
            page_url(id, "ui\\popup.html").unwrap().path(),
            "/ui/popup.html"
        );
        assert!(page_url(id, "").is_err());
        // A path never leaves the extension.
        for page in ["//evil.example/popup.html", "../../other/popup.html"] {
            assert_eq!(page_url(id, page).unwrap().host_str(), Some(id), "{page}");
        }
    }

    #[test]
    fn a_popup_only_stays_on_its_own_extension_pages() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        assert!(stays_in_extension(id, &page_url(id, "popup.html").unwrap()));
        assert!(!stays_in_extension(
            id,
            &Url::parse("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/popup.html").unwrap()
        ));
        assert!(!stays_in_extension(
            id,
            &Url::parse("https://example.com/").unwrap()
        ));
    }

    #[test]
    fn opens_under_the_button_inside_the_window() {
        let anchor = Anchor {
            x: 900.0,
            y: 8.0,
            width: 32.0,
            height: 32.0,
        };
        assert_eq!(
            place(anchor, (300.0, 400.0), (1200.0, 800.0)),
            (632.0, 44.0)
        );
        // A button near the left edge does not push the popup out of the window.
        let left = Anchor { x: 0.0, ..anchor };
        assert_eq!(place(left, (300.0, 400.0), (1200.0, 800.0)).0, EDGE);
        // A tall popup in a short window moves up to fit.
        assert_eq!(place(anchor, (300.0, 600.0), (1200.0, 500.0)).1, EDGE);
    }

    #[test]
    fn measured_sizes_are_limited_like_chrome() {
        assert_eq!(clamp_size(10.0, 2000.0), Some((25.0, 600.0)));
        assert_eq!(clamp_size(320.0, 240.0), Some((320.0, 240.0)));
        assert_eq!(clamp_size(0.0, 100.0), None);
        assert_eq!(clamp_size(f64::NAN, 100.0), None);
    }
}
