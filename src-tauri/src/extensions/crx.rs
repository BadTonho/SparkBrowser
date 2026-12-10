use flate2::read::DeflateDecoder;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 2048;

fn read_bounded(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Extension archive exceeds the size limit".into());
    }
    Ok(bytes)
}

pub fn read_archive(path: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| format!("Failed to read archive: {e}"))?;
    read_bounded(file, MAX_ARCHIVE_BYTES)
}

fn decompress_entry(
    data: &[u8],
    method: u16,
    declared: usize,
    total: &mut u64,
) -> Result<Vec<u8>, String> {
    if declared as u64 > MAX_ENTRY_BYTES {
        return Err("Extension entry exceeds the size limit".into());
    }
    let limit = MAX_ENTRY_BYTES.min(MAX_EXTRACTED_BYTES.saturating_sub(*total));
    let result = match method {
        0 => read_bounded(data, limit)?,
        8 => read_bounded(DeflateDecoder::new(data), limit)?,
        _ => return Err(format!("Unsupported compression method in ZIP: {method}")),
    };
    if result.len() != declared {
        return Err("Extension entry size does not match its header".into());
    }
    *total += result.len() as u64;
    Ok(result)
}

fn percent_decode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(h1), Some(h2)) = (h1, h2) {
                if let Ok(byte) = u8::from_str_radix(&format!("{h1}{h2}"), 16) {
                    result.push(byte as char);
                    continue;
                }
                result.push('%');
                result.push(h1);
                result.push(h2);
                continue;
            }
        }
        result.push(c);
    }
    result
}

