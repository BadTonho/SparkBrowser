use super::types::{ExtensionAction, ExtensionManifest};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Removes `//` and `/* */` comments outside strings. Chromium accepts them in `manifest.json` and
/// `messages.json`, and some published extensions ship with them.
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut previous = '\0';
                for skipped in chars.by_ref() {
                    if previous == '*' && skipped == '/' {
                        break;
                    }
                    previous = skipped;
                }
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

/// Parses an extension JSON file the way Chromium does: a leading byte order mark and comments are
/// allowed.
pub fn parse_json(text: &str) -> Result<Value, String> {
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text)
        .or_else(|_| serde_json::from_str(&strip_comments(text)))
        .map_err(|e| format!("Invalid JSON: {}", e))
}

/// The extension id Chromium derives from a manifest `key` (base64 of the developer's DER public
/// key): the first 16 bytes of its SHA-256, each nibble written as a letter `a`–`p`.
pub fn id_from_key(key: &str) -> Option<String> {
    use sha2::{Digest, Sha256};
    let compact: String = key.chars().filter(|c| !c.is_whitespace()).collect();
    let der = STANDARD
        .decode(compact)
        .ok()
        .filter(|der| !der.is_empty())?;
    Some(super::crx_verify::extension_id(&Sha256::digest(der)[..16]))
}

/// The id fixed by the manifest's `key`, when it has one.
pub fn manifest_key_id(manifest_json: &str) -> Option<String> {
    parse_json(manifest_json)
        .ok()?
        .get("key")
        .and_then(Value::as_str)
        .and_then(id_from_key)
}

/// Writes the developer's public key of a signed package into `manifest.json` as `key`.
///
/// The engine loads every extension as an unpacked folder, whose id comes from `key` or, without it,
/// from the folder path. Packages from the Chrome Web Store leave `key` out, so without this the
/// extension would get an id different from its store id, breaking `externally_connectable`, OAuth
/// redirects (`https://<id>.chromiumapp.org`) and code that expects its own id. A `key` already in the
/// manifest is replaced, as Chromium ignores it for packed extensions: otherwise a package could
/// claim the id of another extension.
pub fn insert_key(dir: &Path, public_key: &[u8]) -> Result<(), String> {
    let path = dir.join("manifest.json");
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read manifest.json to record the extension key: {e}"))?;
    let mut value = parse_json(&text)?;
    let object = value
        .as_object_mut()
        .ok_or("manifest.json is not a JSON object")?;
    object.insert("key".into(), Value::String(STANDARD.encode(public_key)));
    let updated = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    fs::write(&path, updated)
        .map_err(|e| format!("Failed to record the extension key in manifest.json: {e}"))
}

