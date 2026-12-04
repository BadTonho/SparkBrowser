//! The Linux desktop wallpaper. Each desktop keeps it its own way: GNOME, Budgie, Cinnamon and MATE in
//! GSettings, KDE Plasma in a configuration file, Xfce in xfconf. Other desktops are not supported.
use std::path::{Path, PathBuf};

/// Why the wallpaper could not be found, when the desktop is not one of the supported ones.
#[cfg(target_os = "linux")]
pub(super) const UNSUPPORTED: &str = "unsupported_desktop";

#[cfg(target_os = "linux")]
pub(super) fn wallpaper(index: usize) -> Result<Option<PathBuf>, String> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_uppercase();
    let has = |name: &str| desktop.split(':').any(|part| part == name);
    if has("KDE") {
        let config = dirs::config_dir()
            .ok_or("No configuration folder")?
            .join("plasma-org.kde.plasma.desktop-appletsrc");
        let text = std::fs::read_to_string(&config)
            .map_err(|e| format!("KDE Plasma wallpaper {}: {e}", config.display()))?;
        return Ok(kde_images(&text)
            .into_iter()
            .nth(index)
            .or_else(|| kde_images(&text).into_iter().next())
            .and_then(|image| package_image(&image)));
    }
    if has("XFCE") {
        let listing = run("xfconf-query", &["-c", "xfce4-desktop", "-lv"])?;
        let images = xfce_images(&listing);
        return Ok(images.get(index).or(images.first()).cloned());
    }
    let value = if has("X-CINNAMON") || has("CINNAMON") {
        run(
            "gsettings",
            &["get", "org.cinnamon.desktop.background", "picture-uri"],
        )?
    } else if has("MATE") {
        run(
            "gsettings",
            &["get", "org.mate.background", "picture-filename"],
        )?
    } else if has("GNOME") || has("UNITY") || has("BUDGIE") || has("PANTHEON") {
        let dark = run(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "color-scheme"],
        )
        .is_ok_and(|scheme| scheme.contains("prefer-dark"));
        let dark_uri = dark
            .then(|| {
                run(
                    "gsettings",
                    &["get", "org.gnome.desktop.background", "picture-uri-dark"],
                )
            })
            .and_then(Result::ok)
            .filter(|uri| gsettings_path(uri).is_some());
        match dark_uri {
            Some(uri) => uri,
            None => run(
                "gsettings",
                &["get", "org.gnome.desktop.background", "picture-uri"],
            )?,
        }
    } else {
        return Err(UNSUPPORTED.into());
    };
    Ok(gsettings_path(&value))
}

#[cfg(target_os = "linux")]
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|e| format!("{program}: {e}"))?;
                if !output.status.success() {
                    return Err(format!("{program} {}: {}", args.join(" "), output.status));
                }
                return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
            }
            Ok(None) if started.elapsed() < Duration::from_secs(3) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            result => {
                crate::error_log::ignored(child.kill());
                crate::error_log::ignored(child.wait());
                return Err(match result {
                    Err(error) => format!("{program}: {error}"),
                    _ => format!("{program} {} took longer than 3 s", args.join(" ")),
                });
            }
        }
    }
}

/// A GSettings value (`'file:///home/a/b%20c.jpg'` or `'/home/a/b.jpg'`) as a path.
pub(super) fn gsettings_path(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    let value = value
        .strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .unwrap_or(value);
    file_path(value)
}

fn file_path(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    match value.strip_prefix("file://") {
        Some(rest) => Some(PathBuf::from(percent_decode(rest)?)),
        None if value.starts_with('/') => Some(PathBuf::from(value)),
        None => None,
    }
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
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

/// The `Image=` of each desktop in KDE Plasma's configuration, in file order.
pub(super) fn kde_images(text: &str) -> Vec<PathBuf> {
    let mut section = String::new();
    let mut images = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.into();
        } else if section.ends_with("[Wallpaper][org.kde.image][General]") {
            if let Some(path) = line.strip_prefix("Image=").and_then(file_path) {
                images.push(path);
            }
        }
    }
    images
}

/// A KDE wallpaper may be a package folder: its largest picture in `contents/images`.
fn package_image(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.into());
    }
    std::fs::read_dir(path.join("contents").join("images"))
        .ok()?
        .flatten()
        .filter_map(|entry| Some((entry.metadata().ok()?.len(), entry.path())))
        .filter(|(_, path)| path.is_file())
        .max_by_key(|(size, _)| *size)
        .map(|(_, path)| path)
}

/// The `last-image` of each Xfce monitor, sorted by property name.
pub(super) fn xfce_images(listing: &str) -> Vec<PathBuf> {
    let mut found: Vec<(String, PathBuf)> = listing
        .lines()
        .filter_map(|line| {
            let (property, value) = line.trim().split_once(char::is_whitespace)?;
            property
                .ends_with("/last-image")
                .then(|| (property.to_string(), file_path(value.trim())))
                .and_then(|(property, path)| Some((property, path?)))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(_, path)| path).collect()
}
