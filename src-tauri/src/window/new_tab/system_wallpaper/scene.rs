//! Wallpaper Engine scenes, played by Spark's own scene player in the new tab.
//!
//! A scene is a folder with a `project.json`, a `scene.pkg` and sometimes loose files. Its parts name
//! files by paths such as `materials/sky.tex` or `shaders/effects/waterwaves.frag`, which Wallpaper
//! Engine looks for in the folder, then in the package, then in its own `assets` folder; this does the
//! same. The player (`scene_player/`) is served from the scene's own address, under
//! `__spark_scene/`, so it reads the scene's files from its own origin.
use crate::sync::Mutex;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

/// The folder the player's files are served from, inside a scene's address.
pub(super) const PLAYER_DIR: &str = "__spark_scene";
/// Packages with more entries than this are not scene packages.
const MAX_ENTRIES: u32 = 65_536;
/// Files larger than this are not read from a package.
const MAX_FILE: u64 = 512 * 1024 * 1024;

/// The player's own files: name, content type, text.
const PLAYER: [(&str, &str, &str); 11] = [
    (
        "index.html",
        "text/html",
        include_str!("scene_player/index.html"),
    ),
    (
        "files.js",
        "text/javascript",
        include_str!("scene_player/files.js"),
    ),
    (
        "shaders.js",
        "text/javascript",
        include_str!("scene_player/shaders.js"),
    ),
    (
        "render.js",
        "text/javascript",
        include_str!("scene_player/render.js"),
    ),
    (
        "particles.js",
        "text/javascript",
        include_str!("scene_player/particles.js"),
    ),
    (
        "scripts.js",
        "text/javascript",
        include_str!("scene_player/scripts.js"),
    ),
    (
        "timeline.js",
        "text/javascript",
        include_str!("scene_player/timeline.js"),
    ),
    (
        "text.js",
        "text/javascript",
        include_str!("scene_player/text.js"),
    ),
    (
        "models.js",
        "text/javascript",
        include_str!("scene_player/models.js"),
    ),
    (
        "physics.js",
        "text/javascript",
        include_str!("scene_player/physics.js"),
    ),
    (
        "player.js",
        "text/javascript",
        include_str!("scene_player/player.js"),
    ),
];

/// A player file by name: its content type and text.
pub(super) fn player_file(name: &str) -> Option<(&'static str, &'static str)> {
    PLAYER
        .iter()
        .find(|(file, _, _)| *file == name)
        .map(|(_, mime, text)| (*mime, *text))
}

/// The scene file a project names (`scene.json` for most), when the project is a scene.
pub(super) fn scene_file(project: &serde_json::Value) -> Option<String> {
    let kind = project["type"].as_str().map(str::to_lowercase);
    let file = project["file"].as_str()?.trim();
    // Old scenes say no type; their file is the scene's JSON.
    let scene = match kind.as_deref() {
        Some("scene") => true,
        None | Some("") => file.to_lowercase().ends_with(".json"),
        _ => false,
    };
    (scene && !file.is_empty()).then(|| file.to_string())
}

/// Whether `folder` holds a scene.
pub(super) fn is_scene(folder: &Path) -> bool {
    read_project(folder).as_ref().and_then(scene_file).is_some()
}

fn read_project(folder: &Path) -> Option<serde_json::Value> {
    let path = folder.join("project.json");
    if std::fs::metadata(&path).ok()?.len() > 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Whether the scene's own file can be found (loose or in its package), so the player has something
/// to play.
pub(super) fn playable(folder: &Path) -> bool {
    let Some(file) = read_project(folder).as_ref().and_then(scene_file) else {
        return false;
    };
    let parts: Vec<&str> = file.split('/').collect();
    super::protocol::in_folder(folder, &parts).is_some()
        || package(folder).is_some_and(|package| package.entries.contains_key(&file))
}

/// A package's index: where its files start, and each file's offset and length from there.
pub(super) type Index = (u64, HashMap<String, (u64, u64)>);

struct Package {
    path: PathBuf,
    stamp: Option<(u64, Option<SystemTime>)>,
    /// Data offset of the first file.
    base: u64,
    entries: HashMap<String, (u64, u64)>,
}

fn packages() -> &'static Mutex<HashMap<PathBuf, Arc<Package>>> {
    static PACKAGES: OnceLock<Mutex<HashMap<PathBuf, Arc<Package>>>> = OnceLock::new();
    PACKAGES.get_or_init(Default::default)
}

