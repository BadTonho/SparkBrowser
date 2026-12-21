//! `spark-wallpaper`: hands the new tab page the wallpaper files Rust found. An address is
//! `/<token of this run>/<number>`; the number names a file in `SystemWallpaper`'s table, so a page
//! can never ask for a path. Only a tab showing the new tab page is answered: a website cannot load
//! the user's wallpaper, even knowing an address.
use super::{Kind, SystemWallpaper};
use crate::state::browser_state::BrowserState;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime, UriSchemeContext, UriSchemeResponder};

pub const SCHEME: &str = "spark-wallpaper";
/// A request without a range, or with an open one, gets at most this much at a time.
const CHUNK: u64 = 4 * 1024 * 1024;
/// Pictures up to this size are answered whole.
const WHOLE: u64 = 64 * 1024 * 1024;

/// The address of file `id`, in the form the web engine of this system uses for custom protocols.
pub(super) fn url(token: &str, id: u64) -> String {
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{token}/{id}")
    } else {
        format!("{SCHEME}://localhost/{token}/{id}")
    }
}

pub fn handle<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    let label = ctx.webview_label().to_string();
    let path = request.uri().path().to_string();
    let range = request
        .headers()
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(String::from);
    static PERMITS: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> =
        std::sync::OnceLock::new();
    let semaphore = PERMITS
        .get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(8)))
        .clone();
    tauri::async_runtime::spawn(async move {
        let Ok(_permit) = semaphore.acquire_owned().await else {
            responder.respond(status(StatusCode::INTERNAL_SERVER_ERROR));
            return;
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            crate::isolate::run(|| serve(&app, &label, &path, range.as_deref()))
                .unwrap_or_else(|| status(StatusCode::INTERNAL_SERVER_ERROR))
        })
        .await;
        match result {
            Ok(response) => responder.respond(response),
            Err(error) => {
                crate::error_log::report(
                    crate::error_log::Level::Error,
                    "wallpaper",
                    "New tab background: a wallpaper file could not be served",
                    &error.to_string(),
                );
                responder.respond(status(StatusCode::INTERNAL_SERVER_ERROR));
            }
        }
    });
}

fn status(code: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = code;
    response
}

/// Whether `label` is a tab that shows the new tab page.
fn new_tab_view<R: Runtime>(app: &AppHandle<R>, label: &str) -> bool {
    app.state::<BrowserState>()
        .snapshot_tabs()
        .iter()
        .any(|tab| {
            crate::state::tab_model::webview_label_for_tab(&tab.id) == label
                && super::super::is_new_tab(&tab.url)
        })
}

fn serve<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    path: &str,
    range: Option<&str>,
) -> Response<Vec<u8>> {
    if !new_tab_view(app, label) {
        return status(StatusCode::FORBIDDEN);
    }
    let mut parts = path.trim_start_matches('/').split('/');
    let (Some(token), Some(id)) = (parts.next(), parts.next()) else {
        return status(StatusCode::NOT_FOUND);
    };
    let rest: Vec<&str> = parts.collect();
    let Some(entry) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| app.state::<SystemWallpaper>().file(token, id))
    else {
        return status(StatusCode::NOT_FOUND);
    };
    // A scene: the table holds its folder; the rest of the address names the player's files or the
    // scene's (loose, in its package or in Wallpaper Engine's assets).
    if !rest.is_empty() && entry.is_dir() && super::scene::is_scene(&entry) {
        return serve_scene(&entry, &rest);
    }
    // A web wallpaper: the table holds its folder, and the rest of the address names a file in it.
    if !rest.is_empty() {
        let Some(file) = in_folder(&entry, &rest) else {
            return status(StatusCode::NOT_FOUND);
        };
        return match read_web(&entry, &file, range) {
            Ok(response) => response,
            Err(error) => {
                crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "wallpaper",
                    "New tab background: a file of a web wallpaper could not be read",
                    &format!("{}: {error}", file.display()),
                );
                status(StatusCode::NOT_FOUND)
            }
        };
    }
    if !entry.is_file() {
        return status(StatusCode::NOT_FOUND);
    }
    let file = entry;
    match read(&file, range) {
        Ok(response) => response,
        Err(error) => {
            crate::error_log::report(
                crate::error_log::Level::Warning,
                "wallpaper",
                "New tab background: a wallpaper file could not be read",
                &format!("{}: {error}", file.display()),
            );
            status(StatusCode::NOT_FOUND)
        }
    }
}

