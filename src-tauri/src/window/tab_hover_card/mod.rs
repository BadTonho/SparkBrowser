//! Hover card of a tab: a small card next to the tab under the pointer with its title, a picture of
//! the page and the memory it uses. Pages cover the browser shell, so the card is drawn by its own
//! click-through window above the browser window, like the tab drag preview.
//!
//! Pictures are taken only of pages that are on screen (a hidden page has nothing to draw). Each
//! tab keeps its latest picture in memory, so a tab in the background or asleep still shows how it
//! looked the last time it was visible. Pictures are never written to disk.
use crate::state::{browser_state::BrowserState, tab_model::webview_label_for_tab};
use crate::sync::Mutex;
use serde::Deserialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

pub(super) mod capture;
mod placement;
// On Wayland an application cannot place its own windows, so Linux draws the card inside the
// browser window instead of in a window of its own.
#[cfg_attr(target_os = "linux", path = "surface_linux.rs")]
mod surface;
pub use surface::hide as hide_surface;

/// Pictures kept at most; the least recently used ones are dropped first.
const MAX_PICTURES: usize = 40;
/// A page on screen is not pictured again sooner than this.
const RECAPTURE_AFTER: Duration = Duration::from_millis(1500);
/// A page whose picture failed (a busy page can keep the engine from answering for the whole wait)
/// is not asked again sooner than this, so each hover does not wait and log the same failure.
const RETRY_FAILED_AFTER: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct HoverCard(Mutex<CardState>);

#[derive(Default)]
struct CardState {
    revision: u64,
    card: Option<(String, Card)>,
    pictures: HashMap<String, Picture>,
    /// Tabs being pictured right now, so overlapping requests do not picture them twice.
    capturing: Vec<String>,
    /// When the latest picture of a tab failed, until one succeeds or the tab closes.
    failed: HashMap<String, Instant>,
    clock: u64,
}

impl CardState {
    /// Whether tab `id` should be pictured now: not already being pictured, without a recent
    /// picture and without a recent failure.
    fn needs_picture(&self, id: &str, now: Instant) -> bool {
        !self.capturing.iter().any(|busy| busy == id)
            && self
                .pictures
                .get(id)
                .is_none_or(|picture| now.duration_since(picture.taken) >= RECAPTURE_AFTER)
            && self
                .failed
                .get(id)
                .is_none_or(|at| now.duration_since(*at) >= RETRY_FAILED_AFTER)
    }
}

