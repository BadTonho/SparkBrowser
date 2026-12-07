//! The new tab's background can follow the desktop: what Wallpaper Engine shows when it runs, the
//! system wallpaper otherwise, or one wallpaper installed in Wallpaper Engine chosen from a list.
//!
//! The page never names a file. Rust finds the files, and lists them in a table of its own; the page
//! gets addresses of the `spark-wallpaper` protocol (see `protocol`) that only open those files, and
//! only for the new tab page.
mod engine;
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
pub(crate) mod protocol;
mod scene;
#[cfg(test)]
mod tests;
mod tex;
#[cfg(windows)]
mod windows;

use super::audio::Consumer;
use crate::state::browser_state::BrowserState;
use crate::sync::Mutex;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};

/// How often a followed wallpaper is checked for a change.
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// Files the protocol remembers; the oldest are forgotten past this.
const MAX_FILES: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Image,
    Video,
    /// A Wallpaper Engine web wallpaper: a page and the files of its folder.
    Web,
}
impl Kind {
    /// What a file is, from its extension, or from its first bytes when it has none (Windows keeps
    /// slideshow and Spotlight pictures as `TranscodedWallpaper`).
    pub(super) fn of(path: &Path) -> Option<Kind> {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase);
        match extension.as_deref() {
            Some("jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "avif") => Some(Kind::Image),
            // MOV and MKV play when they hold what the web engine decodes (H.264, VP8/9, AV1).
            Some("mp4" | "m4v" | "webm" | "ogv" | "ogg" | "mov" | "mkv") => Some(Kind::Video),
            Some("html" | "htm") => Some(Kind::Web),
            None => protocol::sniff(path).map(|(_, kind)| kind),
            Some(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Source {
    WallpaperEngine,
    System,
}

/// Why the page shows something other than the wallpaper itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Note {
    /// A Wallpaper Engine scene: only its preview picture can be shown.
    Preview,
    /// A type Spark does not play yet (web, application): its preview picture is shown.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Resolved {
    pub source: Source,
    pub kind: Kind,
    pub path: PathBuf,
    pub title: Option<String>,
    pub note: Option<Note>,
    /// The wallpaper's preview picture, for the settings panel when the page itself is shown.
    pub preview: Option<PathBuf>,
}

#[derive(Clone, PartialEq)]
struct Fingerprint {
    status: String,
    resolved: Option<Resolved>,
    stamp: Option<(u64, Option<SystemTime>)>,
}

struct Follower {
    consumer: Consumer,
    last: Option<Fingerprint>,
}

#[derive(Default)]
struct Followers {
    items: HashMap<String, Follower>,
    watching: bool,
    last_error: String,
}

#[derive(Default)]
struct Files {
    next: u64,
    by_id: BTreeMap<u64, PathBuf>,
    by_key: HashMap<String, u64>,
}

#[derive(Default)]
pub struct SystemWallpaper {
    token: OnceLock<String>,
    files: Mutex<Files>,
    followers: Mutex<Followers>,
}
impl SystemWallpaper {
    fn token(&self) -> &str {
        self.token
            .get_or_init(crate::window::internal_overlays::create_internal_bridge_token)
    }

    /// The address that opens `path` for the new tab page. A changed file gets a new address, so
    /// the page never keeps an old copy.
    fn address(&self, path: &Path) -> String {
        let stamp = stamp(path);
        let key = format!("{}|{stamp:?}", path.display());
        let mut files = crate::error_log::lock(&self.files);
        let id = match files.by_key.get(&key) {
            Some(id) => *id,
            None => {
                files.next += 1;
                let id = files.next;
                files.by_key.insert(key, id);
                files.by_id.insert(id, path.into());
                while files.by_id.len() > MAX_FILES {
                    if let Some((old, _)) = files.by_id.pop_first() {
                        files.by_key.retain(|_, id| *id != old);
                    }
                }
                id
            }
        };
        drop(files);
        protocol::url(self.token(), id)
    }

    /// The address of a web wallpaper's page. Its folder is what the table remembers, so the page
    /// can load the files beside it (and nothing outside it).
    fn web_address(&self, entry: &Path) -> Option<String> {
        let folder = engine::web_root(entry).or_else(|| entry.parent().map(Path::to_path_buf))?;
        let relative = entry.strip_prefix(&folder).ok()?;
        let mut address = self.address(&folder);
        for part in relative.components() {
            address.push('/');
            address.push_str(&protocol::encode_segment(part.as_os_str().to_str()?));
        }
        Some(address)
    }

    /// The file behind an address, when the token is this run's.
    pub(super) fn file(&self, token: &str, id: u64) -> Option<PathBuf> {
        if token != self.token() {
            return None;
        }
        crate::error_log::lock(&self.files).by_id.get(&id).cloned()
    }
}

fn stamp(path: &Path) -> Option<(u64, Option<SystemTime>)> {
    std::fs::metadata(path)
        .ok()
        .map(|meta| (meta.len(), meta.modified().ok()))
}

/// The page's view of a wallpaper.
fn payload(app: &AppHandle, status: &str, resolved: Option<&Resolved>) -> Value {
    let service = app.state::<SystemWallpaper>();
    json!({
        "status": status,
        "wallpaper": resolved.map(|r| json!({
            "media_type": r.kind,
            "url": if r.kind == Kind::Web { service.web_address(&r.path) } else { Some(service.address(&r.path)) },
            "preview": r.preview.as_deref().filter(|_| r.kind == Kind::Web).map(|p| service.address(p)),
            "source": r.source,
            "title": r.title,
            "note": r.note,
        })),
    })
}

/// Which of the computer's monitors shows the window, counted as the system lists them.
fn monitor_index(app: &AppHandle, window_id: &str) -> usize {
    let Some(window) = app.get_window(window_id) else {
        return 0;
    };
    let (Ok(Some(current)), Ok(all)) = (window.current_monitor(), window.available_monitors())
    else {
        return 0;
    };
    all.iter()
        .position(|monitor| {
            monitor.name() == current.name() && monitor.position() == current.position()
        })
        .unwrap_or(0)
}

/// The OS wallpaper of the monitor at `index`.
fn system(index: usize) -> Result<Option<Resolved>, String> {
    #[cfg(windows)]
    let path = windows::wallpaper(index)?;
    #[cfg(target_os = "linux")]
    let path = linux::wallpaper(index)?;
    #[cfg(not(any(windows, target_os = "linux")))]
    let path: Option<PathBuf> = {
        let _ = index;
        None
    };
    Ok(path.filter(|path| path.is_file()).and_then(|path| {
        Some(Resolved {
            source: Source::System,
            kind: Kind::of(&path).filter(|kind| *kind != Kind::Web)?,
            path,
            title: None,
            note: None,
            preview: None,
        })
    }))
}

/// What the desktop under `window_id` shows: Wallpaper Engine first, then the system wallpaper.
fn desktop(app: &AppHandle, window_id: &str) -> Fingerprint {
    let index = monitor_index(app, window_id);
    let mut problems = Vec::new();
    match engine::current(&engine::steam_roots(), index) {
        Ok(Some(resolved)) => return fingerprint("ok", Some(resolved)),
        Ok(None) => {}
        Err(error) => problems.push(error),
    }
    let found = system(index);
    let result = match found {
        Ok(Some(resolved)) => fingerprint("ok", Some(resolved)),
        Ok(None) => fingerprint("none", None),
        #[cfg(target_os = "linux")]
        Err(error) if error == linux::UNSUPPORTED => fingerprint(linux::UNSUPPORTED, None),
        Err(error) => {
            problems.push(error);
            fingerprint("error", None)
        }
    };
    if !problems.is_empty() {
        log_once(app, &problems.join("; "));
    }
    result
}

fn fingerprint(status: &str, resolved: Option<Resolved>) -> Fingerprint {
    Fingerprint {
        status: status.into(),
        stamp: resolved.as_ref().and_then(|r| stamp(&r.path)),
        resolved,
    }
}

/// The same failure every few seconds is written to the log once.
fn log_once(app: &AppHandle, error: &str) {
    let service = app.state::<SystemWallpaper>();
    let mut followers = crate::error_log::lock(&service.followers);
    if followers.last_error == error {
        return;
    }
    followers.last_error = error.into();
    drop(followers);
    crate::error_log::report(
        crate::error_log::Level::Warning,
        "wallpaper",
        "New tab background: the desktop wallpaper could not be read",
        error,
    );
}

fn window_of(app: &AppHandle, tab_id: &str) -> Option<String> {
    app.state::<BrowserState>()
        .snapshot_tabs()
        .into_iter()
        .find(|tab| tab.id == tab_id)
        .map(|tab| tab.window_id)
}

/// Starts following the desktop for one new tab page and answers with what it shows now.
pub(crate) fn follow(app: &AppHandle, consumer: Consumer) -> Value {
    let window = window_of(app, &consumer.id).unwrap_or_default();
    let now = desktop(app, &window);
    let answer = payload(app, &now.status, now.resolved.as_ref());
    let service = app.state::<SystemWallpaper>();
    let mut followers = crate::error_log::lock(&service.followers);
    followers.items.insert(
        consumer.label.clone(),
        Follower {
            consumer,
            last: Some(now),
        },
    );
    if !followers.watching {
        followers.watching = true;
        let app = app.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("spark-wallpaper-watch".into())
            .spawn(move || watch(app))
        {
            followers.watching = false;
            drop(followers);
            crate::error_log::report(
                crate::error_log::Level::Error,
                "wallpaper",
                "New tab background: the wallpaper watcher could not start",
                &error.to_string(),
            );
        }
    }
    answer
}

pub(crate) fn unfollow(app: &AppHandle, label: &str) {
    let service = app.state::<SystemWallpaper>();
    crate::error_log::lock(&service.followers)
        .items
        .remove(label);
}

fn watch(app: AppHandle) {
    loop {
        std::thread::sleep(CHECK_EVERY);
        let service = app.state::<SystemWallpaper>();
        let followers: Vec<(String, Consumer, Option<Fingerprint>)> = {
            let mut state = crate::error_log::lock(&service.followers);
            if state.items.is_empty() {
                state.watching = false;
                return;
            }
            state
                .items
                .iter()
                .map(|(label, f)| (label.clone(), f.consumer.clone(), f.last.clone()))
                .collect()
        };
        let mut by_window: HashMap<String, Fingerprint> = HashMap::new();
        for (label, consumer, last) in followers {
            if !consumer.current(&app) {
                unfollow(&app, &label);
                continue;
            }
            // Hidden pages are brought up to date when they are shown again.
            if !consumer.visible(&app) {
                continue;
            }
            let Some(window) = window_of(&app, &consumer.id) else {
                continue;
            };
            let now = by_window
                .entry(window.clone())
                .or_insert_with(|| {
                    crate::isolate::run(|| desktop(&app, &window))
                        .unwrap_or_else(|| fingerprint("error", None))
                })
                .clone();
            if last.as_ref() == Some(&now) {
                continue;
            }
            let message = payload(&app, &now.status, now.resolved.as_ref());
            if let Some(follower) = crate::error_log::lock(&service.followers)
                .items
                .get_mut(&label)
            {
                follower.last = Some(now);
            }
            if let Some(view) = app.get_webview(&label) {
                crate::error_log::ignored(view.eval(format!(
                    "window.__sparkSystemWallpaper?.({},{});",
                    serde_json::to_string(&consumer.document).unwrap_or_default(),
                    message
                )));
            }
        }
    }
}

/// The wallpapers installed in Wallpaper Engine.
pub(crate) fn list(app: &AppHandle) -> Value {
    let libraries = engine::steam_roots();
    let installed = engine::install_dir(&libraries).is_some();
    let service = app.state::<SystemWallpaper>();
    let items: Vec<Value> = engine::list(&libraries)
        .into_iter()
        .map(|item| {
            json!({
                "id": item.id,
                "title": item.title,
                "kind": item.kind,
                "supported": matches!(item.kind.as_str(), "video" | "scene" | "web"),
                // Scenes Spark's scene player cannot open (no scene file to be found) show their preview.
                "previewOnly": item.kind == "scene" && !scene::playable(&item.folder),
                "preview": item.preview.as_deref().map(|path| service.address(path)),
            })
        })
        .collect();
    json!({ "installed": installed || !items.is_empty(), "items": items })
}

/// One installed Wallpaper Engine wallpaper, by the id `list` gave it.
pub(crate) fn select(app: &AppHandle, id: &str) -> Value {
    let item = engine::list(&engine::steam_roots())
        .into_iter()
        .find(|item| item.id == id);
    match item.as_ref().and_then(|item| engine::resolve(item, None)) {
        Some(resolved) => payload(app, "ok", Some(&resolved)),
        None => payload(app, "not_found", None),
    }
}

/// Whether `id` can be an id that `list` gives: a prefix and a folder name, nothing that leaves it.
pub(crate) fn valid_id(id: &str) -> bool {
    let Some((prefix, name)) = id.split_once(':') else {
        return false;
    };
    matches!(prefix, "w" | "m" | "d")
        && !name.is_empty()
        && name.len() <= 128
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
}
