use super::{engine, linux, protocol, scene, tex, valid_id, Kind, Note, Source};
use serde_json::json;
use std::path::PathBuf;

#[test]
fn reads_the_steam_library_paths() {
    let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}"#;
    assert_eq!(
        engine::library_paths(vdf),
        vec![
            PathBuf::from(r"C:\Program Files (x86)\Steam"),
            PathBuf::from(r"D:\SteamLibrary")
        ]
    );
}

#[test]
fn reads_the_wallpaper_of_each_monitor() {
    let config = json!({
        "?installdirectory": "C:/x",
        "someone": { "general": { "wallpaperconfig": { "selectedwallpapers": {
            "Monitor1": { "file": "C:/w/431960/2/scene.pkg" },
            "Monitor0": { "file": "C:/w/431960/1/day.mp4" },
            "Monitor2": { "file": "" }
        } } } }
    });
    let selected = engine::selected(&config);
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].0, "Monitor0");
    assert_eq!(
        engine::chosen_for(&config, 1),
        Some(PathBuf::from("C:/w/431960/2/scene.pkg"))
    );
    // A monitor without a choice of its own shows the first one's.
    assert_eq!(
        engine::chosen_for(&config, 5),
        Some(PathBuf::from("C:/w/431960/1/day.mp4"))
    );
    assert_eq!(engine::chosen_for(&json!({}), 0), None);
}

#[test]
fn reads_a_project_whatever_the_case_of_its_type() {
    let (title, kind, preview) = engine::project_fields(
        &json!({"title": " Day ", "type": "Scene", "preview": "preview.gif"}),
    );
    assert_eq!(title.as_deref(), Some("Day"));
    assert_eq!(kind, "scene");
    assert_eq!(preview.as_deref(), Some("preview.gif"));
    assert_eq!(engine::project_fields(&json!({})).1, "");
}