fn read(path: &Path, range: Option<&str>) -> Result<Response<Vec<u8>>, String> {
    let (mime, kind) = mime(path).ok_or("not a picture or a video")?;
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .header("X-Content-Type-Options", "nosniff");
    read_with(path, builder, kind == Kind::Image, range)
}

/// A file for the scene player. Textures (`.tex`) go as `application/x-spark-texture`: a 4-byte
/// little-endian length, that many bytes of JSON (`meta`, `width`, `height`, `mime`), then either the
/// RGBA pixels or the picture or video file the texture carries.
pub(super) fn serve_scene(folder: &Path, rest: &[&str]) -> Response<Vec<u8>> {
    let builder = || {
        Response::builder()
            .header(header::CACHE_CONTROL, "no-cache")
            .header("X-Content-Type-Options", "nosniff")
    };
    if rest.is_empty() {
        return status(StatusCode::NOT_FOUND);
    }
    if rest[0] == super::scene::PLAYER_DIR {
        let file = (rest.len() == 2)
            .then(|| super::scene::player_file(rest[1]))
            .flatten();
        let Some((mime, text)) = file else {
            return status(StatusCode::NOT_FOUND);
        };
        return builder()
            .header(header::CONTENT_TYPE, mime)
            .body(text.as_bytes().to_vec())
            .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR));
    }
    let name = rest.join("/");
    let failed = |what: &str, error: &str| {
        crate::error_log::report(
            crate::error_log::Level::Warning,
            "wallpaper",
            what,
            &format!("{} / {name}: {error}", folder.display()),
        );
        status(StatusCode::NOT_FOUND)
    };
    let bytes = match super::scene::read(folder, rest) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return status(StatusCode::NOT_FOUND),
        Err(error) => return failed("Wallpaper Engine scene: a file could not be read", &error),
    };
    let last = rest.last().copied().unwrap_or_default();
    if !last.to_lowercase().ends_with(".tex") {
        return builder()
            .header(header::CONTENT_TYPE, web_mime(Path::new(last)).0)
            .body(bytes)
            .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR));
    }
    let texture = match super::tex::decode(&bytes) {
        Ok(texture) => texture,
        Err(error) => {
            return failed(
                "Wallpaper Engine scene: a texture could not be decoded",
                &error,
            )
        }
    };
    let (mime, payload) = match texture.body {
        super::tex::Body::Rgba(pixels) => ("rgba", pixels),
        super::tex::Body::File { mime, bytes } => (mime, bytes),
    };
    let head = serde_json::json!({
        "meta": texture.meta,
        "width": texture.width,
        "height": texture.height,
        "mime": mime,
    })
    .to_string();
    let mut body = Vec::with_capacity(4 + head.len() + payload.len());
    body.extend_from_slice(&(head.len() as u32).to_le_bytes());
    body.extend_from_slice(head.as_bytes());
    body.extend_from_slice(&payload);
    builder()
        .header(header::CONTENT_TYPE, "application/x-spark-texture")
        .body(body)
        .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
}

/// Pages larger than this are not web wallpaper pages.
const MAX_PAGE: u64 = 16 * 1024 * 1024;
/// What Wallpaper Engine gives a web wallpaper (see `we_api.js`), put at the start of its pages.
const WE_API: &str = include_str!("we_api.js");

/// `parts` of an address inside `folder`, only when they name a file that does not leave it.
pub(super) fn in_folder(folder: &Path, parts: &[&str]) -> Option<std::path::PathBuf> {
    if !folder.is_dir() || parts.len() > 32 {
        return None;
    }
    let mut path = folder.to_path_buf();
    for part in parts {
        let part = decode_segment(part)?;
        if part.is_empty() || part == "." || part == ".." || part.contains(['/', '\\', ':', '\0']) {
            return None;
        }
        path.push(part);
    }
    let base = std::fs::canonicalize(folder).ok()?;
    let path = std::fs::canonicalize(path).ok()?;
    (path.starts_with(&base) && path.is_file()).then_some(path)
}