/// The index of the folder's `scene.pkg`, read once while the file stays the same.
fn package(folder: &Path) -> Option<Arc<Package>> {
    let path = folder.join("scene.pkg");
    let stamp = std::fs::metadata(&path)
        .ok()
        .map(|meta| (meta.len(), meta.modified().ok()))?;
    if let Some(known) = crate::error_log::lock(packages()).get(&path) {
        if known.stamp == Some(stamp) {
            return Some(known.clone());
        }
    }
    let package = match read_index(&path) {
        Ok((base, entries)) => Arc::new(Package {
            path: path.clone(),
            stamp: Some(stamp),
            base,
            entries,
        }),
        Err(error) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "wallpaper",
                "Wallpaper Engine scene: its package could not be read",
                &format!("{}: {error}", path.display()),
            );
            return None;
        }
    };
    let mut known = crate::error_log::lock(packages());
    // A handful of scenes are played at a time; an old index is simply read again.
    if known.len() > 32 {
        known.clear();
    }
    known.insert(path, package.clone());
    Some(package)
}

/// The index of a package: `PKGV00nn`, the file count, then each file's name, offset and length.
pub(super) fn read_index(path: &Path) -> Result<Index, String> {
    let mut file = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
    let len = file.get_ref().metadata().map_err(|e| e.to_string())?.len();
    parse_index(&mut file, len)
}

pub(super) fn parse_index<R: Read + Seek>(file: &mut R, len: u64) -> Result<Index, String> {
    fn number<R: Read>(file: &mut R) -> Result<u32, String> {
        let mut bytes = [0u8; 4];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(u32::from_le_bytes(bytes))
    }
    fn text<R: Read>(file: &mut R) -> Result<String, String> {
        let size = number(file)?;
        if size > 4096 {
            return Err(format!("a name of {size} bytes"));
        }
        let mut bytes = vec![0u8; size as usize];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|_| "a name that is not text".to_string())
    }
    let version = text(file)?;
    if !version.starts_with("PKGV") {
        return Err(format!("not a scene package ({version:?})"));
    }
    let count = number(file)?;
    if count > MAX_ENTRIES {
        return Err(format!("the package says it has {count} files"));
    }
    let mut entries = HashMap::with_capacity(count as usize);
    for _ in 0..count {
        let name = text(file)?;
        let offset = u64::from(number(file)?);
        let size = u64::from(number(file)?);
        entries.insert(name.replace('\\', "/"), (offset, size));
    }
    let base = file.stream_position().map_err(|e| e.to_string())?;
    if entries
        .values()
        .any(|(offset, size)| base + offset + size > len)
    {
        return Err("a file lies past the end of the package".into());
    }
    Ok((base, entries))
}

/// Wallpaper Engine's own `assets` folder (shaders, effects, materials the scenes use).
fn assets() -> Option<PathBuf> {
    static ASSETS: OnceLock<Option<PathBuf>> = OnceLock::new();
    ASSETS
        .get_or_init(|| {
            super::engine::install_dir(&super::engine::steam_roots())
                .map(|dir| dir.join("assets"))
                .filter(|dir| dir.is_dir())
        })
        .clone()
}

/// The bytes of `parts` for the scene in `folder`: a loose file of the folder, a file of its
/// package, or a file of Wallpaper Engine's assets, in that order.
pub(super) fn read(folder: &Path, parts: &[&str]) -> Result<Option<Vec<u8>>, String> {
    if let Some(path) = super::protocol::in_folder(folder, parts) {
        return limited(&path).map(Some);
    }
    let mut name = String::new();
    for part in parts {
        let part = super::protocol::decode(part).ok_or("an address part that is not text")?;
        if part.is_empty() || part == "." || part == ".." || part.contains(['\\', ':', '\0']) {
            return Ok(None);
        }
        if !name.is_empty() {
            name.push('/');
        }
        name.push_str(&part);
    }
    if let Some(package) = package(folder) {
        if let Some((offset, size)) = package.entries.get(&name) {
            if *size > MAX_FILE {
                return Err(format!("{name} is {size} bytes"));
            }
            let mut file = std::fs::File::open(&package.path).map_err(|e| e.to_string())?;
            file.seek(SeekFrom::Start(package.base + offset))
                .map_err(|e| e.to_string())?;
            let mut bytes = vec![0u8; *size as usize];
            file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
            return Ok(Some(bytes));
        }
    }
    if let Some(path) = assets().and_then(|dir| super::protocol::in_folder(&dir, parts)) {
        return limited(&path).map(Some);
    }
    Ok(None)
}

fn limited(path: &Path) -> Result<Vec<u8>, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_FILE {
        return Err(format!("{} is {len} bytes", path.display()));
    }
    std::fs::read(path).map_err(|e| e.to_string())
}