#[test]
fn shows_videos_and_the_preview_of_scenes() {
    let dir = std::env::temp_dir().join(format!("spark-wallpaper-test-{}", std::process::id()));
    let video = dir.join("video");
    let scene = dir.join("scene");
    let web = dir.join("web");
    for folder in [&video, &scene, &web] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("preview.jpg"), [0xFF, 0xD8, 0xFF, 0xE0]).unwrap();
    }
    std::fs::write(video.join("day.mp4"), b"....").unwrap();
    std::fs::write(
        video.join("project.json"),
        r#"{"type":"video","file":"day.mp4","preview":"preview.jpg","title":"Day"}"#,
    )
    .unwrap();
    std::fs::write(
        scene.join("project.json"),
        r#"{"type":"Scene","file":"scene.json","preview":"preview.jpg"}"#,
    )
    .unwrap();
    std::fs::write(
        web.join("project.json"),
        r#"{"type":"web","file":"index.html","preview":"../video/preview.jpg"}"#,
    )
    .unwrap();

    let item = engine::item("w:video", &video).unwrap();
    let resolved = engine::resolve(&item, None).unwrap();
    assert_eq!(
        (resolved.kind, resolved.note, resolved.source),
        (Kind::Video, None, Source::WallpaperEngine)
    );
    assert_eq!(resolved.title.as_deref(), Some("Day"));

    let resolved = engine::resolve(&engine::item("w:scene", &scene).unwrap(), None).unwrap();
    assert_eq!(
        (resolved.kind, resolved.note),
        (Kind::Image, Some(Note::Preview))
    );

    // A preview outside the wallpaper's folder is not used.
    let web_item = engine::item("w:web", &web).unwrap();
    assert_eq!(web_item.preview, None);
    // Without its page it falls back to the preview kept in its own folder, never the outside one.
    let resolved = engine::resolve(&web_item, None).unwrap();
    assert_eq!(
        std::fs::canonicalize(resolved.path).unwrap(),
        std::fs::canonicalize(web.join("preview.jpg")).unwrap()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn ids_cannot_leave_the_wallpaper_folders() {
    assert!(valid_id("w:899360850"));
    assert!(valid_id("m:My project (2)"));
    for id in [
        "899360850",
        "x:1",
        "w:",
        "w:..",
        "w:../x",
        r"w:a\b",
        "w:C:x",
    ] {
        assert!(!valid_id(id), "{id}");
    }
}

#[test]
fn answers_ranges_a_chunk_at_a_time() {
    assert_eq!(protocol::parse_range("bytes=0-", 100), Some((0, 99)));
    assert_eq!(protocol::parse_range("bytes=10-19", 100), Some((10, 19)));
    assert_eq!(protocol::parse_range("bytes=-10", 100), Some((90, 99)));
    assert_eq!(protocol::parse_range("bytes=90-500", 100), Some((90, 99)));
    assert_eq!(
        protocol::parse_range("bytes=0-", 100 * 1024 * 1024),
        Some((0, 4 * 1024 * 1024 - 1))
    );
    for bad in [
        "bytes=100-",
        "bytes=5-2",
        "items=0-1",
        "bytes=-0",
        "bytes=a-b",
    ] {
        assert_eq!(protocol::parse_range(bad, 100), None, "{bad}");
    }
}

#[test]
fn recognizes_pictures_without_an_extension() {
    assert_eq!(
        protocol::sniff_bytes(&[0xFF, 0xD8, 0xFF, 0xE1]).map(|m| m.0),
        Some("image/jpeg")
    );
    assert_eq!(
        protocol::sniff_bytes(b"\x89PNG\r\n").map(|m| m.0),
        Some("image/png")
    );
    assert_eq!(
        protocol::sniff_bytes(b"RIFF\0\0\0\0WEBPVP8 ").map(|m| m.0),
        Some("image/webp")
    );
    assert_eq!(protocol::sniff_bytes(b"<html>"), None);
}

#[test]
fn reads_linux_desktop_settings() {
    assert_eq!(
        linux::gsettings_path("'file:///home/a/My%20Pictures/b.jpg'\n"),
        Some(PathBuf::from("/home/a/My Pictures/b.jpg"))
    );
    assert_eq!(
        linux::gsettings_path("'/usr/share/b.png'"),
        Some(PathBuf::from("/usr/share/b.png"))
    );
    assert_eq!(linux::gsettings_path("''"), None);

    let kde = "[Containments][1][General]\nImage=file:///not/this.jpg\n\
        [Containments][1][Wallpaper][org.kde.image][General]\nImage=file:///usr/share/wallpapers/Next/\n\
        [Containments][7][Wallpaper][org.kde.image][General]\nImage=/home/a/two.png\n";
    assert_eq!(
        linux::kde_images(kde),
        vec![
            PathBuf::from("/usr/share/wallpapers/Next/"),
            PathBuf::from("/home/a/two.png")
        ]
    );

    let defaults = "[kdeglobals][KDE]\nwidgetStyle=Breeze\n\n[Wallpaper]\nImage=Next\n";
    assert_eq!(
        linux::ini_value(defaults, "[Wallpaper]", "Image").as_deref(),
        Some("Next")
    );
    assert_eq!(linux::ini_value(defaults, "[KDE]", "Image"), None);
    let globals = "[General]\nLookAndFeelPackage=wrong\n[KDE]\nLookAndFeelPackage = org.kde.breezedark.desktop\n";
    assert_eq!(
        linux::ini_value(globals, "[KDE]", "LookAndFeelPackage").as_deref(),
        Some("org.kde.breezedark.desktop")
    );

    let xfce = "/backdrop/screen0/monitorHDMI-1/workspace0/last-image   /home/a/2.jpg\n\
        /backdrop/screen0/monitorDP-1/workspace0/color-style  0\n\
        /backdrop/screen0/monitorDP-1/workspace0/last-image   /home/a/1.jpg\n";
    assert_eq!(
        linux::xfce_images(xfce),
        vec![
            PathBuf::from("/home/a/1.jpg"),
            PathBuf::from("/home/a/2.jpg")
        ]
    );
}

#[test]
fn web_wallpapers_more_videos_and_animated_scene_previews() {
    let dir = std::env::temp_dir().join(format!("spark-wallpaper-web-{}", std::process::id()));
    let web = dir.join("web");
    let scene = dir.join("scene");
    let movie = dir.join("movie");
    let old = dir.join("old");
    for folder in [&web, &scene, &movie, &old] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("preview.jpg"), [0xFF, 0xD8, 0xFF, 0xE0]).unwrap();
    }
    std::fs::create_dir_all(web.join("js")).unwrap();
    std::fs::write(
        web.join("index.html"),
        "<html><head><title>x</title></head><body></body></html>",
    )
    .unwrap();
    std::fs::write(web.join("js").join("main.js"), "1").unwrap();
    std::fs::write(
        web.join("project.json"),
        r#"{"type":"web","file":"index.html","preview":"preview.jpg","title":"Web",
            "general":{"properties":{"color":{"type":"color","value":"1 0 0"},"text":{"text":"label only"}}}}"#,
    )
    .unwrap();
    // A scene with a still preview named in the project and an animated one beside it.
    std::fs::write(scene.join("preview.gif"), b"GIF89a").unwrap();
    std::fs::write(
        scene.join("project.json"),
        r#"{"type":"scene","preview":"preview.jpg"}"#,
    )
    .unwrap();
    std::fs::write(movie.join("clip.mov"), b"....").unwrap();
    std::fs::write(
        movie.join("project.json"),
        r#"{"type":"video","file":"clip.mov","preview":"preview.jpg"}"#,
    )
    .unwrap();
    std::fs::write(old.join("clip.avi"), b"....").unwrap();
    std::fs::write(
        old.join("project.json"),
        r#"{"type":"video","file":"clip.avi","preview":"preview.jpg"}"#,
    )
    .unwrap();

    let resolved = engine::resolve(&engine::item("w:web", &web).unwrap(), None).unwrap();
    assert_eq!((resolved.kind, resolved.note), (Kind::Web, None));
    assert!(resolved.path.ends_with("index.html"));
    assert!(resolved.preview.is_some(), "the panel can show its preview");
    assert_eq!(
        engine::web_root(&resolved.path).map(|p| std::fs::canonicalize(p).unwrap()),
        Some(std::fs::canonicalize(&web).unwrap())
    );

    let resolved = engine::resolve(&engine::item("w:scene", &scene).unwrap(), None).unwrap();
    assert_eq!(
        (resolved.kind, resolved.note),
        (Kind::Image, Some(Note::Preview))
    );
    assert!(
        resolved.path.ends_with("preview.gif"),
        "the animated preview wins"
    );

    let resolved = engine::resolve(&engine::item("w:movie", &movie).unwrap(), None).unwrap();
    assert_eq!((resolved.kind, resolved.note), (Kind::Video, None));

    let resolved = engine::resolve(&engine::item("w:old", &old).unwrap(), None).unwrap();
    assert_eq!(
        (resolved.kind, resolved.note),
        (Kind::Image, Some(Note::Unsupported))
    );

    // Files of the folder are served; nothing outside it, whatever the address says.
    assert!(protocol::in_folder(&web, &["js", "main.js"]).is_some());
    assert!(protocol::in_folder(&web, &["index.html"]).is_some());
    for parts in [
        &[".."][..],
        &["..", "scene", "preview.gif"],
        &["%2E%2E", "scene", "preview.gif"],
        &["js%2F..%2F..%2Fscene", "preview.gif"],
        &["js"],
        &["missing.js"],
        &[""],
    ] {
        assert!(protocol::in_folder(&web, parts).is_none(), "{parts:?}");
    }
    assert_eq!(protocol::encode_segment("a b/é.js"), "a%20b%2F%C3%A9.js");

    // The page gets Wallpaper Engine's script first in its head, with the declared settings only.
    let properties = protocol::properties(&web);
    assert_eq!(properties["color"]["value"], "1 0 0");
    assert!(properties.get("text").is_none());
    let page = String::from_utf8(protocol::with_we_api(
        b"<!doctype html><HTML><Head lang=en><title>x</title></head></html>",
        &serde_json::json!({"t": {"value": "</script><b>"}}),
    ))
    .unwrap();
    let script = page.find("<script>").unwrap();
    assert!(page.starts_with("<!doctype html><HTML><Head lang=en><script>"));
    assert!(script < page.find("<title>").unwrap());
    assert!(page.contains("wallpaperRegisterAudioListener"));
    assert!(
        !page[script..].contains("</script><b>"),
        "a value cannot end the script"
    );
    let bare =
        String::from_utf8(protocol::with_we_api(b"<p>hi</p>", &serde_json::json!({}))).unwrap();
    assert!(bare.starts_with("<script>") && bare.ends_with("<p>hi</p>"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A Wallpaper Engine texture: one image with one mipmap of `width` x `height`.
fn texture_file(
    format: u32,
    flags: u32,
    size: (u32, u32),
    image: (u32, u32),
    container: &str,
    lz4: Option<u32>,
    data: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    let number = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes());
    out.extend_from_slice(b"TEXV0005\0TEXI0001\0");
    for value in [format, flags, size.0, size.1, image.0, image.1, 0] {
        number(&mut out, value);
    }
    out.extend_from_slice(container.as_bytes());
    out.push(0);
    number(&mut out, 1);
    if container == "TEXB0003" {
        number(&mut out, u32::MAX);
    }
    number(&mut out, 1);
    number(&mut out, size.0);
    number(&mut out, size.1);
    if container != "TEXB0001" {
        number(&mut out, u32::from(lz4.is_some()));
        number(&mut out, lz4.unwrap_or(data.len() as u32));
    }
    number(&mut out, data.len() as u32);
    out.extend_from_slice(data);
    out
}

#[test]
fn decodes_wallpaper_engine_textures_to_rgba() {
    let rgba: Vec<u8> = (0..16).collect();
    let texture =
        tex::decode(&texture_file(0, 2, (2, 2), (2, 1), "TEXB0003", None, &rgba)).unwrap();
    assert_eq!((texture.width, texture.height), (2, 2));
    assert_eq!(texture.meta["imageHeight"], 1);
    assert_eq!(texture.meta["flags"], 2);
    assert!(matches!(texture.body, tex::Body::Rgba(ref pixels) if *pixels == rgba));
    // One channel (masks) and two channels (normal maps) become RGBA.
    let r8 = tex::decode(&texture_file(
        9,
        0,
        (2, 1),
        (2, 1),
        "TEXB0002",
        None,
        &[7, 9],
    ))
    .unwrap();
    assert!(
        matches!(r8.body, tex::Body::Rgba(ref pixels) if *pixels == [7, 0, 0, 255, 9, 0, 0, 255])
    );
    let rg = tex::decode(&texture_file(
        8,
        0,
        (1, 1),
        (1, 1),
        "TEXB0001",
        None,
        &[3, 4],
    ))
    .unwrap();
    assert!(matches!(rg.body, tex::Body::Rgba(ref pixels) if *pixels == [3, 4, 0, 255]));
    // DXT1: one block, red and blue, every pixel the first color.
    let block = [0x00, 0xF8, 0x1F, 0x00, 0, 0, 0, 0];
    let dxt = tex::decode(&texture_file(
        7,
        0,
        (4, 4),
        (4, 4),
        "TEXB0002",
        None,
        &block,
    ))
    .unwrap();
    let tex::Body::Rgba(pixels) = dxt.body else {
        panic!("DXT1 should decode to pixels")
    };
    assert_eq!(pixels.len(), 64);
    assert!(pixels.chunks(4).all(|pixel| pixel == [255, 0, 0, 255]));
}

#[test]
fn decodes_lz4_textures_and_keeps_picture_files_whole() {
    // "abcd", then 8 bytes copied from 4 back, then "x".
    let block = [0x44, b'a', b'b', b'c', b'd', 4, 0, 0x10, b'x'];
    assert_eq!(tex::lz4_block(&block, 13).unwrap(), b"abcdabcdabcdx");
    assert!(tex::lz4_block(&[0x40, b'a'], 4).is_err());
    let rgba = tex::decode(&texture_file(
        0,
        0,
        (2, 1),
        (2, 1),
        "TEXB0003",
        Some(8),
        &[0x80, 1, 2, 3, 4, 5, 6, 7, 8],
    ))
    .unwrap();
    assert!(
        matches!(rgba.body, tex::Body::Rgba(ref pixels) if *pixels == [1, 2, 3, 4, 5, 6, 7, 8])
    );
    let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    let file = tex::decode(&texture_file(0, 0, (4, 4), (3, 3), "TEXB0003", None, &png)).unwrap();
    assert!(matches!(
        file.body,
        tex::Body::File {
            mime: "image/png",
            ..
        }
    ));
    assert!(tex::decode(b"TEXV0005\0TEXI0001\0").is_err());
    assert!(tex::decode(b"not a texture").is_err());
}

#[test]
fn reads_the_index_of_a_scene_package() {
    let mut bytes = Vec::new();
    let text = |out: &mut Vec<u8>, value: &str| {
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    };
    text(&mut bytes, "PKGV0019");
    bytes.extend_from_slice(&2u32.to_le_bytes());
    for (name, offset, size) in [("scene.json", 0u32, 2u32), (r"materials\a.tex", 2, 3)] {
        text(&mut bytes, name);
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(&size.to_le_bytes());
    }
    let base = bytes.len() as u64;
    bytes.extend_from_slice(b"{}abc");
    let len = bytes.len() as u64;
    let (found, entries) = scene::parse_index(&mut std::io::Cursor::new(&bytes), len).unwrap();
    assert_eq!(found, base);
    assert_eq!(entries["scene.json"], (0, 2));
    assert_eq!(entries["materials/a.tex"], (2, 3));
    // A file past the end, or something that is not a package, is refused.
    assert!(scene::parse_index(&mut std::io::Cursor::new(&bytes), len - 1).is_err());
    assert!(scene::parse_index(&mut std::io::Cursor::new(b"\x04\0\0\0ABCD"), 8).is_err());
}

#[test]
fn knows_scenes_including_old_ones_without_a_type() {
    assert_eq!(
        scene::scene_file(&json!({"type": "Scene", "file": "scene.json"})).as_deref(),
        Some("scene.json")
    );
    assert_eq!(
        scene::scene_file(&json!({"file": "gifscene.json"})).as_deref(),
        Some("gifscene.json")
    );
    assert_eq!(scene::scene_file(&json!({"file": "index.html"})), None);
    assert_eq!(
        scene::scene_file(&json!({"type": "video", "file": "a.json"})),
        None
    );
    assert_eq!(scene::scene_file(&json!({"type": "scene"})), None);
}

#[test]
fn serves_the_scene_player_and_the_scene_files() {
    let dir = std::env::temp_dir().join(format!("spark-wallpaper-scene-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("materials")).unwrap();
    std::fs::write(
        dir.join("project.json"),
        r#"{"type":"scene","file":"scene.json"}"#,
    )
    .unwrap();
    std::fs::write(dir.join("scene.json"), "{}").unwrap();
    std::fs::write(
        dir.join("materials/a.tex"),
        texture_file(0, 0, (1, 1), (1, 1), "TEXB0003", None, &[1, 2, 3, 4]),
    )
    .unwrap();
    assert!(scene::is_scene(&dir) && scene::playable(&dir));
    let player = protocol::serve_scene(&dir, &[scene::PLAYER_DIR, "index.html"]);
    assert_eq!(player.status(), 200);
    let page = String::from_utf8_lossy(player.body()).to_string();
    assert!(page.contains("player.js"));
    // Every script the page loads is served, as JavaScript.
    for script in page.split("<script src=\"").skip(1) {
        let name = &script[..script.find('"').unwrap()];
        let file = protocol::serve_scene(&dir, &[scene::PLAYER_DIR, name]);
        assert_eq!(file.status(), 200, "{name}");
        assert_eq!(file.headers()["content-type"], "text/javascript", "{name}");
    }
    assert_eq!(
        protocol::serve_scene(&dir, &[scene::PLAYER_DIR, "other.js"]).status(),
        404
    );
    let json = protocol::serve_scene(&dir, &["scene.json"]);
    assert_eq!(json.body(), b"{}");
    // A texture: its head's length, the head, then the pixels.
    let texture = protocol::serve_scene(&dir, &["materials", "a.tex"]);
    let body = texture.body();
    let head = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
    let info: serde_json::Value = serde_json::from_slice(&body[4..4 + head]).unwrap();
    assert_eq!(info["mime"], "rgba");
    assert_eq!(&body[4 + head..], [1, 2, 3, 4]);
    assert_eq!(protocol::serve_scene(&dir, &["missing.json"]).status(), 404);
    assert_eq!(protocol::serve_scene(&dir, &[]).status(), 404);
    assert_eq!(
        protocol::serve_scene(&dir, &["..", "project.json"]).status(),
        404
    );
    let _ = std::fs::remove_dir_all(&dir);
}
