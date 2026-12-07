//! Wallpaper Engine, read from the files it leaves on disk: the Steam libraries, its `config.json`
//! (the wallpaper chosen for each monitor) and each wallpaper's `project.json`. Nothing here talks
//! to Wallpaper Engine itself, and nothing is ever written.
use super::{Kind, Note, Resolved, Source};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Wallpaper Engine's Steam app id: the Workshop keeps its wallpapers under this number.
const APP_ID: &str = "431960";
/// `project.json` files are small; anything larger is not one.
const MAX_PROJECT: u64 = 1024 * 1024;
const MAX_CONFIG: u64 = 16 * 1024 * 1024;

/// One wallpaper installed in Wallpaper Engine, as the page lists it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    /// `w:`, `m:` or `d:` (Workshop, own projects, the ones that come with it) and the folder name.
    pub id: String,
    pub title: String,
    /// `project.json`'s type, lowercase: `video`, `scene`, `web`, `application`…
    pub kind: String,
    pub folder: PathBuf,
    pub preview: Option<PathBuf>,
}

/// The Steam folders where Wallpaper Engine and the Workshop may be.
pub(super) fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    if let Some(path) = super::windows::steam_path() {
        roots.push(PathBuf::from(path));
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = dirs::home_dir() {
        for relative in [
            ".steam/steam",
            ".local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            roots.push(home.join(relative));
        }
    }
    let mut libraries = Vec::new();
    for root in roots.iter().filter(|root| root.is_dir()) {
        push_unique(&mut libraries, root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(&vdf) {
            for path in library_paths(&text) {
                push_unique(&mut libraries, path);
            }
        }
    }
    libraries
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    if !list
        .iter()
        .any(|known| std::fs::canonicalize(known).unwrap_or_else(|_| known.clone()) == key)
    {
        list.push(path);
    }
}

/// The `"path"` entries of Steam's `libraryfolders.vdf`.
pub(super) fn library_paths(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut parts = line.trim().splitn(2, char::is_whitespace);
            (parts.next()? == "\"path\"").then_some(())?;
            let value = parts.next()?.trim();
            let value = value.strip_prefix('"')?.strip_suffix('"')?;
            Some(PathBuf::from(value.replace("\\\\", "\\")))
        })
        .collect()
}

/// Wallpaper Engine's install folder, in the first library that has it.
pub(super) fn install_dir(libraries: &[PathBuf]) -> Option<PathBuf> {
    libraries
        .iter()
        .map(|library| {
            library
                .join("steamapps")
                .join("common")
                .join("wallpaper_engine")
        })
        .find(|dir| dir.join("config.json").is_file() || dir.join("projects").is_dir())
}

/// The folders whose subfolders are wallpapers, with the prefix of their ids.
fn collections(libraries: &[PathBuf]) -> Vec<(char, PathBuf)> {
    let mut found = Vec::new();
    for library in libraries {
        let workshop = library
            .join("steamapps")
            .join("workshop")
            .join("content")
            .join(APP_ID);
        if workshop.is_dir() {
            found.push(('w', workshop));
        }
    }
    if let Some(install) = install_dir(libraries) {
        found.push(('m', install.join("projects").join("myprojects")));
        found.push(('d', install.join("projects").join("defaultprojects")));
    }
    found.retain(|(_, dir)| dir.is_dir());
    found
}

/// Every installed wallpaper, sorted by title.
pub(super) fn list(libraries: &[PathBuf]) -> Vec<Item> {
    let mut items = Vec::new();
    for (prefix, dir) in collections(libraries) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let folder = entry.path();
            let Some(name) = folder.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(item) = item(&format!("{prefix}:{name}"), &folder) {
                items.push(item);
            }
        }
    }
    items.sort_by_key(|item| item.title.to_lowercase());
    items
}

/// Reads one wallpaper folder; `None` when it has no readable `project.json`.
pub(super) fn item(id: &str, folder: &Path) -> Option<Item> {
    let project = folder.join("project.json");
    if std::fs::metadata(&project).ok()?.len() > MAX_PROJECT {
        return None;
    }
    let value: Value = serde_json::from_slice(&std::fs::read(&project).ok()?).ok()?;
    let (title, kind, preview) = project_fields(&value);
    Some(Item {
        id: id.into(),
        title: title.unwrap_or_else(|| {
            folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        }),
        kind,
        preview: preview.and_then(|name| inside(folder, &name)),
        folder: folder.into(),
    })
}

/// Title, lowercase type and preview file name of a `project.json`.
pub(super) fn project_fields(value: &Value) -> (Option<String>, String, Option<String>) {
    let text = |key: &str| {
        value[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    // Old scenes say no type; the JSON file they name is the scene.
    let kind = match text("type") {
        Some(kind) => kind.to_lowercase(),
        None if super::scene::scene_file(value).is_some() => "scene".into(),
        None => String::new(),
    };
    (text("title"), kind, text("preview"))
}

/// `name` inside `folder`, only when it exists and does not leave the folder.
fn inside(folder: &Path, name: &str) -> Option<PathBuf> {
    let base = std::fs::canonicalize(folder).ok()?;
    let path = std::fs::canonicalize(folder.join(name)).ok()?;
    (path.starts_with(&base) && path.is_file()).then_some(path)
}

/// Preview files Wallpaper Engine or authors leave besides the one `project.json` names, moving
/// ones first: a scene can then show its animation instead of a still picture.
const PREVIEWS: [&str; 6] = [
    "preview.gif",
    "preview.webp",
    "preview.mp4",
    "preview.webm",
    "preview.png",
    "preview.jpg",
];

/// The best preview of a wallpaper: an animated one when there is one, otherwise the one named.
pub(super) fn best_preview(item: &Item) -> Option<PathBuf> {
    let animated = |path: &Path| {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_lowercase)
                .as_deref(),
            Some("gif" | "webp" | "mp4" | "webm")
        )
    };
    if let Some(named) = item.preview.as_deref().filter(|p| animated(p)) {
        return Some(named.to_path_buf());
    }
    PREVIEWS
        .iter()
        .filter_map(|name| inside(&item.folder, name))
        .find(|path| animated(path))
        .or_else(|| item.preview.clone())
        .or_else(|| PREVIEWS.iter().find_map(|name| inside(&item.folder, name)))
}