pub fn parse_manifest(manifest_json: &str) -> Result<ExtensionManifest, String> {
    let v: Value = parse_json(manifest_json)?;

    let manifest_version = v
        .get("manifest_version")
        .and_then(|mv| mv.as_u64())
        .unwrap_or(2) as u32;

    let name = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("Unnamed Extension")
        .to_string();

    let version = v
        .get("version")
        .and_then(|ver| ver.as_str())
        .unwrap_or("0.0.1")
        .to_string();

    let description = v
        .get("description")
        .and_then(|d| d.as_str())
        .map(String::from);

    let permissions = v
        .get("permissions")
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|val| val.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let host_permissions = v
        .get("host_permissions")
        .and_then(|hp| hp.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|val| val.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    // Parse action / browser_action / page_action
    let action_val = v
        .get("action")
        .or_else(|| v.get("browser_action"))
        .or_else(|| v.get("page_action"));

    let action = action_val.map(|act| {
        let default_title = act
            .get("default_title")
            .and_then(|t| t.as_str())
            .map(String::from);
        let default_popup = act
            .get("default_popup")
            .and_then(|p| p.as_str())
            .map(String::from);

        let default_icon = act.get("default_icon").and_then(|icon| match icon {
            Value::String(path) => Some(path.clone()),
            Value::Object(sizes) => by_size(
                sizes
                    .iter()
                    .filter_map(|(size, path)| Some((size.as_str(), path.as_str()?))),
            )
            .into_iter()
            .next()
            .map(String::from),
            _ => None,
        });

        ExtensionAction {
            default_title,
            default_popup,
            default_icon,
        }
    });

    // Parse icons
    let mut icons = HashMap::new();
    if let Some(icons_obj) = v.get("icons").and_then(|i| i.as_object()) {
        for (k, val) in icons_obj {
            if let Some(path_str) = val.as_str() {
                icons.insert(k.clone(), path_str.to_string());
            }
        }
    }

    let minimum_chrome_version = v
        .get("minimum_chrome_version")
        .and_then(|m| m.as_str())
        .map(String::from);

    let options_page = v
        .get("options_ui")
        .and_then(|opt| opt.get("page"))
        .and_then(|p| p.as_str())
        .map(String::from)
        .or_else(|| {
            v.get("options_page")
                .and_then(|p| p.as_str())
                .map(String::from)
        });

    Ok(ExtensionManifest {
        manifest_version,
        name,
        version,
        description,
        permissions,
        host_permissions,
        action,
        options_page,
        icons,
        minimum_chrome_version,
    })
}

/// Chrome's `_locales` folders to read for an interface language, most specific last: the
/// manifest's `default_locale`, then the language (`pt`), then the language and region (`pt_BR`).
fn locale_folders(language: &str, default_locale: Option<&str>) -> Vec<String> {
    let full = language.replace('-', "_");
    let base = full.split('_').next().unwrap_or_default().to_string();
    let mut folders: Vec<String> = default_locale.map(str::to_string).into_iter().collect();
    for folder in [base, full] {
        if !folder.is_empty() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

/// The messages of an extension for `language`, keyed by lower-case name (Chrome ignores case). A
/// more specific locale overrides a more general one; a missing or broken file is skipped.
pub fn load_messages(
    dir: &Path,
    language: &str,
    default_locale: Option<&str>,
) -> HashMap<String, String> {
    let mut messages = HashMap::new();
    for folder in locale_folders(language, default_locale) {
        let path = dir.join("_locales").join(&folder).join("messages.json");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(entries) = parse_json(&text).ok().and_then(|value| match value {
            Value::Object(entries) => Some(entries),
            _ => None,
        }) else {
            crate::error_log::report(
                crate::error_log::Level::Info,
                "extensions",
                "An extension's messages.json could not be read",
                &path.display().to_string(),
            );
            continue;
        };
        for (name, entry) in entries {
            if let Some(message) = entry.get("message").and_then(Value::as_str) {
                messages.insert(name.to_lowercase(), message.to_string());
            }
        }
    }
    messages
}

/// Replaces every `__MSG_name__` in `text` with its message. An unknown name stays as written.
pub fn localize_text(text: &str, messages: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("__MSG_") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("__") else {
            break;
        };
        let name = &after[..end];
        out.push_str(&rest[..start]);
        match messages.get(&name.to_lowercase()) {
            Some(message) if !name.is_empty() => out.push_str(message),
            _ => out.push_str(&rest[start..start + 6 + end + 2]),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// Puts the name, description and action title of `manifest` in `language`, reading the
/// extension's `_locales` in `dir` as Chrome does.
pub fn localize(dir: &Path, manifest: &mut ExtensionManifest, manifest_json: &str, language: &str) {
    let texts = [Some(&manifest.name), manifest.description.as_ref()]
        .into_iter()
        .chain([manifest
            .action
            .as_ref()
            .and_then(|a| a.default_title.as_ref())]);
    if !texts.flatten().any(|text| text.contains("__MSG_")) {
        return;
    }
    let default_locale = parse_json(manifest_json).ok().and_then(|value| {
        value
            .get("default_locale")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let messages = load_messages(dir, language, default_locale.as_deref());
    manifest.name = localize_text(&manifest.name, &messages);
    if let Some(description) = manifest.description.as_mut() {
        *description = localize_text(description, &messages);
    }
    if let Some(title) = manifest
        .action
        .as_mut()
        .and_then(|action| action.default_title.as_mut())
    {
        *title = localize_text(title, &messages);
    }
}

pub fn read_manifest_from_directory(dir: &Path) -> Result<(ExtensionManifest, String), String> {
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.exists() {
        return Err(format!("manifest.json not found in {}", dir.display()));
    }
    let content = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed to read manifest.json: {}", e))?;
    let manifest = parse_manifest(&content)?;
    Ok((manifest, content))
}

/// Icon paths ordered from the largest size to the smallest; sizes that are not numbers go last.
fn by_size<'a>(icons: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<&'a str> {
    let mut icons: Vec<(Option<u32>, &str, &str)> = icons
        .map(|(size, path)| (size.trim().parse().ok(), size, path))
        .collect();
    icons.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    icons.into_iter().map(|(_, _, path)| path).collect()
}

/// Icons larger than this are not shown in the panel.
const MAX_ICON_BYTES: u64 = 1024 * 1024;

/// The image type of an icon, from its first bytes as Chromium decodes it, or from its name for SVG.
fn icon_mime(bytes: &[u8], path: &Path) -> Option<&'static str> {
    let named = |ext: &str| {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    };
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else if bytes.starts_with(b"BM") {
        Some("image/bmp")
    } else if named("svg") {
        Some("image/svg+xml")
    } else {
        None
    }
}

/// An icon of the extension as a data URL. Only files inside the extension folder are read, and a
/// file that is not an image the panel can show gives `None`.
pub fn load_icon_as_data_url(extension_dir: &Path, icon_relative_path: &str) -> Option<String> {
    let relative = Path::new(icon_relative_path.trim().trim_start_matches(['/', '\\']));
    if !relative
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    let icon_path = extension_dir.join(relative);
    if fs::metadata(&icon_path).ok()?.len() > MAX_ICON_BYTES {
        return None;
    }
    let bytes = fs::read(&icon_path).ok()?;
    let mime = icon_mime(&bytes, &icon_path)?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// The panel icon: the largest of the manifest `icons` that loads, then the action icon.
pub fn find_best_icon_url(extension_dir: &Path, manifest: &ExtensionManifest) -> Option<String> {
    by_size(
        manifest
            .icons
            .iter()
            .map(|(size, path)| (size.as_str(), path.as_str())),
    )
    .into_iter()
    .chain(
        manifest
            .action
            .as_ref()
            .and_then(|action| action.default_icon.as_deref()),
    )
    .find_map(|path| load_icon_as_data_url(extension_dir, path))
}

/// What a manifest asks for that Spark does not offer yet, as codes the Extensions panel explains.
/// WebView2 gives extensions these APIs, but the parts of the browser they act on are missing:
/// Spark shows no extension entries in the right-click menu, no extension keyboard shortcuts, no
/// side panel and no toolbar button whose click reaches the extension. Sign-in with
/// `chrome.identity` relies on Chrome's own account, and native messaging hosts register with
/// Chrome or Edge, so both may fail.
pub fn limitations(manifest_json: &str) -> Vec<&'static str> {
    let Ok(manifest) = parse_json(manifest_json) else {
        return Vec::new();
    };
    let permissions: Vec<&str> = manifest
        .get("permissions")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let asks = |name: &str| permissions.contains(&name);
    // An action without a popup tells the extension about clicks on its toolbar button instead.
    let click_only = ["action", "browser_action", "page_action"]
        .iter()
        .find_map(|key| manifest.get(*key))
        .is_some_and(|action| {
            action
                .get("default_popup")
                .and_then(Value::as_str)
                .is_none_or(|popup| popup.trim().is_empty())
        });
    let commands = manifest
        .get("commands")
        .and_then(Value::as_object)
        .is_some_and(|commands| !commands.is_empty());
    [
        (asks("contextMenus") || asks("menus"), "context_menus"),
        (commands, "commands"),
        (
            asks("sidePanel") || manifest.get("side_panel").is_some(),
            "side_panel",
        ),
        (click_only, "toolbar_click"),
        (asks("identity"), "identity"),
        (asks("nativeMessaging"), "native_messaging"),
    ]
    .into_iter()
    .filter_map(|(applies, code)| applies.then_some(code))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_read_by_their_content_and_the_largest_size_wins() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("extension");
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        write("icons/38.jpg", &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2]);
        write(
            "icons/96.png",
            &[0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x57, 0x45, 0x42, 0x50],
        );
        write("icons/16.ico", &[0, 0, 1, 0, 1, 0]);
        write("icons/notes.txt", b"not an image");

        let json = r#"{"manifest_version":3,"name":"x","version":"1",
            "icons":{"16":"icons/16.ico","38":"icons/38.jpg","96":"/icons/96.png","200":"icons/notes.txt"},
            "action":{"default_icon":{"19":"a.png","64":"icons/38.jpg","38":"b.png"}}}"#;
        let manifest = parse_manifest(json).unwrap();
        assert_eq!(
            manifest.action.unwrap().default_icon.as_deref(),
            Some("icons/38.jpg"),
            "the largest action icon"
        );
        let manifest = parse_manifest(json).unwrap();
        // 200 is not an image, so 96 is shown, typed by its content (WebP) and not by its name.
        assert!(find_best_icon_url(&dir, &manifest)
            .unwrap()
            .starts_with("data:image/webp;base64,"));
        assert!(load_icon_as_data_url(&dir, "icons/16.ico")
            .unwrap()
            .starts_with("data:image/x-icon;"));
        assert!(load_icon_as_data_url(&dir, "icons/38.jpg")
            .unwrap()
            .starts_with("data:image/jpeg;"));
        // Nothing outside the extension folder is read.
        write(
            "../outside.png",
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
        );
        assert_eq!(load_icon_as_data_url(&dir, "../outside.png"), None);
        assert_eq!(load_icon_as_data_url(&dir, "icons/../../outside.png"), None);
    }

    #[test]
    fn lists_what_spark_does_not_offer_yet() {
        assert!(limitations(
            r#"{"manifest_version":3,"name":"x","version":"1","permissions":["storage"],"action":{"default_popup":"p.html"}}"#
        )
        .is_empty());
        assert_eq!(
            limitations(
                r#"{"manifest_version":3,"name":"x","version":"1",
                    "permissions":["contextMenus","identity","nativeMessaging","sidePanel"],
                    "commands":{"run":{"suggested_key":{"default":"Ctrl+Shift+Y"}}},
                    "action":{"default_title":"Run"}}"#
            ),
            vec![
                "context_menus",
                "commands",
                "side_panel",
                "toolbar_click",
                "identity",
                "native_messaging"
            ]
        );
        assert_eq!(
            limitations(
                r#"{"name":"x","version":"1","browser_action":{"default_popup":" "},"side_panel":{}}"#
            ),
            vec!["side_panel", "toolbar_click"]
        );
        assert!(limitations("not json").is_empty());
    }

    #[test]
    fn parses_manifest_v2_correctly() {
        let json = r#"{
            "manifest_version": 2,
            "name": "Dark Mode",
            "version": "1.2.3",
            "description": "Inverts colors for reading at night",
            "permissions": ["storage", "tabs"],
            "browser_action": {
                "default_popup": "popup.html",
                "default_icon": {
                    "16": "icons/16.png",
                    "48": "icons/48.png"
                }
            },
            "icons": {
                "48": "icon48.png"
            }
        }"#;

        let manifest = parse_manifest(json).unwrap();
        assert_eq!(manifest.manifest_version, 2);
        assert_eq!(manifest.name, "Dark Mode");
        assert_eq!(manifest.version, "1.2.3");
        assert_eq!(manifest.permissions, vec!["storage", "tabs"]);
        assert!(manifest.action.is_some());
        let action = manifest.action.unwrap();
        assert_eq!(action.default_popup.as_deref(), Some("popup.html"));
        assert_eq!(action.default_icon.as_deref(), Some("icons/48.png"));
    }

    #[test]
    fn parses_manifest_v3_correctly() {
        let json = r#"{
            "manifest_version": 3,
            "name": "Ad Blocker Lite",
            "version": "2.0.0",
            "action": {
                "default_popup": "popup.html"
            },
            "host_permissions": ["*://*/*"]
        }"#;

        let manifest = parse_manifest(json).unwrap();
        assert_eq!(manifest.manifest_version, 3);
        assert_eq!(manifest.name, "Ad Blocker Lite");
        assert_eq!(manifest.host_permissions, vec!["*://*/*"]);
    }

    #[test]
    fn names_are_localized_like_chrome() {
        let dir = tempfile::tempdir().unwrap();
        let write = |locale: &str, json: &str| {
            let folder = dir.path().join("_locales").join(locale);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("messages.json"), json).unwrap();
        };
        write(
            "en",
            r#"{"appName":{"message":"Dark Reader"},"appDesc":{"message":"Dark mode"},"title":{"message":"Open"}}"#,
        );
        write("pt", r#"{"appDesc":{"message":"Modo escuro"}}"#);
        write(
            "pt_BR",
            "\u{feff}{\"APPNAME\":{\"message\":\"Leitor Escuro\"}}",
        );
        let raw = r#"{"name":"__MSG_appName__","description":"__MSG_appDesc__ (beta) __MSG_unknown__","default_locale":"en","version":"1","action":{"default_title":"__MSG_title__"}}"#;

        let mut manifest = parse_manifest(raw).unwrap();
        localize(dir.path(), &mut manifest, raw, "pt-BR");
        assert_eq!(
            manifest.name, "Leitor Escuro",
            "pt_BR wins, names ignore case"
        );
        assert_eq!(
            manifest.description.as_deref(),
            Some("Modo escuro (beta) __MSG_unknown__"),
            "pt fills what pt_BR lacks; unknown names stay"
        );
        assert_eq!(
            manifest.action.unwrap().default_title.as_deref(),
            Some("Open"),
            "default_locale fills the rest"
        );

        let mut english = parse_manifest(raw).unwrap();
        localize(dir.path(), &mut english, raw, "en");
        assert_eq!(english.name, "Dark Reader");
    }

    #[test]
    fn accepts_a_byte_order_mark_and_comments_like_chromium() {
        let json = "\u{feff}{\n  // line comment\n  \"name\": \"A // not a comment\", /* block */\n  \"version\": \"1.0\"\n}";
        let manifest = parse_manifest(json).unwrap();
        assert_eq!(manifest.name, "A // not a comment");
        assert_eq!(manifest.version, "1.0");
    }

    #[test]
    fn the_package_key_replaces_any_key_in_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("manifest.json"),
            r#"{"name":"X","version":"1"}"#,
        )
        .unwrap();
        insert_key(dir.path(), &[1, 2, 3]).unwrap();
        let text = fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(parse_json(&text).unwrap()["key"], "AQID");
        insert_key(dir.path(), &[9]).unwrap();
        let text = fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(parse_json(&text).unwrap()["key"], "CQ==");
        assert_eq!(manifest_key_id(&text), id_from_key("CQ=="));
        assert_eq!(id_from_key("not base64!"), None);
    }
}
