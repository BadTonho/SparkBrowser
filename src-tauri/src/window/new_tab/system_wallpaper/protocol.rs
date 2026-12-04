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
    let spawned = std::thread::Builder::new()
        .name("spark-wallpaper-file".into())
        .spawn(move || {
            let response = crate::isolate::run(|| serve(&app, &label, &path, range.as_deref()))
                .unwrap_or_else(|| status(StatusCode::INTERNAL_SERVER_ERROR));
            responder.respond(response);
        });
    if let Err(error) = spawned {
        crate::error_log::report(
            crate::error_log::Level::Error,
            "wallpaper",
            "New tab background: a wallpaper file could not be served",
            &error.to_string(),
        );
    }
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
    let (Some(token), Some(id), None) = (parts.next(), parts.next(), parts.next()) else {
        return status(StatusCode::NOT_FOUND);
    };
    let Some(file) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| app.state::<SystemWallpaper>().file(token, id))
    else {
        return status(StatusCode::NOT_FOUND);
    };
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
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .header("X-Content-Type-Options", "nosniff");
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
        None if kind == Kind::Image && len <= WHOLE => None,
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
