pub mod crx;
pub mod crx_verify;
mod io;
pub mod manifest;
pub mod popup;
pub mod storage;
pub mod types;

#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows as platform;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux as platform;

use crate::database::extensions_repo::{self, ExtensionRecord};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri::Manager;
use types::{ExtensionAction, ExtensionDetails, ExtensionManifest};

pub(crate) fn ensure_supported() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        Err("Browser extensions are not supported on Linux yet".into())
    } else {
        Ok(())
    }
}

pub(crate) fn with_database<T>(
    app: &AppHandle,
    op: impl FnOnce(&rusqlite::Connection) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.state::<crate::state::browser_state::BrowserState>();
    let db = state
        .infrastructure()
        .db()
        .lock()
        .map_err(|e| e.to_string())?;
    op(db.as_ref().ok_or("Database is not ready")?)
}

/// Where an extension being installed comes from, which decides the name of its managed folder.
#[derive(Clone, Copy)]
enum Origin {
    /// A folder the person picked, or one already in managed storage.
    Folder,
    /// A `.zip` or `.crx` file the person picked, extracted to a temporary folder.
    Archive,
}

fn short_hash(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(seed.as_bytes())[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The managed folder of an extension. The engine derives the id of an unpacked extension from its
/// manifest `key` or, without one, from the folder path, so a stable folder keeps the same id (and
/// the extension's data) when it is installed again or updated:
/// - with a `key`: the id it gives, which is the Chrome Web Store id for store packages;
/// - a picked folder: a hash of where it was picked from;
/// - an archive: a hash of the extension name, so a newer `.zip` of it replaces the old one.
fn install_folder_name(
    origin: Origin,
    source: &Path,
    manifest: &ExtensionManifest,
    manifest_raw: &str,
) -> String {
    if let Some(id) = manifest::manifest_key_id(manifest_raw) {
        return id;
    }
    let seed = match origin {
        Origin::Folder => format!(
            "folder:{}",
            source
                .canonicalize()
                .unwrap_or_else(|_| source.to_path_buf())
                .to_string_lossy()
                .to_lowercase()
        ),
        Origin::Archive => format!("archive:{}", manifest.name),
    };
    format!("local-{}", short_hash(&seed))
}

/// Loads an unpacked extension folder, validates its manifest, copies it to persistent storage if needed,
/// registers it with the underlying browser engine, and saves it into the SQLite database.
pub async fn load_unpacked_extension(
    app: &AppHandle,
    source_dir: &Path,
) -> Result<ExtensionDetails, String> {
    install_directory(app, source_dir, Origin::Folder).await
}

async fn install_directory(
    app: &AppHandle,
    source_dir: &Path,
    origin: Origin,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let source_dir = source_dir.to_path_buf();
    let worker_app = app.clone();
    let (manifest, manifest_raw, installed_path) = io::run(move || {
        if !source_dir.exists() || !source_dir.is_dir() {
            return Err(format!(
                "Directory does not exist: {}",
                source_dir.display()
            ));
        }

        let (manifest, manifest_raw) = manifest::read_manifest_from_directory(&source_dir)?;

        let extensions_base = storage::extensions_dir(&worker_app)?;

        // Store a persistent copy in app_data_dir/extensions/<folder> BEFORE registering with the
        // browser engine, so WebView2 never points to a temporary directory that will be deleted.
        let installed_path = if source_dir.starts_with(&extensions_base) {
            source_dir.to_path_buf()
        } else {
            let folder = install_folder_name(origin, &source_dir, &manifest, &manifest_raw);
            let target = extensions_base.join(folder);
            if target.exists() {
                std::fs::remove_dir_all(&target).map_err(|e| {
                    format!("Could not replace the installed copy of the extension: {e}")
                })?;
            }
            storage::copy_dir_all(&source_dir, &target)
                .map_err(|e| format!("Could not create persistent copy of extension: {}", e))?;
            target
        };
        Ok((manifest, manifest_raw, installed_path))
    })
    .await?;

    // Register persistent directory with browser engine (WebView2 on Windows, stub/bridge on Linux)
    let engine_id = platform::add_browser_extension(app, &installed_path.to_string_lossy()).await?;
    let extension_id = if engine_id.is_empty() {
        installed_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("ext")
            .to_string()
    } else {
        engine_id
    };
    if let Some(expected) = manifest::manifest_key_id(&manifest_raw) {
        if expected != extension_id {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "The engine gave an extension an id different from its manifest key",
                &format!("{}: expected {expected}, got {extension_id}", manifest.name),
            );
        }
    }

    let path = installed_path.to_string_lossy().to_string();
    forget_replaced_ids(app, &path, &extension_id).await?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let record = ExtensionRecord {
        id: extension_id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone().unwrap_or_default(),
        path,
        enabled: true,
        manifest_json: manifest_raw,
        installed_at: now,
    };

    with_database(app, |conn| extensions_repo::save(conn, &record))?;

    to_extension_details(&installed_path, &record, &manifest)
}

/// An earlier install of the same folder under another id (the engine id changes when the manifest
/// gains a `key`) is taken out of the engine and the database, so it is not listed twice.
async fn forget_replaced_ids(app: &AppHandle, path: &str, keep_id: &str) -> Result<(), String> {
    let replaced: Vec<String> = with_database(app, extensions_repo::get_all)?
        .into_iter()
        .filter(|record| record.path == path && record.id != keep_id)
        .map(|record| record.id)
        .collect();
    for id in replaced {
        if let Err(error) = platform::remove_browser_extension(app, id.clone()).await {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "extensions",
                "An extension's earlier id could not be removed from the engine",
                &format!("{id}: {error}"),
            );
        }
        with_database(app, |conn| extensions_repo::delete(conn, &id))?;
    }
    Ok(())
}