/// Extracts a 32-character Chrome extension ID from a URL, download query string, or raw ID string.
pub fn parse_webstore_id(input: &str) -> Option<String> {
    let clean = input.trim();
    // Check if entire input is already a 32-char ID [a-p]{32}
    if clean.len() == 32 && clean.chars().all(|c| ('a'..='p').contains(&c)) {
        return Some(clean.to_string());
    }

    let decoded = if clean.contains('%') {
        percent_decode(clean)
    } else {
        clean.to_string()
    };

    // Match segment in URL (e.g. /detail/<name>/<id> or /detail/<id> or x=id%3D<id>)
    for text in [&decoded, &clean.to_string()] {
        for part in text.split(['/', '?', '&', '=', '%', '#']) {
            let candidate = part.trim();
            if candidate.len() == 32 && candidate.chars().all(|c| ('a'..='p').contains(&c)) {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

/// Whether `page` is a page of the Chrome Web Store.
fn is_store_page(page: &url::Url) -> bool {
    page.scheme() == "https"
        && match page.host_str() {
            Some("chromewebstore.google.com") => true,
            Some("chrome.google.com") => page.path().starts_with("/webstore"),
            _ => false,
        }
}

/// The store extension a download asks for when it is the Chrome Web Store's "Add to Chrome": a
/// request to the store's update service (`https://clients2.google.com/service/update2/crx`) made
/// by a page of the store. Any other download, `.crx` files from other sites included, gives
/// `None` and stays an ordinary download.
pub fn store_request(download: &url::Url, page: Option<&url::Url>) -> Option<String> {
    if download.scheme() != "https"
        || download.host_str() != Some("clients2.google.com")
        || download.path() != "/service/update2/crx"
        || !page.is_some_and(is_store_page)
    {
        return None;
    }
    // `x=id%3D<id>%26uc`, decoded by the query parser to `id=<id>&uc`.
    download
        .query_pairs()
        .filter(|(name, _)| name == "x")
        .find_map(|(_, value)| {
            value
                .split('&')
                .find_map(|part| part.strip_prefix("id="))
                .filter(|id| id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)))
                .map(str::to_string)
        })
}

/// Used when the engine version cannot be read.
const FALLBACK_ENGINE_VERSION: &str = "130.0.0.0";

/// The Chromium version of the engine (the WebView2 runtime), such as `158.0.4370.45`.
pub fn engine_version() -> Option<String> {
    static VERSION: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    VERSION
        .get_or_init(|| {
            #[cfg(windows)]
            match tauri::webview_version() {
                Ok(version) => return Some(version),
                Err(error) => crate::error_log::report(
                    crate::error_log::Level::Warning,
                    "extensions",
                    "The WebView2 version could not be read; the store is asked for older packages",
                    &error.to_string(),
                ),
            }
            None
        })
        .clone()
}

/// The numeric parts of a dotted version (`"120.0.6099"` → `[120, 0, 6099]`); `None` if not numeric.
fn version_parts(version: &str) -> Option<Vec<u64>> {
    version
        .trim()
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

/// Whether dotted version `version` is at least `minimum`, comparing part by part.
pub fn version_at_least(version: &str, minimum: &str) -> Option<bool> {
    let (mut version, mut minimum) = (version_parts(version)?, version_parts(minimum)?);
    let len = version.len().max(minimum.len());
    version.resize(len, 0);
    minimum.resize(len, 0);
    Some(version >= minimum)
}

/// Refuses an extension whose `minimum_chrome_version` is newer than the engine, with a message
/// saying what to update, instead of letting it fail inside the engine.
pub fn check_minimum_version(minimum: Option<&str>, engine: Option<&str>) -> Result<(), String> {
    let (Some(minimum), Some(engine)) = (minimum, engine) else {
        return Ok(());
    };
    match version_at_least(engine, minimum) {
        Some(false) => Err(format!(
            "This extension needs Chromium {minimum} or newer, and the Microsoft Edge WebView2 Runtime Spark runs on is {engine}. Update the WebView2 Runtime and try again."
        )),
        _ => Ok(()),
    }
}

/// Downloads a CRX package from Google's official update server for a given extension ID, asking
/// for the newest package that supports the engine's Chromium version.
pub fn download_webstore_crx(extension_id: &str) -> Result<Vec<u8>, String> {
    let engine = engine_version().unwrap_or_else(|| FALLBACK_ENGINE_VERSION.into());
    let major = engine.split('.').next().unwrap_or("130");
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={engine}&acceptformat=crx3&x=id%3D{extension_id}%26uc"
    );

    let client = crate::network::http::blocking_client()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .user_agent(format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36"))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let response = client
        .get(&url)
        .send()
        .map_err(|e| format!("Failed to download extension: {}", e))?;

    if !response.status().is_success() {
        return Err(format!(
            "Download failed with HTTP status {}",
            response.status()
        ));
    }

    read_bounded(response, MAX_ARCHIVE_BYTES)
}

/// Checks a package downloaded from the store: a signed CRX3 of exactly that extension, signed by
/// the store as well, as Chromium requires of packages installed from it.
pub fn verify_webstore_package(bytes: &[u8], id: &str) -> Result<(), String> {
    if !super::crx_verify::is_crx(bytes) {
        return Err("The Chrome Web Store did not send a signed extension package".into());
    }
    if !super::crx_verify::verify(bytes, Some(id))?.store_signed {
        return Err("The extension package is not signed by the Chrome Web Store".into());
    }
    Ok(())
}

/// Extracts a `.crx` or standard `.zip` archive into target_dir.
///
/// A CRX package must be a CRX3 whose signatures hold and whose id matches its developer key (see
/// `crx_verify`); with `expected_id` it must also be that extension. A plain ZIP carries no signature
/// and is accepted only where `expected_id` is `None` (a file the person picked, like an unpacked
/// folder).
///
/// The developer key of a CRX is written into the extracted `manifest.json` as `key`, so the engine
/// gives the extension the id of its package (see `manifest::insert_key`). Returns that id for a CRX.
pub fn extract_crx_or_zip(
    bytes: &[u8],
    target_dir: &Path,
    expected_id: Option<&str>,
) -> Result<Option<String>, String> {
    if bytes.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err("Extension archive exceeds the size limit".into());
    }
    let (zip_bytes, signed) = if super::crx_verify::is_crx(bytes) {
        let verified = super::crx_verify::verify(bytes, expected_id)?;
        (verified.archive, Some((verified.id, verified.public_key)))
    } else if expected_id.is_some() {
        return Err("The Chrome Web Store did not send a signed extension package".into());
    } else if bytes.starts_with(b"PK\x03\x04") {
        (bytes, None)
    } else {
        return Err("Unrecognized file format: neither CRX nor ZIP".into());
    };
    if !target_dir.exists() {
        fs::create_dir_all(target_dir).map_err(|e| e.to_string())?;
    }

    extract_zip_stream(zip_bytes, target_dir)?;
    match signed {
        Some((id, public_key)) => {
            super::manifest::insert_key(target_dir, public_key)?;
            Ok(Some(id))
        }
        None => Ok(None),
    }
}

fn extract_zip_stream(bytes: &[u8], target_dir: &Path) -> Result<(), String> {
    // Try to extract using the ZIP Central Directory (EOCD).
    // The Central Directory contains authoritative compressed_size, uncompressed_size,
    // and offsets even when streaming data descriptors (flags bit 3) are used in CRX archives.
    let mut eocd_offset = None;
    if bytes.len() >= 22 {
        let max_search = bytes.len().saturating_sub(65535 + 22);
        for i in (max_search..=bytes.len() - 22).rev() {
            if &bytes[i..i + 4] == b"PK\x05\x06" {
                eocd_offset = Some(i);
                break;
            }
        }
    }

    if let Some(eocd) = eocd_offset {
        let cd_size = u32::from_le_bytes([
            bytes[eocd + 12],
            bytes[eocd + 13],
            bytes[eocd + 14],
            bytes[eocd + 15],
        ]) as usize;
        let cd_offset = u32::from_le_bytes([
            bytes[eocd + 16],
            bytes[eocd + 17],
            bytes[eocd + 18],
            bytes[eocd + 19],
        ]) as usize;

        if cd_offset + cd_size <= bytes.len() {
            return extract_from_central_directory(bytes, cd_offset, cd_size, target_dir);
        }
    }

    // Fallback: sequential local headers (for simple archives without EOCD)
    extract_local_headers_fallback(bytes, target_dir)
}

fn extract_from_central_directory(
    bytes: &[u8],
    cd_offset: usize,
    cd_size: usize,
    target_dir: &Path,
) -> Result<(), String> {
    let mut cursor = cd_offset;
    let cd_end = cd_offset + cd_size;
    let mut total = 0;
    let mut entries = 0;

    while cursor + 46 <= cd_end {
        entries += 1;
        if entries > MAX_ENTRIES {
            return Err("Extension archive has too many entries".into());
        }
        if &bytes[cursor..cursor + 4] != b"PK\x01\x02" {
            break;
        }

        let compression_method = u16::from_le_bytes([bytes[cursor + 10], bytes[cursor + 11]]);
        let compressed_size = u32::from_le_bytes([
            bytes[cursor + 20],
            bytes[cursor + 21],
            bytes[cursor + 22],
            bytes[cursor + 23],
        ]) as usize;
        let uncompressed_size = u32::from_le_bytes([
            bytes[cursor + 24],
            bytes[cursor + 25],
            bytes[cursor + 26],
            bytes[cursor + 27],
        ]) as usize;
        let fn_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[cursor + 30], bytes[cursor + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[cursor + 32], bytes[cursor + 33]]) as usize;
        let local_offset = u32::from_le_bytes([
            bytes[cursor + 42],
            bytes[cursor + 43],
            bytes[cursor + 44],
            bytes[cursor + 45],
        ]) as usize;

        let name_start = cursor + 46;
        let name_end = name_start + fn_len;
        if name_end > cd_end {
            return Err("ZIP filename in central directory truncated".into());
        }

        let raw_name = String::from_utf8_lossy(&bytes[name_start..name_end]).to_string();
        cursor = name_end + extra_len + comment_len;

        if local_offset + 30 > bytes.len() {
            return Err("ZIP local header offset out of bounds".into());
        }
        if &bytes[local_offset..local_offset + 4] != b"PK\x03\x04" {
            return Err("Invalid ZIP local header signature".into());
        }

        let local_fn_len =
            u16::from_le_bytes([bytes[local_offset + 26], bytes[local_offset + 27]]) as usize;
        let local_extra_len =
            u16::from_le_bytes([bytes[local_offset + 28], bytes[local_offset + 29]]) as usize;

        let data_start = local_offset + 30 + local_fn_len + local_extra_len;
        let data_end = data_start + compressed_size;
        if data_end > bytes.len() {
            return Err("ZIP entry data out of bounds".into());
        }

        let entry_data = &bytes[data_start..data_end];
        let safe_name = raw_name.replace('\\', "/");
        let out_path = safe_path(target_dir, &safe_name)?;
        if safe_name.ends_with('/') {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let decompressed = decompress_entry(
                entry_data,
                compression_method,
                uncompressed_size,
                &mut total,
            )?;

            fs::write(&out_path, decompressed).map_err(|e| e.to_string())?;
        }
    }

    Ok(())
}

fn extract_local_headers_fallback(bytes: &[u8], target_dir: &Path) -> Result<(), String> {
    let mut cursor = 0;
    let mut total = 0;
    let mut entries = 0;
    while cursor + 30 <= bytes.len() {
        // Local file header signature 0x04034b50
        if &bytes[cursor..cursor + 4] != b"PK\x03\x04" {
            // Reached Central Directory or end of entries
            break;
        }
        entries += 1;
        if entries > MAX_ENTRIES {
            return Err("Extension archive has too many entries".into());
        }

        let compression_method = u16::from_le_bytes([bytes[cursor + 8], bytes[cursor + 9]]);
        let compressed_size = u32::from_le_bytes([
            bytes[cursor + 18],
            bytes[cursor + 19],
            bytes[cursor + 20],
            bytes[cursor + 21],
        ]) as usize;
        let uncompressed_size = u32::from_le_bytes([
            bytes[cursor + 22],
            bytes[cursor + 23],
            bytes[cursor + 24],
            bytes[cursor + 25],
        ]) as usize;
        let fn_len = u16::from_le_bytes([bytes[cursor + 26], bytes[cursor + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;

        let name_start = cursor + 30;
        let name_end = name_start + fn_len;
        if name_end > bytes.len() {
            return Err("ZIP filename truncated".into());
        }

        let raw_name = String::from_utf8_lossy(&bytes[name_start..name_end]).to_string();
        let data_start = name_end + extra_len;
        let data_end = data_start + compressed_size;

        if data_end > bytes.len() {
            return Err("ZIP entry data truncated".into());
        }

        let entry_data = &bytes[data_start..data_end];

        // Sanitize path against directory traversal
        let safe_name = raw_name.replace('\\', "/");
        let out_path = safe_path(target_dir, &safe_name)?;

        if safe_name.ends_with('/') {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let decompressed = decompress_entry(
                entry_data,
                compression_method,
                uncompressed_size,
                &mut total,
            )?;

            fs::write(&out_path, decompressed).map_err(|e| e.to_string())?;
        }

        cursor = data_end;
    }

    Ok(())
}

/// Where entry `rel` of an archive goes inside `base`. Names that leave the folder (an absolute
/// path, a drive, or a `..` part) refuse the whole archive, as Chromium does; `..` inside a file
/// name, such as `jquery..min.js`, is an ordinary name.
fn safe_path(base: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.starts_with('/') || rel.contains(':') {
        return Err(format!("Invalid extension archive path: {rel}"));
    }
    let mut path = base.to_path_buf();
    for part in rel.split('/') {
        match part {
            "" | "." => continue,
            ".." => return Err(format!("Invalid extension archive path: {rel}")),
            _ => path.push(part),
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_add_to_chrome_on_a_store_page_is_taken() {
        let parse = |text: &str| url::Url::parse(text).unwrap();
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        let store_download = parse(&format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=158.0&acceptformat=crx3&x=id%3D{id}%26uc"
        ));
        let store_page = parse(&format!(
            "https://chromewebstore.google.com/detail/ublock-origin/{id}"
        ));
        let old_store = parse(&format!("https://chrome.google.com/webstore/detail/x/{id}"));
        assert_eq!(
            store_request(&store_download, Some(&store_page)).as_deref(),
            Some(id)
        );
        assert_eq!(
            store_request(&store_download, Some(&old_store)).as_deref(),
            Some(id)
        );
        // Another site, even one sending the very same request, is not taken.
        let other = parse("https://evil.example/page");
        assert_eq!(store_request(&store_download, Some(&other)), None);
        assert_eq!(store_request(&store_download, None), None);
        assert_eq!(
            store_request(
                &store_download,
                Some(&parse("https://chrome.google.com/search"))
            ),
            None
        );
        // A `.crx` named after an id, or the store address hidden in another URL, is not taken.
        for download in [
            format!("https://evil.example/{id}.crx"),
            format!("https://evil.example/?u=clients2.google.com/service/update2/crx&x=id%3D{id}"),
            format!("http://clients2.google.com/service/update2/crx?x=id%3D{id}%26uc"),
            "https://clients2.google.com/service/update2/crx?x=id%3Dnot-an-id%26uc".to_string(),
        ] {
            assert_eq!(
                store_request(&parse(&download), Some(&store_page)),
                None,
                "{download}"
            );
        }
    }

    #[test]
    fn the_question_names_the_extension_and_its_access() {
        let access: Vec<String> = (0..22).map(|i| format!("perm{i}")).collect();
        let (title, body, add) = super::super::install_question("Tool", &access, "pt-BR");
        assert_eq!(title, "Adicionar \"Tool\"?");
        assert!(body.contains("• perm0") && body.contains("• perm19") && !body.contains("perm20"));
        assert!(body.contains("e mais 2"));
        assert_eq!(add, "Adicionar extensão");
        let (_, body, _) = super::super::install_question("Tool", &[], "en");
        assert!(!body.contains("access"));
    }

    #[test]
    fn rejects_oversized_and_misrepresented_entries() {
        use flate2::{write::DeflateEncoder, Compression};
        use std::io::Write;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&vec![b'a'; 1024 * 1024]).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut total = MAX_EXTRACTED_BYTES - 1024;
        assert!(decompress_entry(&compressed, 8, 1024 * 1024, &mut total).is_err());
        assert!(decompress_entry(&compressed, 8, 1, &mut 0).is_err());
        assert!(decompress_entry(&[], 0, MAX_ENTRY_BYTES as usize + 1, &mut 0).is_err());
        assert!(safe_path(Path::new("base"), "C:/escape").is_err());
        assert!(safe_path(Path::new("base"), "/escape").is_err());
        // A `..` part leaves the folder; `..` inside a name does not.
        assert!(safe_path(Path::new("base"), "../escape.js").is_err());
        assert!(safe_path(Path::new("base"), "lib/../../escape.js").is_err());
        assert_eq!(
            safe_path(Path::new("base"), "lib/jquery..min.js").unwrap(),
            Path::new("base").join("lib").join("jquery..min.js")
        );
        assert_eq!(
            safe_path(Path::new("base"), "./a//b..c/").unwrap(),
            Path::new("base").join("a").join("b..c")
        );
    }

    #[test]
    fn extensions_newer_than_the_engine_are_refused_with_a_reason() {
        assert_eq!(version_at_least("158.0.4370.45", "120"), Some(true));
        assert_eq!(
            version_at_least("158.0.4370.45", "158.0.4370.45"),
            Some(true)
        );
        assert_eq!(version_at_least("158.0.4370.45", "158.0.4371"), Some(false));
        assert_eq!(version_at_least("158", "not a version"), None);
        assert!(check_minimum_version(Some("120"), Some("158.0.4370.45")).is_ok());
        let refused = check_minimum_version(Some("200.1"), Some("158.0.4370.45")).unwrap_err();
        assert!(refused.contains("200.1") && refused.contains("158.0.4370.45"));
        // Without a minimum, an unreadable minimum or an unknown engine, nothing is refused.
        assert!(check_minimum_version(None, Some("158")).is_ok());
        assert!(check_minimum_version(Some("x"), Some("158")).is_ok());
        assert!(check_minimum_version(Some("200"), None).is_ok());
    }

    #[test]
    fn parses_webstore_ids_correctly() {
        let id = "cjpalhdlnbpafiamejdnhcphjbkeiagm";
        assert_eq!(parse_webstore_id(id), Some(id.to_string()));

        let url = "https://chromewebstore.google.com/detail/ublock-origin/cjpalhdlnbpafiamejdnhcphjbkeiagm";
        assert_eq!(parse_webstore_id(url), Some(id.to_string()));

        let legacy_url = "https://chrome.google.com/webstore/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh?hl=en";
        assert_eq!(
            parse_webstore_id(legacy_url),
            Some("eimadpbcbfnmbkopoojfekhnkhdbieeh".to_string())
        );

        let download_url = "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x86-64&os_arch=x86-64&nacl_arch=x86-64&prod=chromecrx&prodchannel=&prodversion=130.0&lang=pt-BR&acceptformat=crx2,crx3&x=id%3Dcjpalhdlnbpafiamejdnhcphjbkeiagm%26installsource%3Dondemand%26uc";
        assert_eq!(
            parse_webstore_id(download_url),
            Some("cjpalhdlnbpafiamejdnhcphjbkeiagm".to_string())
        );

        assert_eq!(parse_webstore_id("https://google.com"), None);
    }

    #[test]
    fn extracts_zip_with_central_directory() {
        use flate2::write::DeflateEncoder;
        use flate2::Compression;
        use std::io::Write;

        let content = b"# MIT License\nCopyright (c) 2026 Test\n";
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(content).unwrap();
        let compressed = encoder.finish().unwrap();

        let filename = b"LICENSE.md";
        let mut zip = Vec::new();

        // Local header (simulating streaming with size = 0 in local header)
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&[20, 0]); // version needed
        zip.extend_from_slice(&[8, 0]); // flags: bit 3 set
        zip.extend_from_slice(&[8, 0]); // compression method: 8 (deflate)
        zip.extend_from_slice(&[0, 0, 0, 0]); // mod time/date
        zip.extend_from_slice(&[0, 0, 0, 0]); // crc32 (zero in local header)
        zip.extend_from_slice(&[0, 0, 0, 0]); // compressed size (zero in local header)
        zip.extend_from_slice(&[0, 0, 0, 0]); // uncompressed size (zero in local header)
        zip.extend_from_slice(&(filename.len() as u16).to_le_bytes());
        zip.extend_from_slice(&[0, 0]); // extra len
        zip.extend_from_slice(filename);
        zip.extend_from_slice(&compressed);

        // Central directory offset
        let cd_offset = zip.len();

        // Central directory header (authoritative sizes)
        zip.extend_from_slice(b"PK\x01\x02");
        zip.extend_from_slice(&[20, 0]); // version made by
        zip.extend_from_slice(&[20, 0]); // version needed
        zip.extend_from_slice(&[8, 0]); // flags
        zip.extend_from_slice(&[8, 0]); // compression: deflate
        zip.extend_from_slice(&[0, 0, 0, 0]); // mod time/date
        zip.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]); // crc32
        zip.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(filename.len() as u16).to_le_bytes());
        zip.extend_from_slice(&[0, 0]); // extra len
        zip.extend_from_slice(&[0, 0]); // comment len
        zip.extend_from_slice(&[0, 0]); // disk start
        zip.extend_from_slice(&[0, 0]); // internal attr
        zip.extend_from_slice(&[0, 0, 0, 0]); // external attr
        zip.extend_from_slice(&[0, 0, 0, 0]); // local header offset = 0
        zip.extend_from_slice(filename);

        let cd_size = zip.len() - cd_offset;

        // End of central directory record (EOCD)
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&[0, 0]); // disk num
        zip.extend_from_slice(&[0, 0]); // cd start disk
        zip.extend_from_slice(&[1, 0]); // cd entries on disk
        zip.extend_from_slice(&[1, 0]); // total cd entries
        zip.extend_from_slice(&(cd_size as u32).to_le_bytes());
        zip.extend_from_slice(&(cd_offset as u32).to_le_bytes());
        zip.extend_from_slice(&[0, 0]); // comment len

        let temp_dir = tempfile::tempdir().unwrap();
        extract_crx_or_zip(&zip, temp_dir.path(), None).unwrap();

        let extracted_file = temp_dir.path().join("LICENSE.md");
        assert!(extracted_file.exists());
        let read_content = fs::read_to_string(&extracted_file).unwrap();
        assert_eq!(read_content, "# MIT License\nCopyright (c) 2026 Test\n");
    }
}