/// What the new tab shows for a wallpaper: the video itself, the page of a web wallpaper, or its
/// preview (animated when there is one).
pub(super) fn resolve(item: &Item, media: Option<&Path>) -> Option<Resolved> {
    let project = std::fs::read(item.folder.join("project.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or_default();
    let media = media.map(Path::to_path_buf).or_else(|| {
        project["file"]
            .as_str()
            .and_then(|f| inside(&item.folder, f))
    });
    let shown = |kind, path, note| Resolved {
        source: Source::WallpaperEngine,
        kind,
        path,
        title: Some(item.title.clone()),
        note,
        preview: item.preview.clone(),
    };
    // A video the web engine plays, whatever the project calls itself.
    if let Some(path) = media
        .clone()
        .filter(|path| Kind::of(path) == Some(Kind::Video))
    {
        return Some(shown(Kind::Video, path, None));
    }
    if item.kind == "web" {
        let entry = media
            .clone()
            .filter(|path| Kind::of(path) == Some(Kind::Web))
            .or_else(|| inside(&item.folder, "index.html"));
        // `inside` keeps it within the wallpaper's folder.
        if let Some(entry) = entry {
            return Some(shown(Kind::Web, entry, None));
        }
    }
    // A scene Spark's player can open: the page is the player, served from the scene's own address.
    if item.kind == "scene" && super::scene::playable(&item.folder) {
        return Some(Resolved {
            preview: best_preview(item).or_else(|| item.preview.clone()),
            ..shown(
                Kind::Web,
                item.folder
                    .join(super::scene::PLAYER_DIR)
                    .join("index.html"),
                None,
            )
        });
    }
    let preview = best_preview(item)?;
    let kind = Kind::of(&preview).filter(|kind| *kind != Kind::Web)?;
    Some(shown(
        kind,
        preview,
        Some(if item.kind == "scene" {
            Note::Preview
        } else {
            Note::Unsupported
        }),
    ))
}

/// The folder of the web wallpaper whose page is `entry`: the closest one with a `project.json`.
pub(super) fn web_root(entry: &Path) -> Option<PathBuf> {
    entry
        .ancestors()
        .skip(1)
        .take(8)
        .find(|dir| dir.join("project.json").is_file())
        .map(Path::to_path_buf)
}

/// The files chosen for each monitor in `config.json`, sorted by monitor name.
pub(super) fn selected(config: &Value) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let Some(users) = config.as_object() else {
        return found;
    };
    for user in users.values() {
        let Some(monitors) = user
            .pointer("/general/wallpaperconfig/selectedwallpapers")
            .and_then(Value::as_object)
        else {
            continue;
        };
        for (monitor, choice) in monitors {
            if let Some(file) = choice["file"].as_str().filter(|f| !f.is_empty()) {
                found.push((monitor.clone(), PathBuf::from(file)));
            }
        }
    }
    found.sort_by_key(|(monitor, _)| monitor_order(monitor));
    found
}

/// `Monitor2` → (0, 2): numbered monitors first, in their order; any other name after them.
fn monitor_order(name: &str) -> (u8, u32, String) {
    match name
        .strip_prefix("Monitor")
        .and_then(|n| n.parse::<u32>().ok())
    {
        Some(number) => (0, number, String::new()),
        None => (1, 0, name.into()),
    }
}

/// The file chosen for the monitor at `index`, or for the first one.
pub(super) fn chosen_for(config: &Value, index: usize) -> Option<PathBuf> {
    let selected = selected(config);
    selected
        .iter()
        .find(|(name, _)| *name == format!("Monitor{index}"))
        .or_else(|| selected.first())
        .map(|(_, path)| path.clone())
}

/// What Wallpaper Engine shows on the monitor at `index`, when it is running.
pub(super) fn current(libraries: &[PathBuf], index: usize) -> Result<Option<Resolved>, String> {
    if !running() {
        return Ok(None);
    }
    let Some(install) = install_dir(libraries) else {
        return Ok(None);
    };
    let config = install.join("config.json");
    let size = std::fs::metadata(&config)
        .map_err(|e| format!("Wallpaper Engine config {}: {e}", config.display()))?
        .len();
    if size > MAX_CONFIG {
        return Err(format!(
            "Wallpaper Engine config is too large ({size} bytes)"
        ));
    }
    let value: Value = serde_json::from_slice(
        &std::fs::read(&config).map_err(|e| format!("Wallpaper Engine config: {e}"))?,
    )
    .map_err(|e| format!("Wallpaper Engine config is not valid JSON: {e}"))?;
    let Some(file) = chosen_for(&value, index) else {
        return Ok(None);
    };
    let Some(folder) = file.parent() else {
        return Ok(None);
    };
    let Some(item) = item("", folder) else {
        return Err(format!(
            "Wallpaper Engine wallpaper without a readable project.json: {}",
            folder.display()
        ));
    };
    Ok(resolve(&item, Some(&file)))
}

/// Whether Wallpaper Engine is running. It does not run natively on Linux.
fn running() -> bool {
    #[cfg(windows)]
    {
        super::windows::process_running(&["wallpaper64.exe", "wallpaper32.exe"])
    }
    #[cfg(not(windows))]
    {
        false
    }
}