struct Picture {
    data_url: String,
    taken: Instant,
    used: u64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    tab_id: String,
    title: String,
    memory: String,
    no_preview: String,
    locale: String,
    placement: Placement,
    anchor: Anchor,
    #[serde(default)]
    theme: HashMap<String, String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Placement {
    Below,
    Right,
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct Anchor {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Anchor {
    fn is_valid(&self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

fn service(app: &AppHandle) -> tauri::State<'_, HoverCard> {
    app.state::<HoverCard>()
}

pub(super) fn paint_is_current(app: &AppHandle, revision: u64) -> bool {
    app.try_state::<HoverCard>().is_some_and(|service| {
        service
            .0
            .lock()
            .is_ok_and(|card| card.card.is_some() && card.revision == revision)
    })
}

/// Hides the card and forgets it, for example when a panel opens or a drag starts.
pub fn dismiss(app: &AppHandle) {
    if let Some(service) = app.try_state::<HoverCard>() {
        if let Ok(mut card) = service.0.lock() {
            card.card = None;
        }
    }
    hide_surface(app);
}

fn suppressed(app: &AppHandle, state: &BrowserState) -> bool {
    super::tab_drag_preview::blocked(state)
        || super::tab_drag_preview::active(app)
        || app.state::<crate::shutdown::ShutdownService>().blocked()
}

/// Tabs of `window_id` whose pages are on screen and can be pictured.
fn visible_tabs(app: &AppHandle, state: &BrowserState, window_id: &str) -> Vec<String> {
    let Ok(panes) = super::viewport::visible_bounds_in(state, window_id) else {
        return Vec::new();
    };
    if app
        .get_window(window_id)
        .is_none_or(|window| window.is_minimized().unwrap_or(true))
    {
        return Vec::new();
    }
    let tabs = state.snapshot_tabs();
    panes
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| tabs.iter().any(|tab| &tab.id == id && !tab.is_hibernated))
        .filter(|id| app.get_webview(&webview_label_for_tab(id)).is_some())
        .collect()
}

fn picture_of(app: &AppHandle, tab_id: &str) -> Option<String> {
    let service = service(app);
    let mut card = service.0.lock().ok()?;
    card.clock += 1;
    let clock = card.clock;
    let picture = card.pictures.get_mut(tab_id)?;
    picture.used = clock;
    Some(picture.data_url.clone())
}

/// Claims the tabs that need a new picture; the caller must release them with `store`.
fn claim(app: &AppHandle, ids: Vec<String>) -> Vec<String> {
    let service = service(app);
    let Ok(mut card) = service.0.lock() else {
        return Vec::new();
    };
    let now = Instant::now();
    let wanted: Vec<String> = ids
        .into_iter()
        .filter(|id| card.needs_picture(id, now))
        .collect();
    card.capturing.extend(wanted.iter().cloned());
    wanted
}

fn store(app: &AppHandle, state: &BrowserState, tab_id: &str, data_url: Option<String>) {
    let service = service(app);
    let Ok(mut card) = service.0.lock() else {
        return;
    };
    card.capturing.retain(|id| id != tab_id);
    let Some(data_url) = data_url else {
        card.failed.insert(tab_id.to_string(), Instant::now());
        return;
    };
    card.failed.remove(tab_id);
    card.clock += 1;
    let used = card.clock;
    card.pictures.insert(
        tab_id.to_string(),
        Picture {
            data_url,
            taken: Instant::now(),
            used,
        },
    );
    // Closed tabs lose their picture; past the limit, the least recently used go first.
    let open: Vec<String> = state
        .snapshot_tabs()
        .into_iter()
        .map(|tab| tab.id)
        .collect();
    card.pictures.retain(|id, _| open.contains(id));
    card.failed.retain(|id, _| open.contains(id));
    while card.pictures.len() > MAX_PICTURES {
        let Some(oldest) = card
            .pictures
            .iter()
            .min_by_key(|(_, picture)| picture.used)
            .map(|(id, _)| id.clone())
        else {
            break;
        };
        card.pictures.remove(&oldest);
    }
}

/// Pictures the pages `window_id` shows. Returns the tabs that got a new picture.
async fn capture_visible(app: &AppHandle, window_id: &str) -> Vec<String> {
    let state = app.state::<BrowserState>();
    let ids = claim(app, visible_tabs(app, &state, window_id));
    let mut updated = Vec::new();
    for id in ids {
        let label = webview_label_for_tab(&id);
        let picture = match app.get_webview(&label) {
            Some(view) => capture::thumbnail(&view).await.map_err(|error| {
                // If the tab closed, hibernated, or stopped being visible while capturing, the cancelled/timed-out screenshot is normal.
                if visible_tabs(app, &state, window_id).iter().any(|visible| visible == &id) {
                    crate::error_log::warn(&format!(
                        "tab_hover_card::capture_visible: could not take the hover picture of tab {id}: {error}"
                    ));
                }
            }),
            None => Err(()),
        };
        let ok = picture.is_ok();
        store(app, &state, &id, picture.ok());
        if ok {
            updated.push(id);
        }
    }
    updated
}

fn paint(app: &AppHandle, revision: u64) -> Result<(), String> {
    let Some((window_id, card)) = service(app)
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .card
        .clone()
    else {
        return Ok(());
    };
    let picture = picture_of(app, &card.tab_id);
    let theme: HashMap<&str, &str> = card
        .theme
        .iter()
        .filter(|(k, v)| k.starts_with("--") && k.len() <= 64 && v.len() <= 512)
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let blur_active = theme
        .get("--modal-surface-filter")
        .is_some_and(|v| v.starts_with("blur("))
        && theme
            .get("--modal-surface-blur")
            .and_then(|v| v.strip_suffix("px"))
            .and_then(|v| v.parse::<f64>().ok())
            .is_some_and(|v| v >= 1.0);
    let backdrop_tiles: Vec<serde_json::Value> = if blur_active {
        let state = app.state::<BrowserState>();
        crate::window::viewport::visible_bounds_in(&state, &window_id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(tab_id, bounds)| {
                let image = picture_of(app, &tab_id)?;
                Some(serde_json::json!({ "image": image, "bounds": bounds }))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut payload = serde_json::json!({
        "revision": revision, "locale": card.locale, "title": card.title,
        "memory": card.memory, "noPreview": card.no_preview, "picture": picture,
        "theme": theme, "backdropTiles": backdrop_tiles, "blurActive": blur_active,
    });
    surface::paint(app, &window_id, &mut payload, card.placement, card.anchor)
}

/// Shows (`card` set) or hides (`None`) the hover card of a tab of the calling window. Requests
/// carry an increasing revision so a late request can never bring back a card already hidden.
#[tauri::command]
pub async fn set_tab_hover_card(
    app: AppHandle,
    webview: tauri::Webview,
    state: tauri::State<'_, BrowserState>,
    revision: u64,
    card: Option<Card>,
) -> Result<(), String> {
    let window_id = crate::commands::access::caller_window(&webview);
    {
        let service = service(&app);
        let mut latest = service.0.lock().map_err(|e| e.to_string())?;
        if revision <= latest.revision {
            return Ok(());
        }
        latest.revision = revision;
        latest.card = None;
    }
    let Some(card) = card else {
        hide_surface(&app);
        return Ok(());
    };
    if suppressed(&app, &state) {
        hide_surface(&app);
        return Ok(());
    }
    if !card.anchor.is_valid() {
        hide_surface(&app);
        return Err("Invalid hover card anchor".into());
    }
    if !state
        .snapshot_tabs()
        .iter()
        .any(|tab| tab.id == card.tab_id)
    {
        hide_surface(&app);
        return Err(format!("Hover card tab {} not found", card.tab_id));
    }
    service(&app).0.lock().map_err(|e| e.to_string())?.card = Some((window_id.clone(), card));
    paint(&app, revision).inspect_err(|_| hide_surface(&app))?;
    // The card is already up with the last known picture; refresh it (and its blurred backdrop) if on screen.
    if !capture_visible(&app, &window_id).await.is_empty() && paint_is_current(&app, revision) {
        paint(&app, revision).inspect_err(|_| hide_surface(&app))?;
    }
    Ok(())
}

/// Takes new pictures of the pages the calling window shows, so a tab still has a recent picture
/// after the user switches away from it.
#[tauri::command]
pub async fn refresh_tab_previews(app: AppHandle, webview: tauri::Webview) -> Result<(), String> {
    let window_id = crate::commands::access::caller_window(&webview);
    capture_visible(&app, &window_id).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_picture_waits_before_it_is_asked_again_and_a_busy_one_is_not_asked_twice() {
        let start = Instant::now();
        let mut card = CardState::default();
        assert!(card.needs_picture("tab-1", start));
        card.capturing.push("tab-1".into());
        assert!(!card.needs_picture("tab-1", start));
        card.capturing.clear();
        card.failed.insert("tab-1".into(), start);
        assert!(!card.needs_picture("tab-1", start + RETRY_FAILED_AFTER / 2));
        assert!(card.needs_picture("tab-1", start + RETRY_FAILED_AFTER));
        assert!(card.needs_picture("tab-2", start));
    }

    #[test]
    fn a_recent_picture_is_kept_until_it_is_old_enough() {
        let start = Instant::now();
        let mut card = CardState::default();
        card.pictures.insert(
            "tab-1".into(),
            Picture {
                data_url: String::new(),
                taken: start,
                used: 0,
            },
        );
        assert!(!card.needs_picture("tab-1", start + RECAPTURE_AFTER / 2));
        assert!(card.needs_picture("tab-1", start + RECAPTURE_AFTER));
    }
}
