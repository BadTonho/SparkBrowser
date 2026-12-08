//! Reads and controls the Spotify desktop application via OS media controls:
//! - Windows: GlobalSystemMediaTransportControlsSessionManager (SMTC)
//! - Linux: MPRIS D-Bus interface (`org.mpris.MediaPlayer2.spotify`)
use super::api::{self, Playback};

/// Returns whether a Windows AppUserModelId belongs to the Spotify desktop app
/// (excluding web browsers so a browser tab is not double-counted).
#[cfg(any(windows, test))]
pub(super) fn is_spotify_desktop_app_id(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower.contains("spotify")
        && !lower.contains("spark")
        && !lower.contains("chrome")
        && !lower.contains("msedge")
        && !lower.contains("firefox")
        && !lower.contains("brave")
        && !lower.contains("opera")
}

#[cfg(windows)]
mod imp {
    use super::{api, is_spotify_desktop_app_id, Playback};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};

    fn find_spotify_session() -> Option<GlobalSystemMediaTransportControlsSession> {
        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()?
            .join()
            .ok()?;
        let sessions = manager.GetSessions().ok()?;
        let count = sessions.Size().ok()?;
        let mut fallback = None;
        for index in 0..count {
            let Ok(session) = sessions.GetAt(index) else {
                continue;
            };
            let Ok(app_id) = session.SourceAppUserModelId() else {
                continue;
            };
            if !is_spotify_desktop_app_id(&app_id.to_string_lossy()) {
                continue;
            }
            let playing = session
                .GetPlaybackInfo()
                .ok()
                .and_then(|info| info.PlaybackStatus().ok())
                == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
            if playing {
                return Some(session);
            }
            fallback.get_or_insert(session);
        }
        fallback
    }

    fn read_thumbnail(reference: &IRandomAccessStreamReference) -> Option<String> {
        let stream = reference.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 262_144 {
            return None;
        }
        let size = size as u32;
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let loaded = reader.LoadAsync(size).ok()?.join().ok()?;
        if loaded == 0 {
            return None;
        }
        let mut bytes = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        api::encode_image_bytes(&bytes)
    }

    pub(super) fn read(previous: Option<&Playback>) -> Option<Playback> {
        let session = find_spotify_session()?;
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().ok()?.to_string_lossy().trim().to_owned();
        if title.is_empty() {
            return None;
        }
        let artist = props
            .Artist()
            .ok()
            .map(|a| a.to_string_lossy().trim().to_owned())
            .unwrap_or_default();
        let info = session.GetPlaybackInfo().ok();
        let playing = info.as_ref().and_then(|i| i.PlaybackStatus().ok())
            == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
        let controls = info.as_ref().and_then(|i| i.Controls().ok());
        let can_play = controls
            .as_ref()
            .and_then(|c| c.IsPlayEnabled().ok())
            .unwrap_or(true);
        let can_pause = controls
            .as_ref()
            .and_then(|c| c.IsPauseEnabled().ok())
            .unwrap_or(true);
        let can_next = controls
            .as_ref()
            .and_then(|c| c.IsNextEnabled().ok())
            .unwrap_or(true);
        let can_previous = controls
            .as_ref()
            .and_then(|c| c.IsPreviousEnabled().ok())
            .unwrap_or(true);
        let timeline = session.GetTimelineProperties().ok();
        let ticks_to_ms = |ticks: i64| -> u64 { (ticks.max(0) / 10_000) as u64 };
        let duration = timeline
            .as_ref()
            .and_then(|t| t.EndTime().ok())
            .map(|ts| ticks_to_ms(ts.Duration))
            .unwrap_or(0);
        let progress = timeline
            .as_ref()
            .and_then(|t| t.Position().ok())
            .map(|ts| ticks_to_ms(ts.Duration))
            .unwrap_or(0);
        let image = if previous.is_some_and(|p| p.title == title && p.artist == artist) {
            previous.and_then(|p| p.image.clone())
        } else {
            props.Thumbnail().ok().and_then(|r| read_thumbnail(&r))
        };
        Some(Playback {
            title: title.chars().take(500).collect(),
            artist: artist.chars().take(500).collect(),
            device: "Spotify".into(),
            image,
            playing,
            progress,
            duration,
            can_play,
            can_pause,
            can_next,
            can_previous,
        })
    }

    pub(super) fn control(operation: &str) -> Result<(), String> {
        let session = find_spotify_session().ok_or("spotify_no_device")?;
        let ok = match operation {
            "spotify_play" => session.TryPlayAsync().ok().and_then(|a| a.join().ok()),
            "spotify_pause" => session.TryPauseAsync().ok().and_then(|a| a.join().ok()),
            "spotify_next" => session.TrySkipNextAsync().ok().and_then(|a| a.join().ok()),
            "spotify_previous" => session
                .TrySkipPreviousAsync()
                .ok()
                .and_then(|a| a.join().ok()),
            _ => return Err("invalid_action".into()),
        };
        if ok == Some(true) {
            Ok(())
        } else {
            Err("spotify_no_device".into())
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{api, Playback};
    use std::process::Command;

    const DEST: &str = "org.mpris.MediaPlayer2.spotify";
    const PATH: &str = "/org/mpris/MediaPlayer2";
    const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

    fn gdbus_get(property: &str) -> Option<String> {
        let output = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                DEST,
                "--object-path",
                PATH,
                "--method",
                "org.freedesktop.DBus.Properties.Get",
                PLAYER,
                property,
            ])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8(output.stdout).ok()
    }

    fn extract_quoted(text: &str, key: &str) -> Option<String> {
        let idx = text.find(key)?;
        let rest = &text[idx + key.len()..];
        let start = rest.find('\'')? + 1;
        let rest = &rest[start..];
        let mut out = String::new();
        let mut escaped = false;
        for ch in rest.chars() {
            if escaped {
                out.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '\'' {
                return Some(out);
            } else {
                out.push(ch);
            }
        }
        None
    }

    fn extract_u64_after(text: &str, key: &str) -> Option<u64> {
        let idx = text.find(key)?;
        let rest = &text[idx + key.len()..];
        let digits: String = rest
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok()
    }

    pub(super) fn read(previous: Option<&Playback>) -> Option<Playback> {
        let status = gdbus_get("PlaybackStatus")?;
        let playing = status.contains("Playing");
        let meta = gdbus_get("Metadata")?;
        let title = extract_quoted(&meta, "'xesam:title':")?.trim().to_owned();
        if title.is_empty() {
            return None;
        }
        let artist = extract_quoted(&meta, "'xesam:artist':")
            .unwrap_or_default()
            .trim()
            .to_owned();
        let duration = extract_u64_after(&meta, "'mpris:length':").unwrap_or(0) / 1000;
        let progress = gdbus_get("Position")
            .and_then(|raw| extract_u64_after(&raw, "int64"))
            .unwrap_or(0)
            / 1000;
        let image = if previous.is_some_and(|p| p.title == title && p.artist == artist) {
            previous.and_then(|p| p.image.clone())
        } else {
            extract_quoted(&meta, "'mpris:artUrl':").and_then(|url| api::artwork(&url))
        };
        Some(Playback {
            title: title.chars().take(500).collect(),
            artist: artist.chars().take(500).collect(),
            device: "Spotify".into(),
            image,
            playing,
            progress,
            duration,
            can_play: true,
            can_pause: true,
            can_next: true,
            can_previous: true,
        })
    }

    pub(super) fn control(operation: &str) -> Result<(), String> {
        let method = match operation {
            "spotify_play" => "Play",
            "spotify_pause" => "Pause",
            "spotify_next" => "Next",
            "spotify_previous" => "Previous",
            _ => return Err("invalid_action".into()),
        };
        let status = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                DEST,
                "--object-path",
                PATH,
                "--method",
                &format!("{PLAYER}.{method}"),
            ])
            .status()
            .map_err(|_| "spotify_no_device")?;
        if status.success() {
            Ok(())
        } else {
            Err("spotify_no_device".into())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use super::Playback;
    pub(super) fn read(_: Option<&Playback>) -> Option<Playback> {
        None
    }
    pub(super) fn control(_: &str) -> Result<(), String> {
        Err("spotify_no_device".into())
    }
}

pub(super) fn read(previous: Option<&Playback>) -> Option<Playback> {
    imp::read(previous)
}

pub(super) fn control(operation: &str) -> Result<(), String> {
    imp::control(operation)
}

#[cfg(test)]
mod tests {
    use super::is_spotify_desktop_app_id;

    #[test]
    fn matches_only_the_spotify_desktop_app() {
        assert!(is_spotify_desktop_app_id("Spotify.exe"));
        assert!(is_spotify_desktop_app_id(
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        assert!(!is_spotify_desktop_app_id("spark-browser.exe"));
        assert!(!is_spotify_desktop_app_id("chrome.exe"));
        assert!(!is_spotify_desktop_app_id("msedge.exe"));
    }
}