/// A file of a web wallpaper. Its pages get Wallpaper Engine's script with the wallpaper's settings.
fn read_web(folder: &Path, path: &Path, range: Option<&str>) -> Result<Response<Vec<u8>>, String> {
    let (mime, whole) = web_mime(path);
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("X-Content-Type-Options", "nosniff");
    if mime != "text/html" {
        return read_with(path, builder, whole, range);
    }
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_PAGE {
        return Err(format!("the page is too large ({len} bytes)"));
    }
    let page = std::fs::read(path).map_err(|e| e.to_string())?;
    let body = with_we_api(&page, &properties(folder));
    builder
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, body.len())
        .body(body)
        .map_err(|e| e.to_string())
}

/// The settings of a web wallpaper as Wallpaper Engine hands them over: `{name: {value, …}}`, with
/// the defaults its `project.json` declares.
pub(super) fn properties(folder: &Path) -> serde_json::Value {
    let project = std::fs::metadata(folder.join("project.json"))
        .ok()
        .filter(|meta| meta.len() <= 1024 * 1024)
        .and_then(|_| std::fs::read(folder.join("project.json")).ok())
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    let mut found = serde_json::Map::new();
    if let Some(items) = project
        .pointer("/general/properties")
        .and_then(serde_json::Value::as_object)
    {
        for (name, property) in items {
            if property.get("value").is_some() {
                found.insert(name.clone(), property.clone());
            }
        }
    }
    serde_json::Value::Object(found)
}

/// `page` with Wallpaper Engine's script first in its `<head>` (or at its start).
pub(super) fn with_we_api(page: &[u8], properties: &serde_json::Value) -> Vec<u8> {
    // `</` inside the script would end it early.
    let json = properties.to_string().replace("</", "<\\/");
    let script = format!(
        "<script>{}</script>",
        WE_API.replace("__SPARK_WE_PROPERTIES__", &json)
    );
    let lower: Vec<u8> = page.iter().map(u8::to_ascii_lowercase).collect();
    let after = |tag: &[u8]| {
        lower
            .windows(tag.len())
            .position(|window| window == tag)
            .and_then(|start| {
                lower[start..]
                    .iter()
                    .position(|b| *b == b'>')
                    .map(|end| start + end + 1)
            })
    };
    let at = after(b"<head").or_else(|| after(b"<html")).unwrap_or(0);
    let mut body = Vec::with_capacity(page.len() + script.len());
    body.extend_from_slice(&page[..at]);
    body.extend_from_slice(script.as_bytes());
    body.extend_from_slice(&page[at..]);
    body
}

/// Content type of a file of a web wallpaper, and whether it is answered whole.
fn web_mime(path: &Path) -> (&'static str, bool) {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    match extension.as_deref() {
        Some("html" | "htm") => ("text/html", true),
        Some("js" | "mjs") => ("text/javascript", true),
        Some("css") => ("text/css", true),
        Some("json") => ("application/json", true),
        Some("svg") => ("image/svg+xml", true),
        Some("wasm") => ("application/wasm", true),
        Some("txt" | "glsl" | "frag" | "vert" | "fs" | "vs") => ("text/plain", true),
        Some("xml") => ("application/xml", true),
        Some("woff") => ("font/woff", true),
        Some("woff2") => ("font/woff2", true),
        Some("ttf") => ("font/ttf", true),
        Some("otf") => ("font/otf", true),
        Some("ico") => ("image/x-icon", true),
        Some("mp3") => ("audio/mpeg", false),
        Some("wav") => ("audio/wav", false),
        Some("m4a" | "aac") => ("audio/mp4", false),
        Some("oga" | "opus") => ("audio/ogg", false),
        Some("flac") => ("audio/flac", false),
        _ => match mime(path) {
            Some((mime, kind)) => (mime, kind == Kind::Image),
            None => ("application/octet-stream", false),
        },
    }
}

