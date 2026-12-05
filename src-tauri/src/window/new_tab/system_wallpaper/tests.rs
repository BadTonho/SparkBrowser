use super::{engine, linux, protocol, valid_id, Kind, Note, Source};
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
    assert!(engine::resolve(&web_item, None).is_none());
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