/// Downloads and installs an extension directly from a Chrome Web Store URL or ID.
pub async fn install_from_webstore(
    app: &AppHandle,
    url_or_id: &str,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let id = crx::parse_webstore_id(url_or_id)
        .ok_or_else(|| "Invalid Chrome Web Store URL or Extension ID".to_string())?;

    let download_id = id.clone();
    let bytes = io::run(move || crx::download_webstore_crx(&download_id)).await?;

    // Extract directly into the permanent extension directory: app_data_dir/extensions/<id>
    let worker_app = app.clone();
    let dest_dir = io::run(move || {
        // Check the package before touching the installed copy, so a refused download keeps it.
        crx::verify_webstore_package(&bytes, &id)?;
        let dest_dir = storage::extensions_dir(&worker_app)?.join(&id);
        if dest_dir.exists() {
            crate::error_log::ignored(std::fs::remove_dir_all(&dest_dir));
        }
        std::fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("Failed to create extension directory: {}", e))?;
        crx::extract_crx_or_zip(&bytes, &dest_dir, Some(&id))?;
        Ok(dest_dir)
    })
    .await?;

    install_directory(app, &dest_dir, Origin::Folder).await
}

/// Installs an extension from a local `.crx` or `.zip` archive.
pub async fn install_from_archive(
    app: &AppHandle,
    archive_path: &Path,
) -> Result<ExtensionDetails, String> {
    ensure_supported()?;
    let archive_path = archive_path.to_path_buf();
    let temp_dir = io::run(move || {
        let bytes = crx::read_archive(&archive_path)?;
        let temp_dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        crx::extract_crx_or_zip(&bytes, temp_dir.path(), None)?;
        Ok(temp_dir)
    })
    .await?;

    install_directory(app, temp_dir.path(), Origin::Archive).await
}

/// Retrieves all installed extensions from the database and constructs full details.
pub fn get_installed_extensions(app: &AppHandle) -> Result<Vec<ExtensionDetails>, String> {
    ensure_supported()?;
    let records = with_database(app, extensions_repo::get_all)?;

    let mut details = Vec::new();
    for rec in records {
        let manifest =
            manifest::parse_manifest(&rec.manifest_json).unwrap_or_else(|_| ExtensionManifest {
                manifest_version: 2,
                name: rec.name.clone(),
                version: rec.version.clone(),
                description: Some(rec.description.clone()),
                permissions: Vec::new(),
                host_permissions: Vec::new(),
                action: None,
                options_page: None,
                icons: std::collections::HashMap::new(),
            });

        let path = PathBuf::from(&rec.path);
        if let Ok(item) = to_extension_details(&path, &rec, &manifest) {
            details.push(item);
        }
    }
    Ok(details)
}

/// Toggles extension enabled/disabled state.
pub async fn toggle_extension(app: &AppHandle, id: &str, enabled: bool) -> Result<(), String> {
    ensure_supported()?;
    let record =
        with_database(app, |conn| extensions_repo::get(conn, id))?.ok_or("Extension not found")?;
    platform::set_browser_extension_enabled(app, id.to_string(), enabled).await?;
    if let Err(error) = with_database(app, |conn| extensions_repo::set_enabled(conn, id, enabled)) {
        crate::error_log::ignored(
            platform::set_browser_extension_enabled(app, id.to_string(), record.enabled).await,
        );
        return Err(error);
    }
    Ok(())
}

/// Removes an extension from database, engine runtime, and disk.
pub async fn remove_extension(app: &AppHandle, id: &str) -> Result<(), String> {
    ensure_supported()?;
    let record =
        with_database(app, |conn| extensions_repo::get(conn, id))?.ok_or("Extension not found")?;
    platform::remove_browser_extension(app, id.to_string()).await?;
    let worker_app = app.clone();
    io::run(move || storage::remove_extension_dir(&worker_app, Path::new(&record.path))).await?;
    with_database(app, |conn| extensions_repo::delete(conn, id))
}

/// Retrieves action/popup info for an installed extension.
pub fn get_extension_action(app: &AppHandle, id: &str) -> Result<Option<ExtensionAction>, String> {
    let rec = with_database(app, |conn| extensions_repo::get(conn, id))?
        .ok_or_else(|| format!("Extension {} not found", id))?;

    let manifest = manifest::parse_manifest(&rec.manifest_json)?;
    Ok(manifest.action)
}

fn to_extension_details(
    dir: &Path,
    record: &ExtensionRecord,
    manifest: &ExtensionManifest,
) -> Result<ExtensionDetails, String> {
    let icon_data_url = manifest::find_best_icon_url(dir, manifest);

    // Extension pages are addressed as `chrome-extension://<id>/<page>`, where the engine gives them
    // the extension APIs; a path on disk would load without them.
    let page = |page: &String| {
        popup::page_url(&record.id, page)
            .map(|url| url.to_string())
            .ok()
    };
    let popup_url = manifest
        .action
        .as_ref()
        .and_then(|a| a.default_popup.as_ref())
        .and_then(page);
    let options_url = manifest.options_page.as_ref().and_then(page);

    let mut permissions = manifest.permissions.clone();
    permissions.extend(manifest.host_permissions.clone());

    Ok(ExtensionDetails {
        id: record.id.clone(),
        name: record.name.clone(),
        version: record.version.clone(),
        description: record.description.clone(),
        path: record.path.clone(),
        enabled: record.enabled,
        installed_at: record.installed_at,
        icon_data_url,
        popup_url,
        options_url,
        permissions,
    })
}