/// A segment of an address, written so that any file name survives the trip.
pub(super) fn encode_segment(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A segment of an address back to its text.
pub(super) fn decode(part: &str) -> Option<String> {
    decode_segment(part)
}

fn decode_segment(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Answers a file, a chunk at a time unless `whole` and small enough.
fn read_with(
    path: &Path,
    builder: tauri::http::response::Builder,
    whole: bool,
    range: Option<&str>,
) -> Result<Response<Vec<u8>>, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let wanted = match range {
        Some(range) => match parse_range(range, len) {
            Some(span) => Some(span),
            None => {
                return builder
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                    .body(Vec::new())
                    .map_err(|e| e.to_string())
            }
        },
        None if whole && len <= WHOLE => None,
        None if len == 0 => None,
        None => Some((0, (CHUNK.min(len)) - 1)),
    };
    let Some((start, end)) = wanted else {
        let mut body = Vec::with_capacity(len as usize);
        file.read_to_end(&mut body).map_err(|e| e.to_string())?;
        return builder
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, body.len())
            .body(body)
            .map_err(|e| e.to_string());
    };
    let mut body = vec![0; (end - start + 1) as usize];
    file.seek(SeekFrom::Start(start))
        .map_err(|e| e.to_string())?;
    file.read_exact(&mut body).map_err(|e| e.to_string())?;
    builder
        .status(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
        .header(header::CONTENT_LENGTH, body.len())
        .body(body)
        .map_err(|e| e.to_string())
}

/// The bytes asked by a `Range` header, first and last included, at most `CHUNK` of them.
pub(super) fn parse_range(header: &str, len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    // Several ranges in one request are answered with the first.
    let spec = spec.split(',').next()?.trim();
    let (first, last) = spec.split_once('-')?;
    if len == 0 {
        return None;
    }
    let (start, end) = if first.is_empty() {
        let suffix: u64 = last.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        (len.saturating_sub(suffix), len - 1)
    } else {
        let start: u64 = first.parse().ok()?;
        let end = if last.is_empty() {
            len - 1
        } else {
            last.parse::<u64>().ok()?.min(len - 1)
        };
        (start, end)
    };
    if start > end || start >= len {
        return None;
    }
    Some((start, end.min(start + CHUNK - 1)))
}

/// Content type and kind, from the extension or, without one, from the first bytes.
fn mime(path: &Path) -> Option<(&'static str, Kind)> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    Some(match extension.as_deref() {
        Some("jpg" | "jpeg") => ("image/jpeg", Kind::Image),
        Some("png") => ("image/png", Kind::Image),
        Some("gif") => ("image/gif", Kind::Image),
        Some("webp") => ("image/webp", Kind::Image),
        Some("bmp") => ("image/bmp", Kind::Image),
        Some("avif") => ("image/avif", Kind::Image),
        Some("mp4" | "m4v") => ("video/mp4", Kind::Video),
        Some("webm") => ("video/webm", Kind::Video),
        Some("ogv" | "ogg") => ("video/ogg", Kind::Video),
        Some("mov") => ("video/quicktime", Kind::Video),
        Some("mkv") => ("video/x-matroska", Kind::Video),
        None => sniff(path)?,
        Some(_) => return None,
    })
}

/// Recognizes a file without an extension by its first bytes.
pub(super) fn sniff(path: &Path) -> Option<(&'static str, Kind)> {
    let mut head = [0u8; 16];
    let read = std::fs::File::open(path).ok()?.read(&mut head).ok()?;
    sniff_bytes(&head[..read])
}

pub(super) fn sniff_bytes(head: &[u8]) -> Option<(&'static str, Kind)> {
    Some(if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("image/jpeg", Kind::Image)
    } else if head.starts_with(b"\x89PNG") {
        ("image/png", Kind::Image)
    } else if head.starts_with(b"GIF8") {
        ("image/gif", Kind::Image)
    } else if head.starts_with(b"BM") {
        ("image/bmp", Kind::Image)
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        ("image/webp", Kind::Image)
    } else {
        return None;
    })
}
